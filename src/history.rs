//! Recent Claude, Gemini and ChatGPT chats, read from the browser's own
//! history on this computer. The services offer no way for other apps to list
//! chats, but the browser remembers each chat's address and page title.
//! Off until the user turns it on; only those three sites are ever read.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::store::Store;

const REFRESH_EVERY: Duration = Duration::from_secs(3 * 60);
pub const PER_SERVICE: usize = 5;
/// Chrome counts microseconds from 1601-01-01; this many ms separate that from 1970.
const CHROME_EPOCH_OFFSET_MS: i64 = 11_644_473_600_000;

const HOSTS: [(&str, &str); 4] = [
    ("claude.ai", "claude"),
    ("gemini.google.com", "gemini"),
    ("chatgpt.com", "chatgpt"),
    ("chat.openai.com", "chatgpt"),
];

/// The service behind an `https://` link to one of the three AI sites, or
/// `None` for anything else. This is the gate for every link the widget opens.
pub fn ai_service(url: &str) -> Option<&'static str> {
    if url.len() > 2048 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let rest = url.strip_prefix("https://")?;
    let host = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    HOSTS.iter().find(|(h, _)| h.eq_ignore_ascii_case(host)).map(|(_, service)| *service)
}

fn without_query(url: &str) -> &str {
    let end = url.find(['?', '#']).unwrap_or(url.len());
    url[..end].trim_end_matches('/')
}

/// Which service a chat or project page belongs to, and which of the two it is.
fn classify(url: &str) -> Option<(&'static str, &'static str)> {
    let service = ai_service(url)?;
    let path = without_query(url).splitn(4, '/').nth(3).unwrap_or("");
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let kind = match (service, parts.as_slice()) {
        ("claude", ["chat", _]) | ("gemini", ["app", _]) | ("gemini", ["u", _, "app", _]) => "chat",
        ("chatgpt", ["c", _]) | ("chatgpt", ["g", _, "c", _]) => "chat",
        ("claude", ["project", _]) | ("chatgpt", ["g", _, "project"]) => "project",
        _ => return None,
    };
    Some((service, kind))
}

fn clean_title(raw: &str) -> Option<String> {
    let mut title = raw.trim();
    for suffix in [" - Claude", " | Claude", " - Google Gemini", " - Gemini", " | Gemini", " - ChatGPT", " | ChatGPT"] {
        title = title.strip_suffix(suffix).unwrap_or(title).trim();
    }
    title = title.strip_prefix("ChatGPT - ").unwrap_or(title).trim();
    let generic = ["", "Claude", "Gemini", "Google Gemini", "ChatGPT", "New chat", "New conversation"];
    // A chat that has no title yet shows ChatGPT's site name, "ChatGPT: Chat, Work, Create & Learn".
    let site_name = title.starts_with("ChatGPT: ");
    (!site_name && !generic.iter().any(|g| g.eq_ignore_ascii_case(title))).then(|| title.to_string())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Chat {
    pub service: &'static str,
    pub kind: &'static str,
    /// `None` when the site gave the page only its own name, as Gemini often does.
    pub title: Option<String>,
    pub url: String,
    /// Last visit, in ms since 1970.
    pub visited: i64,
}

/// One history row: address, page title, Chrome visit time.
pub type Row = (String, String, i64);

/// Newest first, one entry per chat, at most `per_service` from each service.
pub fn pick(mut rows: Vec<Row>, per_service: usize) -> Vec<Chat> {
    rows.sort_by_key(|row| std::cmp::Reverse(row.2));
    let mut out: Vec<Chat> = Vec::new();
    for (url, title, chrome_time) in rows {
        let Some((service, kind)) = classify(&url) else { continue };
        let url = without_query(&url).to_string();
        if out.iter().any(|c| c.url == url) || out.iter().filter(|c| c.service == service).count() >= per_service {
            continue;
        }
        let visited = chrome_time / 1000 - CHROME_EPOCH_OFFSET_MS;
        out.push(Chat { service, kind, title: clean_title(&title), url, visited });
    }
    out
}

/// Every Chrome, Edge, Brave, Arc, or Vivaldi profile's history file on this computer.
fn history_files() -> Vec<PathBuf> {
    #[cfg(windows)]
    let browsers: Vec<PathBuf> = {
        let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else { return Vec::new() };
        vec![local.join("Google/Chrome/User Data"), local.join("Microsoft/Edge/User Data")]
    };
    #[cfg(target_os = "macos")]
    let browsers: Vec<PathBuf> = {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return Vec::new() };
        let app_support = home.join("Library/Application Support");
        vec![
            app_support.join("Google/Chrome"),
            app_support.join("Microsoft Edge"),
            app_support.join("BraveSoftware/Brave-Browser"),
            app_support.join("Arc/User Data"),
            app_support.join("Vivaldi"),
        ]
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let browsers: Vec<PathBuf> = Vec::new();
    let profiles = browsers.iter().filter_map(|dir| std::fs::read_dir(dir).ok()).flatten().flatten();
    profiles
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            name == "Default" || name.starts_with("Profile ")
        })
        .map(|entry| entry.path().join("History"))
        .filter(|path| path.is_file())
        .collect()
}

/// The browser keeps its history file open, so read a private copy of it.
fn read_rows(history: &Path, copy: &Path) -> Result<Vec<Row>, String> {
    std::fs::copy(history, copy).map_err(|e| format!("could not copy the browser history ({})", e.kind()))?;
    let result = Connection::open_with_flags(copy, OpenFlags::SQLITE_OPEN_READ_ONLY).and_then(|db| {
        let mut query = db.prepare(
            "SELECT url, title, last_visit_time FROM urls
             WHERE url LIKE 'https://claude.ai/%' OR url LIKE 'https://gemini.google.com/%'
                OR url LIKE 'https://chatgpt.com/%' OR url LIKE 'https://chat.openai.com/%'
             ORDER BY last_visit_time DESC LIMIT 400",
        )?;
        let rows = query.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<Result<Vec<Row>, _>>()
    });
    if let Err(e) = std::fs::remove_file(copy) {
        eprintln!("could not delete the temporary history copy: {e}");
    }
    result.map_err(|e| format!("could not read the browser history ({e})"))
}

pub fn read_recent() -> Result<Vec<Chat>, String> {
    let files = history_files();
    if files.is_empty() {
        return Err(String::from("No Chrome or Edge history was found on this computer."));
    }
    let mut rows = Vec::new();
    let mut last_error = None;
    for (i, file) in files.iter().enumerate() {
        let copy = std::env::temp_dir().join(format!("glass-history-{}-{i}.db", std::process::id()));
        match read_rows(file, &copy) {
            Ok(found) => rows.extend(found),
            Err(e) => last_error = Some(e),
        }
    }
    match (rows.is_empty(), last_error) {
        (true, Some(e)) => Err(e),
        _ => Ok(pick(rows, PER_SERVICE)),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Off,
    Loading,
    Ok,
    Error,
}

#[derive(Debug, Clone, Serialize)]
struct View {
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    chats: Vec<Chat>,
}

pub struct Recents {
    view: Mutex<View>,
    wake: Sender<()>,
}

impl Recents {
    pub fn new() -> (Arc<Self>, Receiver<()>) {
        let (wake, rx) = mpsc::channel();
        let view = View { status: Status::Off, message: None, chats: Vec::new() };
        (Arc::new(Self { view: Mutex::new(view), wake }), rx)
    }

    pub fn refresh_soon(&self) {
        if self.wake.send(()).is_err() {
            eprintln!("the recent chats thread has stopped; the list will not refresh");
        }
    }

    pub fn snapshot_json(&self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(&*self.lock())
    }

    fn refresh(&self, enabled: bool) {
        if !enabled {
            *self.lock() = View { status: Status::Off, message: None, chats: Vec::new() };
            return;
        }
        self.lock().status = Status::Loading;
        let result = read_recent();
        let mut view = self.lock();
        match result {
            Ok(chats) => *view = View { status: Status::Ok, message: None, chats },
            Err(message) => {
                view.status = Status::Error;
                view.message = Some(message);
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, View> {
        self.view.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn start(store: Arc<Store>) -> Arc<Recents> {
    let (recents, wake) = Recents::new();
    let worker = Arc::clone(&recents);
    crate::worker::run("recent chats", wake, REFRESH_EVERY, move || {
        worker.refresh(store.snapshot().read_history);
    });
    recents
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
