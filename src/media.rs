//! Now playing and play/pause for whatever app holds Windows' media session:
//! Spotify, a browser tab, Media Player. Everything runs on one background
//! thread, because the WinRT calls block and must stay off the window's thread.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;

const POLL_EVERY: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Toggle,
    Next,
    Previous,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct NowPlaying {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub can_toggle: bool,
    pub can_next: bool,
    pub can_previous: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
struct View {
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<NowPlaying>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

pub struct Media {
    view: Mutex<View>,
    commands: Sender<Option<Command>>,
}

impl Media {
    pub fn new() -> (Arc<Self>, Receiver<Option<Command>>) {
        let (commands, rx) = mpsc::channel();
        (Arc::new(Self { view: Mutex::new(View::default()), commands }), rx)
    }

    pub fn send(&self, command: Command) {
        if self.commands.send(Some(command)).is_err() {
            eprintln!("the media thread has stopped; {command:?} was not sent");
        }
    }

    pub fn snapshot_json(&self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(&*self.lock())
    }

    fn lock(&self) -> MutexGuard<'_, View> {
        self.view.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Starts the media thread. It re-reads the session every 1.5 s, and at once
/// after carrying out a command so the page sees the change quickly.
pub fn start() -> Arc<Media> {
    let (media, commands) = Media::new();
    let worker = Arc::clone(&media);
    let spawned = std::thread::Builder::new().name(String::from("media")).spawn(move || {
        enter_mta();
        let mut session = platform::Session::default();
        loop {
            match commands.recv_timeout(POLL_EVERY) {
                Ok(Some(command)) => {
                    if let Err(e) = session.control(command) {
                        eprintln!("could not {command:?} the media: {e}");
                    }
                }
                Ok(None) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let view = match session.read() {
                Ok(now) => View { session: now, message: None },
                Err(e) => View { session: None, message: Some(format!("Could not read what is playing: {e}")) },
            };
            *worker.lock() = view;
        }
    });
    if let Err(e) = spawned {
        eprintln!("could not start the media thread: {e}");
    }
    media
}

/// Joins this thread to the multithreaded COM apartment WinRT calls need.
#[cfg(windows)]
pub fn enter_mta() {
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
    // SAFETY: called once at the start of a thread this module owns.
    if let Err(e) = unsafe { RoInitialize(RO_INIT_MULTITHREADED) } {
        eprintln!("could not set up WinRT on this thread: {e}");
    }
}

#[cfg(not(windows))]
pub fn enter_mta() {}

/// "Spotify.exe", "MSEdge" or a Store package id, as a name to show.
pub fn app_name(source: &str) -> String {
    let lower = source.to_ascii_lowercase();
    let known = [
        ("spotify", "Spotify"),
        ("msedge", "Edge"),
        ("chrome", "Chrome"),
        ("firefox", "Firefox"),
        ("308046b0af4a39cb", "Firefox"),
        ("zunemusic", "Media Player"),
        ("applemusic", "Apple Music"),
        ("vlc", "VLC"),
    ];
    if let Some((_, name)) = known.iter().find(|(key, _)| lower.contains(key)) {
        return String::from(*name);
    }
    let base = source.split('!').next().unwrap_or(source);
    let base = base.split('_').next().unwrap_or(base);
    let base = base.strip_suffix(".exe").unwrap_or(base);
    base.rsplit('.').next().unwrap_or(base).to_string()
}

#[cfg(windows)]
mod platform {
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as WinSession,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };

    use super::{app_name, Command, NowPlaying};

    /// Holds the session manager between polls; it is asked for again after a failure.
    #[derive(Default)]
    pub struct Session {
        manager: Option<Manager>,
    }

    impl Session {
        fn current(&mut self) -> windows::core::Result<Option<WinSession>> {
            let manager = match &self.manager {
                Some(m) => m.clone(),
                None => {
                    let m = Manager::RequestAsync()?.join()?;
                    self.manager = Some(m.clone());
                    m
                }
            };
            // With nothing playing, Windows reports "no session" as an error.
            Ok(manager.GetCurrentSession().ok())
        }

        pub fn read(&mut self) -> windows::core::Result<Option<NowPlaying>> {
            let result = self.current().and_then(|s| s.map(|s| describe(&s)).transpose());
            if result.is_err() {
                self.manager = None;
            }
            result
        }

        pub fn control(&mut self, command: Command) -> windows::core::Result<()> {
            let Some(session) = self.current()? else { return Ok(()) };
            let op = match command {
                Command::Toggle => session.TryTogglePlayPauseAsync()?,
                Command::Next => session.TrySkipNextAsync()?,
                Command::Previous => session.TrySkipPreviousAsync()?,
            };
            op.join()?;
            Ok(())
        }
    }

    fn describe(session: &WinSession) -> windows::core::Result<NowPlaying> {
        let props = session.TryGetMediaPropertiesAsync()?.join()?;
        let info = session.GetPlaybackInfo()?;
        let controls = info.Controls()?;
        Ok(NowPlaying {
            app: app_name(&session.SourceAppUserModelId()?.to_string()),
            title: props.Title()?.to_string(),
            artist: props.Artist()?.to_string(),
            playing: info.PlaybackStatus()? == Status::Playing,
            can_toggle: controls.IsPlayPauseToggleEnabled()?,
            can_next: controls.IsNextEnabled()?,
            can_previous: controls.IsPreviousEnabled()?,
        })
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{Command, NowPlaying};

    #[derive(Default)]
    pub struct Session;

    impl Session {
        pub fn read(&mut self) -> Result<Option<NowPlaying>, String> {
            Ok(None)
        }

        pub fn control(&mut self, _command: Command) -> Result<(), String> {
            Err(String::from("media controls need Windows"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::app_name;

    #[test]
    fn player_ids_become_readable_names() {
        assert_eq!(app_name("Spotify.exe"), "Spotify");
        assert_eq!(app_name("MSEdge"), "Edge");
        assert_eq!(app_name("308046B0AF4A39CB"), "Firefox");
        assert_eq!(app_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "Media Player");
        assert_eq!(app_name("foobar2000.exe"), "foobar2000");
        assert_eq!(app_name("Contoso.Player_abc123!App"), "Player");
    }
}
