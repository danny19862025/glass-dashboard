//! The newest emails in the inbox, read over IMAP with an app password.
//! The inbox is opened read-only (EXAMINE), so reading never marks mail as
//! read, and only the headers of the last few messages are fetched.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::store::{MailAccount, Store};

const REFRESH_EVERY: Duration = Duration::from_secs(180);
const TIMEOUT: Duration = Duration::from_secs(20);
pub const LATEST: u32 = 10;

/// Mail services with a known IMAP server, and the page in `links` that opens each.
pub const PROVIDERS: [(&str, &str); 3] = [("gmail", "imap.gmail.com"), ("icloud", "imap.mail.me.com"), ("yahoo", "imap.mail.yahoo.com")];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Email {
    pub from: String,
    pub subject: String,
    /// Milliseconds since the Unix epoch; 0 when the message has no readable date.
    pub time: i64,
    pub unread: bool,
}

/// Reads sender, subject and date from a message's raw header block.
pub fn email_from_header(header: &[u8], seen: bool) -> Email {
    let parsed = mail_parser::MessageParser::default().parse_headers(header);
    let from = parsed
        .as_ref()
        .and_then(|m| m.from())
        .and_then(|a| a.first())
        .and_then(|a| a.name().or(a.address()))
        .unwrap_or("Unknown sender");
    let subject = parsed.as_ref().and_then(|m| m.subject()).unwrap_or("(no subject)");
    let time = parsed.as_ref().and_then(|m| m.date()).map_or(0, |d| d.to_timestamp() * 1000);
    Email { from: from.trim().to_string(), subject: subject.trim().to_string(), time, unread: !seen }
}

fn open(account: &MailAccount) -> Result<native_tls::TlsStream<TcpStream>, String> {
    let unreachable = |e: &dyn std::fmt::Display| format!("Could not reach {}: {e}", account.host);
    let addr = (account.host.as_str(), account.port)
        .to_socket_addrs()
        .map_err(|e| unreachable(&e))?
        .next()
        .ok_or_else(|| format!("{} has no address", account.host))?;
    let tcp = TcpStream::connect_timeout(&addr, TIMEOUT).map_err(|e| unreachable(&e))?;
    tcp.set_read_timeout(Some(TIMEOUT)).map_err(|e| unreachable(&e))?;
    tcp.set_write_timeout(Some(TIMEOUT)).map_err(|e| unreachable(&e))?;
    let tls = native_tls::TlsConnector::new().map_err(|e| unreachable(&e))?;
    tls.connect(&account.host, tcp).map_err(|e| unreachable(&e))
}

/// Signs in, reads the newest headers and signs out. Error messages never
/// include the password.
pub fn read_latest(account: &MailAccount, password: &str) -> Result<Vec<Email>, String> {
    let mut client = imap::Client::new(open(account)?);
    client.read_greeting().map_err(|e| format!("The mail server did not answer: {e}"))?;
    let mut session = client.login(&account.address, password).map_err(|(e, _)| match e {
        imap::Error::No(reason) | imap::Error::Bad(reason) => refusal(account, &reason, password),
        other => format!("Could not sign in: {other}"),
    })?;
    let read = |session: &mut imap::Session<_>| -> imap::error::Result<Vec<Email>> {
        let exists = session.examine("INBOX")?.exists;
        if exists == 0 {
            return Ok(Vec::new());
        }
        let first = exists.saturating_sub(LATEST - 1).max(1);
        let fetches = session.fetch(format!("{first}:{exists}"), "(FLAGS RFC822.HEADER)")?;
        Ok(fetches
            .iter()
            .filter_map(|f| f.header().map(|h| email_from_header(h, f.flags().contains(&imap::types::Flag::Seen))))
            .collect())
    };
    let result = read(&mut session).map_err(|e| format!("Could not read the inbox: {e}"));
    if let Err(e) = session.logout() {
        eprintln!("mail server did not take the sign-out: {e}");
    }
    let mut emails = result?;
    emails.sort_by_key(|e| std::cmp::Reverse(e.time));
    Ok(emails)
}

/// Explains a refused sign-in using the server's own words, which say whether
/// the password, the account or a setting is the problem. The password is
/// scrubbed from them in case a server ever repeats it.
pub fn refusal(account: &MailAccount, reason: &str, password: &str) -> String {
    let mut said = reason.trim().to_string();
    if !password.is_empty() {
        said = said.replace(password, "(password)");
    }
    let lower = said.to_lowercase();
    let hint = if lower.contains("application-specific") || lower.contains("app password") {
        "This account needs an app password, not your normal password."
    } else if lower.contains("web browser") || lower.contains("webalert") {
        "Sign in to this mail account in a web browser once, then try again."
    } else if lower.contains("invalid credentials") {
        "Make sure the app password was created in this same account (check which account is selected on the app passwords page), or create a new one."
    } else {
        "Check the address, the provider and the app password."
    };
    let who = format!("{} at {}", account.address, account.host);
    if said.is_empty() {
        format!("Sign-in as {who} was refused. {hint}")
    } else {
        format!("Sign-in as {who} was refused: {said}. {hint}")
    }
}

/// App passwords never contain spaces; Gmail shows its own in four groups
/// with spaces, and a copy often picks up a line break too.
pub fn clean_password(raw: &str) -> String {
    raw.chars().filter(|c| !c.is_whitespace()).collect()
}

/// What the page sends to connect an account.
#[derive(Deserialize)]
pub struct ConnectRequest {
    pub address: String,
    pub provider: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    pub password: String,
}

impl ConnectRequest {
    /// Fills in the server for known providers and checks the rest.
    pub fn account(&self) -> Result<MailAccount, String> {
        let host = match PROVIDERS.iter().find(|(name, _)| *name == self.provider) {
            Some((_, host)) => host.to_string(),
            None if self.provider == "other" => self.host.trim().to_ascii_lowercase(),
            None => return Err(String::from("unknown mail provider")),
        };
        let port = if self.provider == "other" && self.port != 0 { self.port } else { 993 };
        let account = MailAccount { address: self.address.trim().to_string(), provider: self.provider.clone(), host, port };
        account.validate()?;
        let password = clean_password(&self.password);
        if password.is_empty() || password.len() > 256 {
            return Err(String::from("Paste the app password."));
        }
        Ok(account)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Off,
    Connecting,
    Loading,
    Ok,
    Error,
}

#[derive(Debug, Clone, Serialize)]
struct View {
    status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    emails: Vec<Email>,
}

pub struct Mailbox {
    view: Mutex<View>,
    wake: Sender<()>,
    store: Arc<Store>,
}

impl Mailbox {
    pub fn new(store: Arc<Store>) -> (Arc<Self>, Receiver<()>) {
        let (wake, rx) = mpsc::channel();
        let view = View { status: Status::Off, message: None, emails: Vec::new() };
        (Arc::new(Self { view: Mutex::new(view), wake, store }), rx)
    }

    pub fn refresh_soon(&self) {
        if self.wake.send(()).is_err() {
            eprintln!("the mail thread has stopped; the inbox will not refresh");
        }
    }

    pub fn snapshot_json(&self) -> serde_json::Result<Vec<u8>> {
        serde_json::to_vec(&*self.lock())
    }

    /// Tries the account on a background thread. Only a sign-in that works is
    /// kept: the password goes to Credential Manager and the account to the data file.
    pub fn connect(self: &Arc<Self>, request: ConnectRequest) -> Result<(), String> {
        let account = request.account()?;
        let password = clean_password(&request.password);
        *self.lock() = View { status: Status::Connecting, message: None, emails: Vec::new() };
        let mailbox = Arc::clone(self);
        let spawned = std::thread::Builder::new().name(String::from("mail sign-in")).spawn(move || {
            let view = match read_latest(&account, &password).and_then(|emails| mailbox.keep(account, &password).map(|()| emails)) {
                Ok(emails) => View { status: Status::Ok, message: None, emails },
                Err(message) => View { status: Status::Error, message: Some(message), emails: Vec::new() },
            };
            *mailbox.lock() = view;
        });
        spawned.map(|_| ()).map_err(|e| format!("could not start signing in: {e}"))
    }

    fn keep(&self, account: MailAccount, password: &str) -> Result<(), String> {
        crate::secret::save_mail_password(&account.address, password).map_err(|e| format!("Could not save the password: {e}"))?;
        let mut next = self.store.snapshot();
        next.mail = Some(account);
        self.store.replace(next).map_err(|e| format!("Could not save the account: {e}"))
    }

    pub fn disconnect(&self) -> Result<(), String> {
        crate::secret::forget_mail_password().map_err(|e| format!("Could not remove the saved password: {e}"))?;
        let mut next = self.store.snapshot();
        next.mail = None;
        self.store.replace(next).map_err(|e| format!("Could not save: {e}"))?;
        *self.lock() = View { status: Status::Off, message: None, emails: Vec::new() };
        Ok(())
    }

    fn refresh(&self) {
        let Some(account) = self.store.snapshot().mail else {
            if self.lock().status != Status::Connecting {
                *self.lock() = View { status: Status::Off, message: None, emails: Vec::new() };
            }
            return;
        };
        if self.lock().status == Status::Off {
            self.lock().status = Status::Loading;
        }
        let result = match crate::secret::mail_password() {
            Ok(Some(password)) => read_latest(&account, &password),
            Ok(None) => Err(String::from("The saved password is gone. Connect the account again.")),
            Err(e) => Err(format!("Could not read the saved password: {e}")),
        };
        let mut view = self.lock();
        match result {
            Ok(emails) => *view = View { status: Status::Ok, message: None, emails },
            // Keep the last list on screen when a refresh fails.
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

pub fn start(store: Arc<Store>) -> Arc<Mailbox> {
    let (mailbox, wake) = Mailbox::new(store);
    let worker = Arc::clone(&mailbox);
    crate::worker::run("mail", wake, REFRESH_EVERY, move || worker.refresh());
    mailbox
}

#[cfg(test)]
mod tests {
    use super::{email_from_header, ConnectRequest};

    #[test]
    fn headers_become_sender_subject_and_time() {
        let header = b"From: =?UTF-8?Q?Sam_Carter?= <sam@example.com>\r\nSubject: =?UTF-8?B?Q2Fmw6kgYXQgNg==?=\r\nDate: Sat, 19 Dec 2026 18:30:00 +0000\r\n\r\n";
        let email = email_from_header(header, false);
        assert_eq!(email.from, "Sam Carter");
        assert_eq!(email.subject, "Caf\u{e9} at 6");
        assert_eq!(email.time, 1_797_705_000_000);
        assert!(email.unread);

        let bare = email_from_header(b"From: alerts@example.com\r\n\r\n", true);
        assert_eq!((bare.from.as_str(), bare.subject.as_str(), bare.unread), ("alerts@example.com", "(no subject)", false));
    }

    /// `.invalid` never resolves, so this checks the failure path without contacting anyone.
    #[test]
    #[ignore = "uses DNS"]
    fn unreachable_servers_give_a_plain_error_without_the_password() {
        let account = request("other", "test@example.invalid", "imap.example.invalid", "secret-pw").account().expect("valid");
        let error = super::read_latest(&account, "secret-pw").expect_err("cannot connect");
        assert!(error.starts_with("Could not reach imap.example.invalid"), "{error}");
        assert!(!error.contains("secret-pw"));
    }

    #[test]
    fn pasted_passwords_lose_spaces_and_refusals_keep_the_server_reason() {
        assert_eq!(super::clean_password(" abcd efgh\tijkl mnop\r\n"), "abcdefghijklmnop");
        assert_eq!(super::clean_password("ab12-cd34-ef56-gh78"), "ab12-cd34-ef56-gh78");

        let account = request("gmail", "me@gmail.com", "", "pw").account().expect("valid");
        let bad = super::refusal(&account, "[AUTHENTICATIONFAILED] Invalid credentials (Failure)", "pw123");
        assert!(bad.starts_with("Sign-in as me@gmail.com at imap.gmail.com was refused"), "{bad}");
        assert!(bad.contains("Invalid credentials"), "{bad}");
        let gmail = super::refusal(&account, "[ALERT] Application-specific password required: https://support.google.com/accounts/answer/185833 (Failure)", "pw");
        assert!(gmail.contains("needs an app password"), "{gmail}");
        let echoed = super::refusal(&account, "LOGIN failed for secret-pw", "secret-pw");
        assert!(!echoed.contains("secret-pw"), "{echoed}");
    }

    fn request(provider: &str, address: &str, host: &str, password: &str) -> ConnectRequest {
        ConnectRequest { address: address.into(), provider: provider.into(), host: host.into(), port: 0, password: password.into() }
    }

    #[test]
    fn providers_fill_in_their_server_and_bad_input_is_refused() {
        let gmail = request("gmail", " me@gmail.com ", "evil.example", "abcd efgh").account().expect("valid");
        assert_eq!((gmail.host.as_str(), gmail.port, gmail.address.as_str()), ("imap.gmail.com", 993, "me@gmail.com"));
        let other = request("other", "me@example.org", "Mail.Example.org", "pw").account().expect("valid");
        assert_eq!(other.host, "mail.example.org");
        assert!(request("outlook", "me@outlook.com", "", "pw").account().is_err());
        assert!(request("gmail", "not-an-address", "", "pw").account().is_err());
        assert!(request("other", "me@example.org", "bad host/", "pw").account().is_err());
        assert!(request("gmail", "me@gmail.com", "", "  ").account().is_err());
    }
}
