use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub done: bool,
    pub created: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub text: String,
    pub created: i64,
}

/// A calendar the widget reads through its iCal link. The link works like a
/// password for that calendar, so it stays in the local data file only.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CalendarSource {
    pub id: String,
    pub name: String,
    pub url: String,
    pub color: String,
}

/// A Claude, Gemini or ChatGPT chat or project the user pinned to the AI section.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AiPin {
    pub id: String,
    pub title: String,
    pub url: String,
    pub created: i64,
}

/// Someone the Messages section can open a WhatsApp chat with.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Contact {
    pub id: String,
    pub name: String,
    /// International number, digits only, such as `61400111222`.
    pub phone: String,
}

/// The mail account the Mail section reads. The app password is kept in
/// Windows Credential Manager, never here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MailAccount {
    pub address: String,
    /// `gmail`, `icloud`, `yahoo` or `other`.
    pub provider: String,
    pub host: String,
    pub port: u16,
}

impl MailAccount {
    pub fn validate(&self) -> Result<(), String> {
        let a = &self.address;
        let address_ok = a.len() <= 254 && a.contains('@') && !a.starts_with('@') && !a.ends_with('@') && !a.chars().any(|c| c.is_whitespace() || c.is_control());
        if !address_ok {
            return Err(String::from("Enter the full email address."));
        }
        let host_ok = !self.host.is_empty() && self.host.len() <= 253 && self.host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
        if !host_ok || self.port == 0 {
            return Err(String::from("Enter the mail server's IMAP address, such as imap.example.com."));
        }
        if !matches!(self.provider.as_str(), "gmail" | "icloud" | "yahoo" | "other") {
            return Err(String::from("unknown mail provider"));
        }
        Ok(())
    }
}

/// The place the weather is shown for, picked from a city search.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WeatherPlace {
    pub name: String,
    pub region: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Dashboard {
    pub name: String,
    pub tasks: Vec<Task>,
    pub notes: Vec<Note>,
    /// Focus minutes logged per day, keyed by `YYYY-MM-DD`.
    pub focus: BTreeMap<String, u32>,
    /// When each AI assistant was last opened from the widget (ms since epoch).
    pub ai_opened: BTreeMap<String, i64>,
    /// Profile picture as a small `data:image/...` URL, resized by the page.
    pub avatar_image: Option<String>,
    /// Background of the initial-letter avatar, as `#rrggbb`.
    pub avatar_color: String,
    pub calendars: Vec<CalendarSource>,
    pub ai_pins: Vec<AiPin>,
    /// Whether the AI section may list recent chats from the browser history.
    pub read_history: bool,
    /// Whether the Messages section may list messaging apps' notifications.
    pub read_notifications: bool,
    pub weather: Option<WeatherPlace>,
    /// More cities shown under the main one, as current weather only.
    pub weather_cities: Vec<WeatherPlace>,
    /// `"c"` or `"f"`.
    pub weather_unit: String,
    pub contacts: Vec<Contact>,
    /// Set and cleared only by the Mail connect and disconnect requests.
    pub mail: Option<MailAccount>,
}

pub const MAX_PINS: usize = 20;
pub const MAX_CONTACTS: usize = 30;
pub const MAX_CITIES: usize = 5;

pub const MAX_CALENDARS: usize = 10;
const MAX_URL_LEN: usize = 2048;

/// Largest profile picture accepted. The page shrinks pictures to 160x160,
/// which is far below this; the cap only stops a runaway data file.
pub const MAX_AVATAR_BYTES: usize = 300_000;

impl Dashboard {
    /// Checks the fields the page cannot be trusted to have kept sane.
    pub fn validate(&self) -> Result<(), String> {
        if let Some(image) = &self.avatar_image {
            if !image.starts_with("data:image/") {
                return Err(String::from("profile picture must be an image"));
            }
            if image.len() > MAX_AVATAR_BYTES {
                return Err(format!("profile picture is larger than {MAX_AVATAR_BYTES} bytes"));
            }
        }
        if !is_hex_color(&self.avatar_color) {
            return Err(String::from("avatar colour must look like #rrggbb"));
        }
        if self.calendars.len() > MAX_CALENDARS {
            return Err(format!("at most {MAX_CALENDARS} calendars can be connected"));
        }
        self.calendars.iter().try_for_each(CalendarSource::validate)?;
        if self.ai_pins.len() > MAX_PINS {
            return Err(format!("at most {MAX_PINS} links can be pinned"));
        }
        self.ai_pins.iter().try_for_each(AiPin::validate)?;
        if self.contacts.len() > MAX_CONTACTS {
            return Err(format!("at most {MAX_CONTACTS} contacts can be saved"));
        }
        self.contacts.iter().try_for_each(Contact::validate)?;
        if !matches!(self.weather_unit.as_str(), "c" | "f") {
            return Err(String::from("weather unit must be c or f"));
        }
        if self.weather_cities.len() > MAX_CITIES {
            return Err(format!("at most {MAX_CITIES} more cities can be added"));
        }
        self.weather_cities.iter().try_for_each(WeatherPlace::validate)?;
        self.weather.as_ref().map_or(Ok(()), WeatherPlace::validate)
    }
}

impl WeatherPlace {
    fn validate(&self) -> Result<(), String> {
        let name_len = self.name.trim().chars().count();
        if name_len == 0 || name_len > 100 || self.region.chars().count() > 120 {
            return Err(String::from("weather place name is missing or too long"));
        }
        let lat_ok = self.latitude.is_finite() && (-90.0..=90.0).contains(&self.latitude);
        let lon_ok = self.longitude.is_finite() && (-180.0..=180.0).contains(&self.longitude);
        if !lat_ok || !lon_ok {
            return Err(String::from("weather place has an impossible position"));
        }
        Ok(())
    }
}

fn is_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 64 && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

impl Contact {
    fn validate(&self) -> Result<(), String> {
        let name_len = self.name.trim().chars().count();
        if !is_id(&self.id) || name_len == 0 || name_len > 60 {
            return Err(String::from("contact needs a name of 1 to 60 characters"));
        }
        if !crate::links::is_phone(&self.phone) {
            return Err(String::from("contact number must be international digits, such as 61400111222"));
        }
        Ok(())
    }
}

impl AiPin {
    fn validate(&self) -> Result<(), String> {
        if !is_id(&self.id) {
            return Err(String::from("pin id is malformed"));
        }
        let title_len = self.title.trim().chars().count();
        if title_len == 0 || title_len > 80 {
            return Err(String::from("pin name must be 1 to 80 characters"));
        }
        if crate::history::ai_service(&self.url).is_none() {
            return Err(String::from("pinned links must be https:// links to Claude, Gemini or ChatGPT"));
        }
        Ok(())
    }
}

impl CalendarSource {
    fn validate(&self) -> Result<(), String> {
        if !is_id(&self.id) {
            return Err(String::from("calendar id is malformed"));
        }
        let name_len = self.name.trim().chars().count();
        if name_len == 0 || name_len > 60 {
            return Err(String::from("calendar name must be 1 to 60 characters"));
        }
        if !is_hex_color(&self.color) {
            return Err(String::from("calendar colour must look like #rrggbb"));
        }
        let lower = self.url.to_ascii_lowercase();
        let scheme_ok = lower.starts_with("https://") || lower.starts_with("webcal://");
        let clean = self.url.len() <= MAX_URL_LEN && !self.url.chars().any(|c| c.is_whitespace() || c.is_control());
        if !scheme_ok || !clean {
            return Err(String::from("calendar link must be an https:// or webcal:// address"));
        }
        Ok(())
    }

    /// `webcal://` is the same feed served over HTTPS.
    pub fn fetch_url(&self) -> String {
        match self.url.get(..9) {
            Some(scheme) if scheme.eq_ignore_ascii_case("webcal://") => format!("https://{}", &self.url[9..]),
            _ => self.url.clone(),
        }
    }
}

fn is_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

impl Default for Dashboard {
    fn default() -> Self {
        Self {
            name: String::from("there"),
            tasks: Vec::new(),
            notes: Vec::new(),
            focus: BTreeMap::new(),
            ai_opened: BTreeMap::new(),
            avatar_image: None,
            avatar_color: String::from("#8cc4ff"),
            calendars: Vec::new(),
            ai_pins: Vec::new(),
            read_history: false,
            read_notifications: false,
            weather: None,
            weather_cities: Vec::new(),
            weather_unit: String::from("c"),
            contacts: Vec::new(),
            mail: None,
        }
    }
}

pub struct Store {
    path: PathBuf,
    state: Mutex<Dashboard>,
}

impl Store {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let state = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{} is not a valid dashboard file: {e}", path.display()),
                )
            })?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Dashboard::default(),
            Err(e) => return Err(e),
        };
        Ok(Self { path, state: Mutex::new(state) })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn snapshot(&self) -> Dashboard {
        self.lock().clone()
    }

    /// Writes to a sibling temp file and renames it over the real one, so a
    /// crash mid-write never leaves a truncated data file behind.
    pub fn replace(&self, next: Dashboard) -> io::Result<()> {
        let mut guard = self.lock();
        let bytes = serde_json::to_vec_pretty(&next)?;
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, &bytes)?;
        std::fs::rename(&tmp, &self.path)?;
        *guard = next;
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Dashboard> {
        // A poisoned lock only means a panic happened mid-save; the last
        // committed state is still the in-memory value, so keep using it.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}
