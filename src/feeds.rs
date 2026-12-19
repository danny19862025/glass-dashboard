//! Downloads connected calendars on a background thread. The page asks for
//! the latest copy through the custom protocol, which runs on the UI thread,
//! so nothing there ever waits on the network.

use std::collections::HashMap;
use std::io::Read;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use chrono::Utc;
use serde::Serialize;

use crate::ical::{self, Event};
use crate::store::{CalendarSource, Store};

const REFRESH_EVERY: Duration = Duration::from_secs(15 * 60);
const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_FEED_BYTES: u64 = 8 * 1024 * 1024;
const DAYS_BACK: i64 = 92;
const DAYS_AHEAD: i64 = 400;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Loading,
    Ok,
    Error,
}

struct Feed {
    url: String,
    status: Status,
    message: Option<String>,
    events: Vec<Event>,
}

#[derive(Serialize)]
struct FeedView<'a> {
    id: &'a str,
    status: &'a Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<&'a str>,
    count: usize,
}

#[derive(Serialize)]
struct EventView<'a> {
    calendar: &'a str,
    #[serde(flatten)]
    event: &'a Event,
}

#[derive(Serialize)]
struct Snapshot<'a> {
    calendars: Vec<FeedView<'a>>,
    events: Vec<EventView<'a>>,
}

pub struct Feeds {
    feeds: Mutex<HashMap<String, Feed>>,
    wake: Sender<()>,
}

impl Feeds {
    /// The receiver ends when it gets a message: something wants a fresh download.
    pub fn new() -> (Arc<Self>, Receiver<()>) {
        let (wake, rx) = mpsc::channel();
        (Arc::new(Self { feeds: Mutex::new(HashMap::new()), wake }), rx)
    }

    /// Asks the background thread to download every calendar again now.
    pub fn refresh_soon(&self) {
        if self.wake.send(()).is_err() {
            eprintln!("the calendar download thread has stopped; calendars will not refresh");
        }
    }

    pub fn snapshot_json(&self) -> serde_json::Result<Vec<u8>> {
        let feeds = self.lock();
        let calendars = feeds
            .iter()
            .map(|(id, f)| FeedView { id, status: &f.status, message: f.message.as_deref(), count: f.events.len() })
            .collect();
        let events = feeds
            .iter()
            .flat_map(|(id, f)| f.events.iter().map(move |event| EventView { calendar: id, event }))
            .collect();
        serde_json::to_vec(&Snapshot { calendars, events })
    }

    fn refresh(&self, agent: &ureq::Agent, sources: &[CalendarSource]) {
        {
            let mut feeds = self.lock();
            feeds.retain(|id, _| sources.iter().any(|s| &s.id == id));
            for source in sources {
                let url = source.fetch_url();
                match feeds.get_mut(&source.id) {
                    // Same link: keep showing its events while the new copy downloads.
                    Some(feed) if feed.url == url => {
                        feed.status = Status::Loading;
                        feed.message = None;
                    }
                    _ => {
                        let feed = Feed { url, status: Status::Loading, message: None, events: Vec::new() };
                        feeds.insert(source.id.clone(), feed);
                    }
                }
            }
        }
        for source in sources {
            let url = source.fetch_url();
            let result = download(agent, &url).map(|text| {
                let now = Utc::now();
                ical::events_between(&text, now - chrono::Duration::days(DAYS_BACK), now + chrono::Duration::days(DAYS_AHEAD))
            });
            let mut feeds = self.lock();
            // The calendar may have been removed or relinked while downloading.
            let Some(feed) = feeds.get_mut(&source.id).filter(|f| f.url == url) else { continue };
            match result {
                Ok(events) => {
                    feed.status = Status::Ok;
                    feed.message = None;
                    feed.events = events;
                }
                // Keep the last good events so a brief outage does not empty the calendar.
                Err(message) => {
                    feed.status = Status::Error;
                    feed.message = Some(message);
                }
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Feed>> {
        // A panic mid-update leaves at worst one stale feed; keep serving the rest.
        self.feeds.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Starts the thread that keeps calendars fresh: at launch, every 15 minutes,
/// and whenever `refresh_soon` is called.
pub fn start(store: Arc<Store>) -> Arc<Feeds> {
    let (feeds, wake) = Feeds::new();
    let worker = Arc::clone(&feeds);
    let agent = ureq::AgentBuilder::new().timeout(TIMEOUT).user_agent("glass-dashboard").build();
    crate::worker::run("calendars", wake, REFRESH_EVERY, move || {
        worker.refresh(&agent, &store.snapshot().calendars);
    });
    feeds
}

/// Error messages name what went wrong, never the link itself: it is a secret.
fn download(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    let response = agent.get(url).call().map_err(|e| match e {
        ureq::Error::Status(404 | 410, _) => {
            String::from("The link no longer works. It may have been reset; copy it again.")
        }
        ureq::Error::Status(401 | 403, _) => String::from("The calendar server refused this link."),
        ureq::Error::Status(code, _) => format!("The calendar server answered with error {code}."),
        ureq::Error::Transport(t) => format!("Could not reach the calendar server ({}).", t.kind()),
    })?;
    let mut text = String::new();
    response
        .into_reader()
        .take(MAX_FEED_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("The download did not finish ({}).", e.kind()))?;
    if text.len() as u64 > MAX_FEED_BYTES {
        return Err(String::from("This calendar is too large to show (over 8 MB)."));
    }
    if !text.contains("BEGIN:VCALENDAR") {
        return Err(String::from("This link is not an iCal calendar. Copy the iCal address, not the web page link."));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "downloads a public Google holiday calendar; run with --ignored"]
    fn reads_a_real_public_calendar() {
        let agent = ureq::AgentBuilder::new().timeout(TIMEOUT).build();
        let url = "https://calendar.google.com/calendar/ical/en.uk%23holiday%40group.v.calendar.google.com/public/basic.ics";
        let text = download(&agent, url).expect("public feed downloads");
        let now = Utc::now();
        let events = ical::events_between(&text, now, now + chrono::Duration::days(DAYS_AHEAD));
        assert!(events.iter().any(|e| e.title.contains("Christmas")), "{events:#?}");

        let missing = download(&agent, "https://calendar.google.com/calendar/ical/not-a-real-calendar/public/basic.ics");
        assert!(missing.is_err());
        println!("{} upcoming events; missing feed says: {:?}", events.len(), missing.err());
    }
}
