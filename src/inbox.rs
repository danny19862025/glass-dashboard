//! Recent messages, read from the notifications Windows keeps in its
//! notification centre. Messaging apps don't let other apps read chats; their
//! notifications are the only messages Windows shares, and only once the user
//! allows it. Messages are kept in memory for the page and never written to disk.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;

use crate::store::Store;

const REFRESH_EVERY: Duration = Duration::from_secs(20);
pub const MAX_MESSAGES: usize = 15;
const MAX_TEXT_CHARS: usize = 280;

/// Apps whose notifications count as messages, matched against the app's
/// display name, with the page in `links` that opens each (empty if none).
const MESSAGING_APPS: [(&str, &str); 6] = [
    ("whatsapp", "whatsapp"),
    ("telegram", "telegram"),
    ("phone link", "phonelink"),
    ("messenger", ""),
    ("signal", ""),
    ("discord", ""),
];

/// One notification as Windows gives it.
#[derive(Debug, Clone)]
pub struct Raw {
    pub app: String,
    pub texts: Vec<String>,
    /// Milliseconds since the Unix epoch.
    pub time: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Message {
    pub app: String,
    pub page: &'static str,
    pub sender: String,
    pub text: String,
    pub time: i64,
}

/// Keeps messaging apps' notifications, newest first, as sender and text.
pub fn pick(mut raw: Vec<Raw>) -> Vec<Message> {
    raw.sort_by_key(|r| std::cmp::Reverse(r.time));
    raw.into_iter()
        .filter_map(|r| {
            let lower = r.app.to_lowercase();
            let (_, page) = MESSAGING_APPS.iter().find(|(name, _)| lower.contains(name))?;
            let mut texts = r.texts.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            let sender = texts.next()?;
            let text: String = texts.collect::<Vec<_>>().join(" ").chars().take(MAX_TEXT_CHARS).collect();
            Some(Message { app: r.app, page, sender, text, time: r.time })
        })
        .take(MAX_MESSAGES)
        .collect()
}

pub enum ReadError {
    /// Windows hasn't asked the user yet; only the window's thread can ask.
    NotAsked,
    /// The user has not allowed this app to read notifications.
    Denied,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Off,
    Loading,
    Ok,
    Ask,
    Denied,
    Error,
}

#[derive(Debug, Clone, Serialize)]
struct View {
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    messages: Vec<Message>,
}

pub struct Inbox {
    view: Mutex<View>,
    wake: Sender<()>,
}

impl Inbox {
    pub fn new() -> (Arc<Self>, Receiver<()>) {
        let (wake, rx) = mpsc::channel();
        let view = View { status: Status::Off, message: None, messages: Vec::new() };
        (Arc::new(Self { view: Mutex::new(view), wake }), rx)
    }

    pub fn refresh_soon(&self) {
        if self.wake.send(()).is_err() {
            eprintln!("the recent messages thread has stopped; the list will not refresh");
        }
    }

    pub fn snapshot_json(&self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(&*self.lock())
    }

    fn refresh(&self, enabled: bool) {
        if !enabled {
            *self.lock() = View { status: Status::Off, message: None, messages: Vec::new() };
            return;
        }
        if self.lock().status == Status::Off {
            self.lock().status = Status::Loading;
        }
        let result = platform::read();
        let mut view = self.lock();
        *view = match result {
            Ok(raw) => View { status: Status::Ok, message: None, messages: pick(raw) },
            Err(ReadError::NotAsked) => View { status: Status::Ask, message: None, messages: Vec::new() },
            Err(ReadError::Denied) => View { status: Status::Denied, message: None, messages: Vec::new() },
            Err(ReadError::Failed(e)) => View {
                status: Status::Error,
                message: Some(format!("Could not read notifications: {e}")),
                messages: Vec::new(),
            },
        };
    }

    fn lock(&self) -> MutexGuard<'_, View> {
        self.view.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Inbox {
    /// Shows Windows' "let Glass read notifications" prompt. Call it on the
    /// window's thread; the list refreshes once the user has answered.
    pub fn request_access(self: &Arc<Self>) {
        if let Err(e) = platform::request_access(Arc::clone(self)) {
            eprintln!("could not ask for notification access: {e}");
        }
    }
}

pub fn start(store: Arc<Store>) -> Arc<Inbox> {
    let (inbox, wake) = Inbox::new();
    let worker = Arc::clone(&inbox);
    let mut joined = false;
    crate::worker::run("recent messages", wake, REFRESH_EVERY, move || {
        if !joined {
            crate::media::enter_mta();
            joined = true;
        }
        worker.refresh(store.snapshot().read_notifications);
    });
    inbox
}

#[cfg(windows)]
mod platform {
    use windows::core::HSTRING;
    use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus as Access};
    use windows::UI::Notifications::{NotificationKinds, UserNotification};

    use std::sync::Arc;

    use windows_future::AsyncOperationCompletedHandler;

    use super::{Inbox, Raw, ReadError};

    pub fn request_access(inbox: Arc<Inbox>) -> windows::core::Result<()> {
        let ask = UserNotificationListener::Current()?.RequestAccessAsync()?;
        ask.SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| {
            inbox.refresh_soon();
            Ok(())
        }))
    }

    /// Windows counts time in 100 ns steps from 1601; the page wants Unix milliseconds.
    const EPOCH_GAP_MS: i64 = 11_644_473_600_000;

    pub fn read() -> Result<Vec<Raw>, ReadError> {
        let failed = |e: windows::core::Error| ReadError::Failed(e.message());
        let listener = UserNotificationListener::Current().map_err(failed)?;
        let access = listener.GetAccessStatus().map_err(failed)?;
        if access == Access::Unspecified {
            return Err(ReadError::NotAsked);
        }
        if access != Access::Allowed {
            return Err(ReadError::Denied);
        }
        let list = listener.GetNotificationsAsync(NotificationKinds::Toast).and_then(|op| op.join()).map_err(failed)?;
        // One unreadable notification should not hide the rest.
        Ok(list.into_iter().filter_map(|n| raw(&n).ok()).collect())
    }

    fn raw(n: &UserNotification) -> windows::core::Result<Raw> {
        let app = n.AppInfo()?.DisplayInfo()?.DisplayName()?.to_string();
        let binding = n.Notification()?.Visual()?.GetBinding(&HSTRING::from("ToastGeneric"))?;
        let texts = binding.GetTextElements()?.into_iter().map(|t| t.Text().map(|s| s.to_string())).collect::<Result<_, _>>()?;
        let time = n.CreationTime()?.UniversalTime / 10_000 - EPOCH_GAP_MS;
        Ok(Raw { app, texts, time })
    }
}

#[cfg(not(windows))]
mod platform {
    use std::sync::Arc;

    use super::{Inbox, Raw, ReadError};

    pub fn read() -> Result<Vec<Raw>, ReadError> {
        Err(ReadError::Failed(String::from("recent messages need Windows")))
    }

    pub fn request_access(_inbox: Arc<Inbox>) -> Result<(), String> {
        Err(String::from("recent messages need Windows"))
    }
}

#[cfg(test)]
mod tests {
    use super::{pick, Raw, MAX_MESSAGES};

    fn raw(app: &str, texts: &[&str], time: i64) -> Raw {
        Raw { app: app.into(), texts: texts.iter().map(|t| t.to_string()).collect(), time }
    }

    #[test]
    fn only_messaging_apps_are_kept_newest_first() {
        let picked = pick(vec![
            raw("WhatsApp", &["Sam", "See you at 6"], 10),
            raw("Outlook", &["Invoice", "Your bill"], 30),
            raw("Telegram Desktop", &["Alex", "  ", "Running late", "sorry"], 20),
            raw("Phone Link", &[" ", ""], 40),
        ]);
        let summary: Vec<_> = picked.iter().map(|m| (m.page, m.sender.as_str(), m.text.as_str())).collect();
        assert_eq!(summary, [("telegram", "Alex", "Running late sorry"), ("whatsapp", "Sam", "See you at 6")]);
    }

    /// Reads this computer's notifications; prints counts only, never message text.
    #[test]
    #[ignore = "reads the real notification list"]
    fn reads_the_real_notifications() {
        crate::media::enter_mta();
        let raw = match super::platform::read() {
            Ok(raw) => raw,
            Err(super::ReadError::Denied | super::ReadError::NotAsked) => panic!("notification access is not allowed"),
            Err(super::ReadError::Failed(e)) => panic!("{e}"),
        };
        let total = raw.len();
        let picked = pick(raw);
        println!("{total} notifications, {} from messaging apps", picked.len());
        assert!(picked.iter().all(|m| !m.sender.is_empty() && m.time > 1_600_000_000_000));
    }

    #[test]
    fn long_lists_and_texts_are_capped() {
        let many = (0..40).map(|i| raw("Signal", &["Kim", &"x".repeat(500)], i)).collect();
        let picked = pick(many);
        assert_eq!(picked.len(), MAX_MESSAGES);
        assert_eq!(picked[0].time, 39);
        assert_eq!(picked[0].text.chars().count(), 280);
        assert_eq!(picked[0].page, "");
    }
}
