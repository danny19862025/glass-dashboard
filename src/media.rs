//! Now playing, play/pause and seeking for whatever app holds Windows' media
//! session (Spotify, a browser tab, Media Player), plus the system volume.
//! Everything runs on one background thread, because these calls block and
//! must stay off the window's thread.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;

const POLL_EVERY: Duration = Duration::from_millis(1500);

/// Longest position a seek may ask for: 24 hours, far past any song or video.
const MAX_SEEK_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Toggle,
    Next,
    Previous,
    /// Jump to this many milliseconds into the track.
    Seek(u64),
    /// Set the system volume, 0 to 100.
    Volume(u8),
}

impl Command {
    /// Parses what follows `media:` in a page message.
    pub fn parse(message: &str) -> Option<Self> {
        match message {
            "toggle" => Some(Self::Toggle),
            "next" => Some(Self::Next),
            "previous" => Some(Self::Previous),
            other => {
                if let Some(ms) = other.strip_prefix("seek:") {
                    return ms.parse().ok().filter(|ms| *ms <= MAX_SEEK_MS).map(Self::Seek);
                }
                let level: u8 = other.strip_prefix("volume:")?.parse().ok()?;
                (level <= 100).then_some(Self::Volume(level))
            }
        }
    }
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
    pub can_seek: bool,
    /// Where the track was at `updated_ms` (Unix ms); the page counts on from there while playing.
    pub position_ms: i64,
    pub duration_ms: i64,
    pub updated_ms: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Volume {
    pub level: u8,
    pub muted: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
struct View {
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<NowPlaying>,
    #[serde(skip_serializing_if = "Option::is_none")]
    volume: Option<Volume>,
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
            let volume = platform::volume().map_err(|e| eprintln!("could not read the volume: {e}")).ok();
            let view = match session.read() {
                Ok(now) => View { session: now, volume, message: None },
                Err(e) => View { session: None, volume, message: Some(format!("Could not read what is playing: {e}")) },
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

    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

    use super::{app_name, Command, NowPlaying, Volume};

    /// Windows counts time in 100 ns steps; DateTime counts them from 1601.
    const TICKS_PER_MS: i64 = 10_000;
    const EPOCH_GAP_MS: i64 = 11_644_473_600_000;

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
            // Volume belongs to the speakers, not the player, so it needs no session.
            if let Command::Volume(level) = command {
                return set_volume(level);
            }
            let Some(session) = self.current()? else { return Ok(()) };
            let op = match command {
                Command::Toggle => session.TryTogglePlayPauseAsync()?,
                Command::Next => session.TrySkipNextAsync()?,
                Command::Previous => session.TrySkipPreviousAsync()?,
                Command::Seek(ms) => session.TryChangePlaybackPositionAsync(ms as i64 * TICKS_PER_MS)?,
                Command::Volume(level) => return set_volume(level),
            };
            op.join()?;
            Ok(())
        }
    }

    fn describe(session: &WinSession) -> windows::core::Result<NowPlaying> {
        let props = session.TryGetMediaPropertiesAsync()?.join()?;
        let info = session.GetPlaybackInfo()?;
        let controls = info.Controls()?;
        let timeline = session.GetTimelineProperties()?;
        let start = timeline.StartTime()?.Duration;
        Ok(NowPlaying {
            can_seek: controls.IsPlaybackPositionEnabled()?,
            position_ms: (timeline.Position()?.Duration - start) / TICKS_PER_MS,
            duration_ms: (timeline.EndTime()?.Duration - start) / TICKS_PER_MS,
            updated_ms: timeline.LastUpdatedTime()?.UniversalTime / TICKS_PER_MS - EPOCH_GAP_MS,
            app: app_name(&session.SourceAppUserModelId()?.to_string()),
            title: props.Title()?.to_string(),
            artist: props.Artist()?.to_string(),
            playing: info.PlaybackStatus()? == Status::Playing,
            can_toggle: controls.IsPlayPauseToggleEnabled()?,
            can_next: controls.IsNextEnabled()?,
            can_previous: controls.IsPreviousEnabled()?,
        })
    }

    fn endpoint() -> windows::core::Result<IAudioEndpointVolume> {
        // SAFETY: the media thread joined the COM apartment in enter_mta before any call here.
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)
        }
    }

    pub fn volume() -> windows::core::Result<Volume> {
        let endpoint = endpoint()?;
        // SAFETY: plain getters on a live COM interface.
        let (level, muted) = unsafe { (endpoint.GetMasterVolumeLevelScalar()?, endpoint.GetMute()?) };
        Ok(Volume { level: (level * 100.0).round() as u8, muted: muted.as_bool() })
    }

    fn set_volume(level: u8) -> windows::core::Result<()> {
        let endpoint = endpoint()?;
        // SAFETY: a null event context is allowed; the level is within 0.0..=1.0.
        unsafe {
            endpoint.SetMasterVolumeLevelScalar(f32::from(level) / 100.0, std::ptr::null())?;
            if level > 0 {
                endpoint.SetMute(false, std::ptr::null())?;
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::process::Command as Process;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{app_name, Command, NowPlaying, Volume};

    fn run(program: &str, args: &[&str]) -> Option<String> {
        let out = Process::new(program).args(args).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub fn volume() -> Result<Volume, String> {
        // PipeWire (wpctl): "Volume: 0.65" or "Volume: 0.65 [MUTED]"
        if let Some(out) = run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]) {
            let muted = out.contains("[MUTED]");
            if let Some(num) = out.split_whitespace().nth(1).and_then(|s| s.parse::<f32>().ok()) {
                return Ok(Volume { level: (num * 100.0).round().clamp(0.0, 100.0) as u8, muted });
            }
        }
        // PulseAudio fallback (pactl)
        if let Some(out) = run("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]) {
            if let Some(pct) = out.split('%').next().and_then(|s| s.split_whitespace().last()).and_then(|s| s.parse::<u8>().ok()) {
                let muted = run("pactl", &["get-sink-mute", "@DEFAULT_SINK@"]).map(|m| m.contains("yes")).unwrap_or(false);
                return Ok(Volume { level: pct.min(100), muted });
            }
        }
        Err(String::from("could not read volume (install wpctl or pactl)"))
    }

    fn set_volume(level: u8) -> Result<(), String> {
        let pct = format!("{}%", level.min(100));
        if run("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &pct]).is_some() {
            if level > 0 {
                let _ = run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "0"]);
            }
            return Ok(());
        }
        if run("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &pct]).is_some() {
            if level > 0 {
                let _ = run("pactl", &["set-sink-mute", "@DEFAULT_SINK@", "0"]);
            }
            return Ok(());
        }
        Err(String::from("could not change volume (install wpctl or pactl)"))
    }

    #[derive(Default)]
    pub struct Session;

    impl Session {
        pub fn read(&mut self) -> Result<Option<NowPlaying>, String> {
            let fmt = "{{playerName}}\t{{status}}\t{{title}}\t{{artist}}\t{{position}}\t{{mpris:length}}";
            let Some(out) = run("playerctl", &["metadata", "--format", fmt]) else {
                return Ok(None);
            };
            let line = out.lines().next().unwrap_or("").trim();
            if line.is_empty() {
                return Ok(None);
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() < 6 {
                return Ok(None);
            }
            let app = app_name(parts[0].trim());
            let playing = parts[1].trim().eq_ignore_ascii_case("Playing");
            let title = parts[2].trim().to_string();
            let artist = parts[3].trim().to_string();
            if title.is_empty() && artist.is_empty() {
                return Ok(None);
            }
            let position_ms = parts[4].trim().parse::<i64>().unwrap_or(0) / 1000;
            let duration_ms = parts[5].trim().parse::<i64>().unwrap_or(0) / 1000;
            let updated_ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
            Ok(Some(NowPlaying {
                app,
                title,
                artist,
                playing,
                can_toggle: true,
                can_next: true,
                can_previous: true,
                can_seek: duration_ms > 0,
                position_ms,
                duration_ms,
                updated_ms,
            }))
        }

        pub fn control(&mut self, command: Command) -> Result<(), String> {
            match command {
                Command::Volume(level) => set_volume(level),
                Command::Toggle => run("playerctl", &["play-pause"]).map(|_| ()).ok_or_else(|| String::from("playerctl play-pause failed")),
                Command::Next => run("playerctl", &["next"]).map(|_| ()).ok_or_else(|| String::from("playerctl next failed")),
                Command::Previous => run("playerctl", &["previous"]).map(|_| ()).ok_or_else(|| String::from("playerctl previous failed")),
                Command::Seek(ms) => {
                    let secs = format!("{:.3}", ms as f64 / 1000.0);
                    run("playerctl", &["position", &secs]).map(|_| ()).ok_or_else(|| String::from("playerctl position failed"))
                }
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    use super::{Command, NowPlaying, Volume};

    pub fn volume() -> Result<Volume, String> {
        Err(String::from("volume needs Windows or Linux"))
    }

    #[derive(Default)]
    pub struct Session;

    impl Session {
        pub fn read(&mut self) -> Result<Option<NowPlaying>, String> {
            Ok(None)
        }

        pub fn control(&mut self, _command: Command) -> Result<(), String> {
            Err(String::from("media controls need Windows or Linux"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{app_name, Command};

    /// Sets the speakers to the level they already have, so nothing is heard.
    #[cfg(windows)]
    #[test]
    #[ignore = "uses this computer's speakers"]
    fn volume_round_trips() {
        super::enter_mta();
        let before = super::platform::volume().expect("read the volume");
        let mut session = super::platform::Session::default();
        session.control(Command::Volume(before.level)).expect("set the volume");
        let after = super::platform::volume().expect("read the volume again");
        assert_eq!(before.level, after.level);
        println!("volume {}%, muted {}", after.level, after.muted);
    }

    #[test]
    fn page_commands_are_parsed_and_bounded() {
        assert_eq!(Command::parse("toggle"), Some(Command::Toggle));
        assert_eq!(Command::parse("seek:93500"), Some(Command::Seek(93_500)));
        assert_eq!(Command::parse("volume:40"), Some(Command::Volume(40)));
        assert!(Command::parse("volume:101").is_none());
        assert!(Command::parse("volume:-5").is_none());
        assert!(Command::parse("seek:999999999999").is_none());
        assert!(Command::parse("stop").is_none());
    }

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
