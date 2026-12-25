use std::borrow::Cow;

use wry::http::{header, Method, Request, Response, StatusCode};

use std::sync::Arc;

use crate::feeds::Feeds;
use crate::history::Recents;
use crate::inbox::Inbox;
use crate::mail::Mailbox;
use crate::media::Media;
use crate::store::{Dashboard, Store};

const INDEX_HTML: &str = include_str!("../static/index.html");
const STYLE_CSS: &str = include_str!("../static/style.css");
const PANELS_CSS: &str = include_str!("../static/panels.css");
const MOTION_CSS: &str = include_str!("../static/motion.css");
const APP_JS: &str = include_str!("../static/app.js");
const SHELL_JS: &str = include_str!("../static/shell.js");
const SECTIONS_JS: &str = include_str!("../static/sections.js");
const EVENTS_JS: &str = include_str!("../static/events.js");
const AI_JS: &str = include_str!("../static/ai.js");
const WEATHER_JS: &str = include_str!("../static/weather.js");
const FOCUS_JS: &str = include_str!("../static/focus.js");
const MESSAGES_JS: &str = include_str!("../static/messages.js");
const MUSIC_JS: &str = include_str!("../static/music.js");
const LYRICS_JS: &str = include_str!("../static/lyrics.js");
const MAIL_JS: &str = include_str!("../static/mail.js");
const MOTION_JS: &str = include_str!("../static/motion.js");

/// The background workers the page reads from.
pub struct Background {
    pub feeds: Arc<Feeds>,
    pub recents: Arc<Recents>,
    pub inbox: Arc<Inbox>,
    pub mail: Arc<Mailbox>,
    pub media: Arc<Media>,
}

pub type Reply = Response<Cow<'static, [u8]>>;

fn reply(status: StatusCode, content_type: &str, body: impl Into<Cow<'static, [u8]>>) -> Reply {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, content_type)
        .body(body.into())
        .expect("static status and header are always valid")
}

fn text(status: StatusCode, message: String) -> Reply {
    reply(status, "text/plain; charset=utf-8", message.into_bytes())
}

fn json(body: serde_json::Result<Vec<u8>>, what: &str) -> Reply {
    match body {
        Ok(body) => reply(StatusCode::OK, "application/json", body),
        Err(e) => text(StatusCode::INTERNAL_SERVER_ERROR, format!("could not encode {what}: {e}")),
    }
}

pub fn error_page(message: &str) -> Reply {
    let escaped = message
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let html = format!(
        "<!DOCTYPE html><body style=\"font-family:system-ui;background:#0e1820;color:#f4efe8;padding:40px\">\
         <h2>Glass could not open your data</h2><p>{escaped}</p>\
         <p>Your file was left untouched. Fix or move it, then restart the app.</p></body>"
    );
    reply(StatusCode::OK, "text/html; charset=utf-8", html.into_bytes())
}

pub fn handle(store: &Store, background: &Background, request: &Request<Vec<u8>>) -> Reply {
    let Background { feeds, recents, inbox, media, mail } = background;
    match (request.method(), request.uri().path()) {
        (&Method::GET, "/") => reply(StatusCode::OK, "text/html; charset=utf-8", INDEX_HTML.as_bytes()),
        (&Method::GET, "/style.css") => reply(StatusCode::OK, "text/css; charset=utf-8", STYLE_CSS.as_bytes()),
        (&Method::GET, "/panels.css") => reply(StatusCode::OK, "text/css; charset=utf-8", PANELS_CSS.as_bytes()),
        (&Method::GET, "/motion.css") => reply(StatusCode::OK, "text/css; charset=utf-8", MOTION_CSS.as_bytes()),
        (&Method::GET, "/motion.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", MOTION_JS.as_bytes()),
        (&Method::GET, "/app.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", APP_JS.as_bytes()),
        (&Method::GET, "/shell.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", SHELL_JS.as_bytes()),
        (&Method::GET, "/sections.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", SECTIONS_JS.as_bytes()),
        (&Method::GET, "/events.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", EVENTS_JS.as_bytes()),
        (&Method::GET, "/focus.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", FOCUS_JS.as_bytes()),
        (&Method::GET, "/weather.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", WEATHER_JS.as_bytes()),
        (&Method::GET, "/messages.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", MESSAGES_JS.as_bytes()),
        (&Method::GET, "/mail.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", MAIL_JS.as_bytes()),
        (&Method::GET, "/lyrics.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", LYRICS_JS.as_bytes()),
        (&Method::GET, "/music.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", MUSIC_JS.as_bytes()),
        (&Method::GET, "/api/media") => json(media.snapshot_json(), "what is playing"),
        (&Method::GET, "/api/mail/recent") => json(mail.snapshot_json(), "the inbox"),
        (&Method::POST, "/api/mail/refresh") => {
            mail.refresh_soon();
            reply(StatusCode::NO_CONTENT, "text/plain", &b""[..])
        }
        (&Method::POST, "/api/mail/connect") => match serde_json::from_slice(request.body()) {
            Ok(connect) => match mail.connect(connect) {
                Ok(()) => reply(StatusCode::ACCEPTED, "text/plain", &b""[..]),
                Err(e) => text(StatusCode::BAD_REQUEST, e),
            },
            Err(e) => text(StatusCode::BAD_REQUEST, format!("invalid mail account: {e}")),
        },
        (&Method::POST, "/api/mail/disconnect") => match mail.disconnect() {
            Ok(()) => reply(StatusCode::NO_CONTENT, "text/plain", &b""[..]),
            Err(e) => text(StatusCode::INTERNAL_SERVER_ERROR, e),
        },
        (&Method::GET, "/api/messages/recent") => json(inbox.snapshot_json(), "recent messages"),
        (&Method::POST, "/api/messages/refresh") => {
            inbox.refresh_soon();
            reply(StatusCode::NO_CONTENT, "text/plain", &b""[..])
        }
        (&Method::GET, "/ai.js") => reply(StatusCode::OK, "text/javascript; charset=utf-8", AI_JS.as_bytes()),
        (&Method::GET, "/api/ai/recent") => match recents.snapshot_json() {
            Ok(body) => reply(StatusCode::OK, "application/json", body),
            Err(e) => text(StatusCode::INTERNAL_SERVER_ERROR, format!("could not encode recent chats: {e}")),
        },
        (&Method::POST, "/api/ai/refresh") => {
            recents.refresh_soon();
            reply(StatusCode::NO_CONTENT, "text/plain", &b""[..])
        }
        (&Method::GET, "/api/events") => match feeds.snapshot_json() {
            Ok(body) => reply(StatusCode::OK, "application/json", body),
            Err(e) => text(StatusCode::INTERNAL_SERVER_ERROR, format!("could not encode events: {e}")),
        },
        (&Method::POST, "/api/calendars/refresh") => {
            feeds.refresh_soon();
            reply(StatusCode::NO_CONTENT, "text/plain", &b""[..])
        }
        (&Method::GET, "/api/state") => match serde_json::to_vec(&store.snapshot()) {
            Ok(body) => reply(StatusCode::OK, "application/json", body),
            Err(e) => text(StatusCode::INTERNAL_SERVER_ERROR, format!("could not encode state: {e}")),
        },
        (&Method::PUT, "/api/state") => {
            let mut next: Dashboard = match serde_json::from_slice(request.body()) {
                Ok(next) => next,
                Err(e) => return text(StatusCode::BAD_REQUEST, format!("invalid dashboard data: {e}")),
            };
            if let Err(e) = next.validate() {
                return text(StatusCode::BAD_REQUEST, e);
            }
            let before = store.snapshot();
            // The page may hold an out-of-date account while a sign-in runs; only
            // the connect and disconnect requests change it.
            next.mail = before.mail.clone();
            let calendars_changed = before.calendars != next.calendars;
            let history_changed = before.read_history != next.read_history;
            let inbox_changed = before.read_notifications != next.read_notifications;
            match store.replace(next) {
                Ok(()) => {
                    if calendars_changed {
                        feeds.refresh_soon();
                    }
                    if history_changed {
                        recents.refresh_soon();
                    }
                    if inbox_changed {
                        inbox.refresh_soon();
                    }
                    reply(StatusCode::NO_CONTENT, "text/plain", &b""[..])
                }
                Err(e) => text(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("could not write {}: {e}", store.path().display()),
                ),
            }
        }
        _ => text(StatusCode::NOT_FOUND, String::from("not found")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Wakes = (std::sync::mpsc::Receiver<()>, std::sync::mpsc::Receiver<()>);

    fn background() -> (Background, Wakes) {
        let (feeds, feeds_wake) = Feeds::new();
        let (recents, recents_wake) = Recents::new();
        let (inbox, _) = Inbox::new();
        let unused = Arc::new(Store::open(std::env::temp_dir().join("glass-mail-unused.json")).expect("open"));
        let (mail, _) = Mailbox::new(unused);
        (Background { feeds, recents, inbox, media: Media::new().0, mail }, (feeds_wake, recents_wake))
    }

    fn request(method: Method, path: &str, body: &[u8]) -> Request<Vec<u8>> {
        Request::builder()
            .method(method)
            .uri(format!("app://localhost{path}"))
            .body(body.to_vec())
            .expect("valid test request")
    }

    #[test]
    fn saved_state_survives_reopen() {
        let path = std::env::temp_dir().join(format!("glass-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let store = Store::open(path.clone()).expect("open new store");
        let (bg, _wakes) = background();

        let body = br#"{"name":"Dan","tasks":[{"id":"1","title":"Ship it","done":false,"created":1}],"notes":[],"focus":{"2026-12-19":5}}"#;
        let put = handle(&store, &bg, &request(Method::PUT, "/api/state", body));
        assert_eq!(put.status(), StatusCode::NO_CONTENT);

        let reopened = Store::open(path.clone()).expect("reopen store");
        let get = handle(&reopened, &bg, &request(Method::GET, "/api/state", b""));
        let state: Dashboard = serde_json::from_slice(get.body()).expect("valid json");
        assert_eq!(state.name, "Dan");
        assert_eq!(state.tasks[0].title, "Ship it");
        assert_eq!(state.focus["2026-12-19"], 5);

        std::fs::remove_file(&path).expect("clean up test file");
    }

    #[test]
    fn rejects_malformed_data_without_writing() {
        let path = std::env::temp_dir().join(format!("glass-bad-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let store = Store::open(path.clone()).expect("open new store");
        let (bg, _wakes) = background();
        let put = handle(&store, &bg, &request(Method::PUT, "/api/state", b"{not json"));
        assert_eq!(put.status(), StatusCode::BAD_REQUEST);
        assert!(!path.exists());
    }

    #[test]
    fn rejects_bad_avatars() {
        let path = std::env::temp_dir().join(format!("glass-avatar-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let store = Store::open(path.clone()).expect("open new store");
        let (bg, _wakes) = background();
        let not_image = br#"{"avatar_image":"javascript:alert(1)"}"#;
        assert_eq!(handle(&store, &bg, &request(Method::PUT, "/api/state", not_image)).status(), StatusCode::BAD_REQUEST);
        let bad_color = br#"{"avatar_color":"red; background:url(x)"}"#;
        assert_eq!(handle(&store, &bg, &request(Method::PUT, "/api/state", bad_color)).status(), StatusCode::BAD_REQUEST);
        let huge = format!(r#"{{"avatar_image":"data:image/jpeg;base64,{}"}}"#, "A".repeat(400_000));
        assert_eq!(handle(&store, &bg, &request(Method::PUT, "/api/state", huge.as_bytes())).status(), StatusCode::BAD_REQUEST);
        assert!(!path.exists());

        let good = br##"{"avatar_image":"data:image/jpeg;base64,AAAA","avatar_color":"#7fd1ae"}"##;
        assert_eq!(handle(&store, &bg, &request(Method::PUT, "/api/state", good)).status(), StatusCode::NO_CONTENT);
        std::fs::remove_file(&path).expect("clean up test file");
    }

    #[test]
    fn serves_the_page() {
        let store = Store::open(std::env::temp_dir().join("glass-unused.json")).expect("open");
        let (bg, _wakes) = background();
        let page = handle(&store, &bg, &request(Method::GET, "/", b""));
        assert_eq!(page.status(), StatusCode::OK);
        assert!(std::str::from_utf8(page.body()).expect("utf8").contains("timer-toggle"));
        for script in ["/app.js", "/shell.js", "/sections.js", "/events.js", "/ai.js", "/weather.js", "/focus.js", "/messages.js", "/music.js", "/lyrics.js", "/mail.js"] {
            assert_eq!(handle(&store, &bg, &request(Method::GET, script, b"")).status(), StatusCode::OK, "{script}");
        }
    }

    #[test]
    fn calendar_links_are_checked_and_wake_the_downloader() {
        let path = std::env::temp_dir().join(format!("glass-cal-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let store = Store::open(path.clone()).expect("open new store");
        let (bg, (wake, _)) = background();
        let put = |body: &str| handle(&store, &bg, &request(Method::PUT, "/api/state", body.as_bytes())).status();

        for url in ["http://example.com/a.ics", "javascript:alert(1)", "file:///C:/secret.ics", "https://example.com/a b.ics"] {
            let body = format!(r##"{{"calendars":[{{"id":"c1","name":"Work","url":"{url}","color":"#8cc4ff"}}]}}"##);
            assert_eq!(put(&body), StatusCode::BAD_REQUEST, "{url}");
        }
        assert!(wake.try_recv().is_err());

        let good = r##"{"calendars":[{"id":"c1","name":"Work","url":"webcal://example.com/a.ics","color":"#8cc4ff"}]}"##;
        assert_eq!(put(good), StatusCode::NO_CONTENT);
        assert!(wake.try_recv().is_ok(), "adding a calendar starts a download");
        assert_eq!(put(good), StatusCode::NO_CONTENT);
        assert!(wake.try_recv().is_err(), "saving unrelated changes does not");
        assert_eq!(store.snapshot().calendars[0].fetch_url(), "https://example.com/a.ics");

        let events = handle(&store, &bg, &request(Method::GET, "/api/events", b""));
        assert_eq!(events.status(), StatusCode::OK);
        std::fs::remove_file(&path).expect("clean up test file");
    }

    #[test]
    fn pins_must_point_at_ai_sites_and_history_toggle_wakes_reader() {
        let path = std::env::temp_dir().join(format!("glass-pins-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let store = Store::open(path.clone()).expect("open new store");
        let (bg, (_, history_wake)) = background();
        let put = |body: &str| handle(&store, &bg, &request(Method::PUT, "/api/state", body.as_bytes())).status();

        let pin = |url: &str| format!(r#"{{"ai_pins":[{{"id":"p1","title":"Glass","url":"{url}","created":1}}]}}"#);
        assert_eq!(put(&pin("https://evil.com/chat")), StatusCode::BAD_REQUEST);
        assert_eq!(put(&pin("https://claude.ai/project/abc")), StatusCode::NO_CONTENT);
        assert!(history_wake.try_recv().is_err());

        assert_eq!(put(r#"{"read_history":true}"#), StatusCode::NO_CONTENT);
        assert!(history_wake.try_recv().is_ok(), "turning history on starts a read");

        let place = |lat: f64| format!(r#"{{"weather":{{"name":"London","region":"England","latitude":{lat},"longitude":-0.12}}}}"#);
        assert_eq!(put(&place(95.0)), StatusCode::BAD_REQUEST);
        assert_eq!(put(r#"{"weather_unit":"kelvin"}"#), StatusCode::BAD_REQUEST);
        assert_eq!(put(&place(51.5)), StatusCode::NO_CONTENT);
        let six = [r#"{"name":"Perth","region":"","latitude":-31.9,"longitude":115.8}"#; 6].join(",");
        assert_eq!(put(&format!(r#"{{"weather_cities":[{six}]}}"#)), StatusCode::BAD_REQUEST);
        assert_eq!(put(r#"{"weather_cities":[{"name":"Perth","region":"","latitude":-31.9,"longitude":115.8}]}"#), StatusCode::NO_CONTENT);
        assert_eq!(put(&place(51.5)), StatusCode::NO_CONTENT);
        assert_eq!(store.snapshot().weather.map(|w| w.name).as_deref(), Some("London"));

        let contact = |phone: &str| format!(r#"{{"contacts":[{{"id":"c1","name":"Sam","phone":"{phone}"}}]}}"#);
        assert_eq!(put(&contact("0400 111 222")), StatusCode::BAD_REQUEST);
        assert_eq!(put(&contact("61400111222")), StatusCode::NO_CONTENT);

        let planted = r#"{"mail":{"address":"me@evil.example","provider":"other","host":"evil.example","port":993}}"#;
        assert_eq!(put(planted), StatusCode::NO_CONTENT);
        assert!(store.snapshot().mail.is_none(), "only the connect request may set the mail account");
        let recent = handle(&store, &bg, &request(Method::GET, "/api/ai/recent", b""));
        assert_eq!(recent.status(), StatusCode::OK);
        std::fs::remove_file(&path).expect("clean up test file");
    }
}
