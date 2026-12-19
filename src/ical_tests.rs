use chrono::{TimeZone, Utc};

use super::{events_between, Event, When};

fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, min, 0).single().expect("valid test time")
}

fn ms(y: i32, m: u32, d: u32, h: u32, min: u32) -> i64 {
    utc(y, m, d, h, min).timestamp_millis()
}

fn feed(events: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{events}END:VCALENDAR\r\n")
}

fn december(text: &str) -> Vec<Event> {
    events_between(text, utc(2026, 11, 1, 0, 0), utc(2027, 2, 1, 0, 0))
}

fn timed(event: &Event) -> (i64, i64) {
    match event.when {
        When::Timed { start_ms, end_ms } => (start_ms, end_ms),
        When::AllDay { .. } => panic!("expected a timed event, got {event:?}"),
    }
}

fn all_day(event: &Event) -> (&str, &str) {
    match &event.when {
        When::AllDay { start_date, end_date } => (start_date, end_date),
        When::Timed { .. } => panic!("expected an all-day event, got {event:?}"),
    }
}

#[test]
fn reads_folded_and_escaped_text() {
    let text = feed(
        "BEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Team\\, weekly sync with a very long title that the server\r\n  folded\r\n\
         LOCATION:Room 4\\; east wing\r\nDTSTART:20261219T150000Z\r\nDTEND:20261219T160000Z\r\nEND:VEVENT\r\n",
    );
    let events = december(&text);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].title, "Team, weekly sync with a very long title that the server folded");
    assert_eq!(events[0].location.as_deref(), Some("Room 4; east wing"));
    assert_eq!(timed(&events[0]), (ms(2026, 12, 19, 15, 0), ms(2026, 12, 19, 16, 0)));
}

#[test]
fn all_day_events_keep_their_dates() {
    let text = feed(
        "BEGIN:VEVENT\r\nUID:one\r\nSUMMARY:Holiday\r\nDTSTART;VALUE=DATE:20261224\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:trip\r\nSUMMARY:Trip\r\nDTSTART;VALUE=DATE:20261228\r\nDTEND;VALUE=DATE:20261231\r\nEND:VEVENT\r\n",
    );
    let events = december(&text);
    assert_eq!(all_day(&events[0]), ("2026-12-24", "2026-12-25"));
    assert_eq!(all_day(&events[1]), ("2026-12-28", "2026-12-31"));
}

#[test]
fn converts_named_time_zones() {
    let text = feed(
        "BEGIN:VEVENT\r\nUID:ny\r\nSUMMARY:New York call\r\nDTSTART;TZID=America/New_York:20261219T090000\r\nDURATION:PT30M\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:win\r\nSUMMARY:Outlook call\r\nDTSTART;TZID=Pacific Standard Time:20261219T120000\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:moz\r\nSUMMARY:Tokyo call\r\nDTSTART;TZID=\"/mozilla.org/20050126_1/Asia/Tokyo\":20261220T090000\r\nEND:VEVENT\r\n",
    );
    let events = december(&text);
    assert_eq!(timed(&events[0]), (ms(2026, 12, 19, 14, 0), ms(2026, 12, 19, 14, 30)));
    assert_eq!(timed(&events[1]).0, ms(2026, 12, 19, 20, 0));
    assert_eq!(timed(&events[2]).0, ms(2026, 12, 20, 0, 0));
}

#[test]
fn expands_weekly_series_with_skips_and_moves() {
    let text = feed(
        "BEGIN:VEVENT\r\nUID:standup\r\nSUMMARY:Standup\r\nDTSTART;TZID=Europe/London:20261201T100000\r\n\
         DTEND;TZID=Europe/London:20261201T101500\r\nRRULE:FREQ=WEEKLY;COUNT=4\r\n\
         EXDATE;TZID=Europe/London:20261208T100000\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:standup\r\nSUMMARY:Standup (moved)\r\nRECURRENCE-ID;TZID=Europe/London:20261215T100000\r\n\
         DTSTART;TZID=Europe/London:20261215T140000\r\nDTEND;TZID=Europe/London:20261215T141500\r\nEND:VEVENT\r\n",
    );
    let events = december(&text);
    let starts: Vec<(&str, i64)> = events.iter().map(|e| (e.title.as_str(), timed(e).0)).collect();
    assert_eq!(
        starts,
        vec![
            ("Standup", ms(2026, 12, 1, 10, 0)),
            ("Standup (moved)", ms(2026, 12, 15, 14, 0)),
            ("Standup", ms(2026, 12, 22, 10, 0)),
        ]
    );
    assert_eq!(timed(&events[2]).1, ms(2026, 12, 22, 10, 15));
}

#[test]
fn expands_repeating_all_day_events() {
    let text = feed(
        "BEGIN:VEVENT\r\nUID:d\r\nSUMMARY:Conference\r\nDTSTART;VALUE=DATE:20261201\r\nRRULE:FREQ=DAILY;UNTIL=20261203\r\nEND:VEVENT\r\n",
    );
    let events = december(&text);
    let days: Vec<&str> = events.iter().map(|e| all_day(e).0).collect();
    assert_eq!(days, vec!["2026-12-01", "2026-12-02", "2026-12-03"]);
}

#[test]
fn skips_cancelled_events_and_alarm_text() {
    let text = feed(
        "BEGIN:VEVENT\r\nUID:x\r\nSUMMARY:Called off\r\nSTATUS:CANCELLED\r\nDTSTART:20261219T150000Z\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:y\r\nSUMMARY:Dentist\r\nDTSTART:20261221T090000Z\r\n\
         BEGIN:VALARM\r\nACTION:DISPLAY\r\nSUMMARY:Reminder text\r\nEND:VALARM\r\nEND:VEVENT\r\n",
    );
    let events = december(&text);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].title, "Dentist");
}

#[test]
fn leaves_out_events_outside_the_window() {
    let text = feed(
        "BEGIN:VEVENT\r\nUID:old\r\nSUMMARY:Long ago\r\nDTSTART:20200101T090000Z\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:yearly\r\nSUMMARY:Birthday\r\nDTSTART;VALUE=DATE:20101219\r\nRRULE:FREQ=YEARLY\r\nEND:VEVENT\r\n",
    );
    let events = december(&text);
    assert_eq!(events.len(), 1);
    assert_eq!(all_day(&events[0]), ("2026-12-19", "2026-12-20"));
}

#[test]
fn long_running_series_still_reach_the_window() {
    let text = feed(
        "BEGIN:VEVENT\r\nUID:w\r\nSUMMARY:Weekly review\r\nDTSTART:20180105T090000Z\r\nRRULE:FREQ=WEEKLY\r\nEND:VEVENT\r\n\
         BEGIN:VEVENT\r\nUID:d\r\nSUMMARY:Daily check-in\r\nDTSTART:20200101T080000Z\r\nRRULE:FREQ=DAILY\r\nEND:VEVENT\r\n",
    );
    let events = events_between(&text, utc(2026, 12, 1, 0, 0), utc(2026, 12, 8, 0, 0));
    let weekly = events.iter().filter(|e| e.title == "Weekly review").count();
    let daily = events.iter().filter(|e| e.title == "Daily check-in").count();
    assert_eq!((weekly, daily), (1, 7), "{events:#?}");
}
