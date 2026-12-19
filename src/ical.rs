//! Reads the events out of an iCalendar (`.ics`) feed, the format behind
//! Google's "secret address in iCal format", iCloud's public calendar links
//! and Outlook's published calendars. Repeating events are expanded only
//! inside the window the widget shows.

use std::collections::HashMap;

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, TimeZone, Utc};
use rrule::{RRule, RRuleSet, Tz, Unvalidated};
use serde::Serialize;

/// Caps that keep a huge or runaway feed from flooding the page.
const MAX_PER_SERIES: u16 = 500;
const MAX_EVENTS: usize = 5000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Event {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(flatten)]
    pub when: When,
}

/// All-day events travel as plain dates so the page never shifts them across
/// midnight; `end_date` is exclusive, as in iCalendar.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum When {
    AllDay { start_date: String, end_date: String },
    Timed { start_ms: i64, end_ms: i64 },
}

type Params = Vec<(String, String)>;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stamp {
    Date(NaiveDate),
    Time(DateTime<Tz>),
}

impl Stamp {
    /// All-day values count from local midnight, which is how the widget shows them.
    fn instant(self) -> Option<DateTime<Tz>> {
        match self {
            Stamp::Time(t) => Some(t),
            Stamp::Date(d) => localize(Tz::LOCAL, d.and_hms_opt(0, 0, 0)?),
        }
    }
}

#[derive(Debug, Default)]
struct Raw {
    uid: String,
    summary: String,
    location: Option<String>,
    start: Option<Stamp>,
    end: Option<Stamp>,
    duration: Option<Duration>,
    rrule: Option<String>,
    exdates: Vec<Stamp>,
    recurrence_id: Option<Stamp>,
    cancelled: bool,
}

impl Raw {
    fn length(&self, start: Stamp) -> Duration {
        let length = match (self.duration, start, self.end) {
            (Some(d), _, _) => d,
            (None, Stamp::Date(a), Some(Stamp::Date(b))) => b - a,
            (None, Stamp::Time(a), Some(Stamp::Time(b))) => b.signed_duration_since(a),
            (None, Stamp::Date(_), _) => Duration::days(1),
            (None, Stamp::Time(_), _) => Duration::zero(),
        };
        length.max(Duration::zero())
    }

    fn event_at(&self, at: Stamp, length: Duration) -> Option<Event> {
        let when = match at {
            Stamp::Date(day) => When::AllDay {
                start_date: day.format("%Y-%m-%d").to_string(),
                end_date: (day + length.max(Duration::days(1))).format("%Y-%m-%d").to_string(),
            },
            Stamp::Time(t) => When::Timed {
                start_ms: t.timestamp_millis(),
                end_ms: (t + length).timestamp_millis(),
            },
        };
        let title = if self.summary.trim().is_empty() { String::from("Busy") } else { self.summary.clone() };
        Some(Event { title, location: self.location.clone(), when })
    }
}

/// Events from `text` that overlap `[from, to)`, sorted by start.
pub fn events_between(text: &str, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<Event> {
    let raws = read_events(text);

    // A moved or cancelled single occurrence arrives as its own VEVENT with a
    // RECURRENCE-ID; the series must skip the original slot.
    let mut replaced: HashMap<&str, Vec<Stamp>> = HashMap::new();
    for raw in &raws {
        if let Some(id) = raw.recurrence_id {
            replaced.entry(raw.uid.as_str()).or_default().push(id);
        }
    }

    let mut out = Vec::new();
    for raw in raws.iter().filter(|r| !r.cancelled) {
        let Some(start) = raw.start else { continue };
        let length = raw.length(start);
        let starts = match (&raw.rrule, raw.recurrence_id) {
            (Some(rule), None) => {
                let skip = raw.exdates.iter().chain(replaced.get(raw.uid.as_str()).into_iter().flatten());
                // A rule the library cannot read still leaves the first occurrence.
                occurrences(rule, start, skip, from - length, to).unwrap_or_else(|| vec![start])
            }
            _ => vec![start],
        };
        out.extend(
            starts
                .into_iter()
                .filter_map(|at| raw.event_at(at, length))
                .filter(|e| overlaps(e, from, to)),
        );
        if out.len() >= MAX_EVENTS {
            out.truncate(MAX_EVENTS);
            break;
        }
    }
    out.sort_by_key(sort_key);
    out
}

fn occurrences<'a>(
    rule: &str,
    start: Stamp,
    skip: impl Iterator<Item = &'a Stamp>,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Option<Vec<Stamp>> {
    let rule: RRule<Unvalidated> = rule.parse().ok()?;
    let mut set: RRuleSet = rule.build(start.instant()?).ok()?;
    for stamp in skip {
        if let Some(at) = stamp.instant() {
            set = set.exdate(at);
        }
    }
    let result = set
        .after(from.with_timezone(&Tz::UTC))
        .before(to.with_timezone(&Tz::UTC))
        .all(MAX_PER_SERIES);
    let as_stamp = |at: DateTime<Tz>| match start {
        Stamp::Date(_) => Stamp::Date(at.with_timezone(&Tz::LOCAL).date_naive()),
        Stamp::Time(_) => Stamp::Time(at),
    };
    Some(result.dates.into_iter().map(as_stamp).collect())
}

fn overlaps(event: &Event, from: DateTime<Utc>, to: DateTime<Utc>) -> bool {
    let (start, end) = match &event.when {
        When::Timed { start_ms, end_ms } => (*start_ms, (*end_ms).max(start_ms + 1)),
        When::AllDay { start_date, end_date } => {
            let ms = |d: &str| {
                NaiveDate::parse_from_str(d, "%Y-%m-%d")
                    .ok()
                    .and_then(|d| d.and_hms_opt(0, 0, 0))
                    .and_then(|t| localize(Tz::LOCAL, t))
                    .map(|t| t.timestamp_millis())
            };
            match (ms(start_date), ms(end_date)) {
                (Some(s), Some(e)) => (s, e),
                _ => return false,
            }
        }
    };
    start < to.timestamp_millis() && end > from.timestamp_millis()
}

fn sort_key(event: &Event) -> (String, i64) {
    match &event.when {
        When::AllDay { start_date, .. } => (start_date.clone(), i64::MIN),
        When::Timed { start_ms, .. } => {
            let day = Utc.timestamp_millis_opt(*start_ms).single().map(|t| {
                t.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string()
            });
            (day.unwrap_or_default(), *start_ms)
        }
    }
}

fn read_events(text: &str) -> Vec<Raw> {
    let text = unfold(text);
    let mut out = Vec::new();
    let mut current: Option<Raw> = None;
    // Depth of components (alarms and the like) nested inside the current event.
    let mut nested = 0usize;
    for line in text.lines() {
        let Some((name, params, value)) = split_line(line) else { continue };
        match name.as_str() {
            "BEGIN" if current.is_some() => nested += 1,
            "BEGIN" if value.trim().eq_ignore_ascii_case("VEVENT") => current = Some(Raw::default()),
            "END" if nested > 0 => nested -= 1,
            "END" if value.trim().eq_ignore_ascii_case("VEVENT") => out.extend(current.take()),
            _ if nested > 0 => {}
            _ => {
                if let Some(raw) = current.as_mut() {
                    apply_property(raw, &name, &params, value);
                }
            }
        }
    }
    out
}

fn apply_property(raw: &mut Raw, name: &str, params: &[(String, String)], value: &str) {
    match name {
        "UID" => raw.uid = value.trim().to_string(),
        "SUMMARY" => raw.summary = unescape(value),
        "LOCATION" => raw.location = Some(unescape(value)).filter(|l| !l.trim().is_empty()),
        "DTSTART" => raw.start = parse_stamp(params, value),
        "DTEND" => raw.end = parse_stamp(params, value),
        "DURATION" => raw.duration = parse_duration(value.trim()),
        "RRULE" => raw.rrule = Some(value.trim().to_string()),
        "EXDATE" => raw.exdates.extend(value.split(',').filter_map(|v| parse_stamp(params, v))),
        "RECURRENCE-ID" => raw.recurrence_id = parse_stamp(params, value),
        "STATUS" => raw.cancelled = value.trim().eq_ignore_ascii_case("CANCELLED"),
        _ => {}
    }
}

/// Long lines are folded onto continuation lines that start with a space or tab.
fn unfold(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n").replace("\n ", "").replace("\n\t", "")
}

/// Splits `NAME;PARAM=VALUE:value`; a colon inside a quoted parameter is not the separator.
fn split_line(line: &str) -> Option<(String, Params, &str)> {
    let mut quoted = false;
    let colon = line.char_indices().find_map(|(i, c)| match c {
        '"' => {
            quoted = !quoted;
            None
        }
        ':' if !quoted => Some(i),
        _ => None,
    })?;
    let mut head = line[..colon].split(';');
    let name = head.next()?.trim().to_ascii_uppercase();
    let params = head
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.trim().to_ascii_uppercase(), v.trim().trim_matches('"').to_string()))
        .collect();
    Some((name, params, &line[colon + 1..]))
}

fn param<'a>(params: &'a [(String, String)], key: &str) -> Option<&'a str> {
    params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out.trim().to_string()
}

fn parse_stamp(params: &[(String, String)], value: &str) -> Option<Stamp> {
    let value = value.trim();
    if param(params, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE")) || value.len() == 8 {
        return NaiveDate::parse_from_str(value, "%Y%m%d").ok().map(Stamp::Date);
    }
    let (text, utc) = match value.strip_suffix('Z') {
        Some(text) => (text, true),
        None => (value, false),
    };
    let naive = NaiveDateTime::parse_from_str(text, "%Y%m%dT%H%M%S").ok()?;
    let tz = if utc { Tz::UTC } else { param(params, "TZID").and_then(zone).unwrap_or(Tz::LOCAL) };
    localize(tz, naive).map(Stamp::Time)
}

/// Windows zone names that Outlook writes into published calendars, mapped to
/// their IANA equivalents (from the Unicode CLDR windowsZones table).
const WINDOWS_ZONES: [(&str, &str); 24] = [
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("UTC", "UTC"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("Eastern Standard Time", "America/New_York"),
    ("Central Standard Time", "America/Chicago"),
    ("Mountain Standard Time", "America/Denver"),
    ("US Mountain Standard Time", "America/Phoenix"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("Alaskan Standard Time", "America/Anchorage"),
    ("Hawaiian Standard Time", "Pacific/Honolulu"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("India Standard Time", "Asia/Kolkata"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
];

/// Resolves an IANA zone name, also when a feed prefixes it with a path such as
/// `/mozilla.org/20050126_1/Europe/London`, or a common Windows zone name.
/// Anything else falls back to the computer's own zone.
fn zone(name: &str) -> Option<Tz> {
    let name = name.trim_matches('"');
    if let Some((_, iana)) = WINDOWS_ZONES.iter().find(|(windows, _)| windows.eq_ignore_ascii_case(name)) {
        return iana.parse::<chrono_tz::Tz>().ok().map(Tz::Tz);
    }
    let mut rest = name;
    loop {
        if let Ok(tz) = rest.parse::<chrono_tz::Tz>() {
            return Some(Tz::Tz(tz));
        }
        rest = rest.split_once('/')?.1;
    }
}

/// Times that fall in a daylight-saving gap move forward an hour, as calendar apps do.
fn localize(tz: Tz, naive: NaiveDateTime) -> Option<DateTime<Tz>> {
    tz.from_local_datetime(&naive)
        .earliest()
        .or_else(|| tz.from_local_datetime(&(naive + Duration::hours(1))).earliest())
}

fn parse_duration(value: &str) -> Option<Duration> {
    let (negative, value) = match value.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, value.strip_prefix('+').unwrap_or(value)),
    };
    let mut seconds = 0i64;
    let mut number = String::new();
    for c in value.strip_prefix('P')?.chars() {
        let unit = match c {
            '0'..='9' => {
                number.push(c);
                continue;
            }
            'T' => continue,
            'W' => 604_800,
            'D' => 86_400,
            'H' => 3_600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        seconds += number.parse::<i64>().ok()? * unit;
        number.clear();
    }
    Some(Duration::seconds(if negative { -seconds } else { seconds }))
}

#[cfg(test)]
#[path = "ical_tests.rs"]
mod tests;
