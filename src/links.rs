//! Everything the widget opens outside itself. The page names a page from these
//! lists or passes a WhatsApp number and draft; it never supplies a URL, so
//! nothing in the page can make the widget open anything else.

pub const AI_PAGES: [(&str, &str); 3] = [
    ("claude", "https://claude.ai/recents"),
    ("gemini", "https://gemini.google.com/app"),
    ("chatgpt", "https://chatgpt.com/"),
];

const PAGES: [(&str, &str); 8] = [
    ("phonelink", "ms-phone:"),
    ("googlemessages", "https://messages.google.com/web/conversations"),
    ("github", "https://github.com/danny19862025/glass-dashboard"),
    ("website", "https://danny19862025.github.io/glass-dashboard/"),
    ("gmail", "https://mail.google.com/mail/u/0/#inbox"),
    ("icloud", "https://www.icloud.com/mail/"),
    ("yahoo", "https://mail.yahoo.com/"),
    ("coffee", "https://buymeacoffee.com/danny1986"),
];

/// Longest draft passed to WhatsApp; it keeps the link well under URL limits.
pub const MAX_DRAFT_CHARS: usize = 2000;

pub fn page(name: &str) -> Option<String> {
    match name {
        "whatsapp" => return Some(whatsapp_url(None, "", has_handler("whatsapp"))),
        "telegram" => return Some(telegram_url(None, has_handler("tg"))),
        _ => {}
    }
    PAGES.iter().find(|(n, _)| *n == name).map(|(_, url)| url.to_string())
}

/// International number, digits only, as WhatsApp links expect it.
pub fn is_phone(value: &str) -> bool {
    (6..=15).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit()) && !value.starts_with('0')
}

/// Parses `<digits>` or `<digits>\n<draft>` into a link that opens the chat
/// with the draft typed in. The user still presses send in WhatsApp.
pub fn whatsapp_message(body: &str) -> Option<String> {
    let (phone, draft) = body.split_once('\n').unwrap_or((body, ""));
    if !is_phone(phone) || draft.chars().count() > MAX_DRAFT_CHARS {
        return None;
    }
    Some(whatsapp_url(Some(phone), draft, has_handler("whatsapp")))
}

/// Opens the Telegram chat with the person who has this number, if they
/// share it on Telegram. Telegram links cannot carry a draft for a number.
pub fn telegram_chat(phone: &str) -> Option<String> {
    is_phone(phone).then(|| telegram_url(Some(phone), has_handler("tg")))
}

/// The desktop app when it is installed, Telegram Web otherwise.
fn telegram_url(phone: Option<&str>, app: bool) -> String {
    match (phone, app) {
        (None, true) => String::from("tg://"),
        (None, false) => String::from("https://web.telegram.org/"),
        (Some(p), true) => format!("tg://resolve?phone={p}"),
        (Some(p), false) => format!("https://t.me/+{p}"),
    }
}

/// The desktop app when it is installed, WhatsApp Web otherwise.
fn whatsapp_url(phone: Option<&str>, draft: &str, app: bool) -> String {
    let text = if draft.is_empty() { String::new() } else { format!("text={}", encode(draft)) };
    match (phone, app) {
        (None, true) => String::from("whatsapp://"),
        (None, false) => String::from("https://web.whatsapp.com/"),
        (Some(p), true) if text.is_empty() => format!("whatsapp://send?phone={p}"),
        (Some(p), true) => format!("whatsapp://send?phone={p}&{text}"),
        (Some(p), false) if text.is_empty() => format!("https://wa.me/{p}"),
        (Some(p), false) => format!("https://wa.me/{p}?{text}"),
    }
}

/// Percent-encodes everything but RFC 3986 unreserved characters.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Whether an app has registered itself for `scheme:` links.
#[cfg(windows)]
fn has_handler(scheme: &str) -> bool {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CLASSES_ROOT, RRF_RT_REG_SZ};

    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (key, value) = (wide(scheme), wide("URL Protocol"));
    // SAFETY: both names are NUL-terminated; no data is read back, only whether the value exists.
    let status = unsafe {
        RegGetValueW(HKEY_CLASSES_ROOT, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut())
    };
    status == ERROR_SUCCESS
}

#[cfg(target_os = "macos")]
fn has_handler(scheme: &str) -> bool {
    let app = match scheme {
        "whatsapp" => "WhatsApp",
        "tg" => "Telegram",
        _ => return false,
    };
    std::process::Command::new("/usr/bin/open")
        .args(["-Ra", app])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn has_handler(_scheme: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::{is_phone, page, telegram_chat, telegram_url, whatsapp_message, whatsapp_url};

    #[test]
    fn drafts_are_encoded_into_the_link() {
        let web = whatsapp_url(Some("61400111222"), "Hi & bye #1\nok", false);
        assert_eq!(web, "https://wa.me/61400111222?text=Hi%20%26%20bye%20%231%0Aok");
        let app = whatsapp_url(Some("61400111222"), "café", true);
        assert_eq!(app, "whatsapp://send?phone=61400111222&text=caf%C3%A9");
        assert_eq!(whatsapp_url(Some("447700900123"), "", false), "https://wa.me/447700900123");
        assert_eq!(whatsapp_url(None, "", false), "https://web.whatsapp.com/");
    }

    #[test]
    fn telegram_chats_open_by_number() {
        assert_eq!(telegram_url(Some("61400111222"), true), "tg://resolve?phone=61400111222");
        assert_eq!(telegram_url(Some("61400111222"), false), "https://t.me/+61400111222");
        assert!(telegram_chat("0400111222").is_none());
        assert!(telegram_chat("61400111222&domain=x").is_none());
    }

    #[test]
    fn only_international_numbers_are_accepted() {
        assert!(is_phone("61400111222"));
        assert!(!is_phone("0400111222"));
        assert!(!is_phone("+61400111222"));
        assert!(!is_phone("6140011122x"));
        assert!(!is_phone("12345"));
        assert!(whatsapp_message("61400111222\nhello").is_some());
        assert!(whatsapp_message("61400111222&text=x").is_none());
        assert!(whatsapp_message(&format!("61400111222\n{}", "a".repeat(2001))).is_none());
    }

    #[test]
    fn only_listed_pages_open() {
        assert_eq!(page("coffee").as_deref(), Some("https://buymeacoffee.com/danny1986"));
        assert!(page("whatsapp").is_some());
        assert!(page("telegram").is_some());
        assert_eq!(page("website").as_deref(), Some("https://danny19862025.github.io/glass-dashboard/"));
        assert!(page("https://example.com").is_none());
        assert!(page("").is_none());
    }
}
