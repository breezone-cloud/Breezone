#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;
use chrono::NaiveDateTime;

const PARIS: Tz = chrono_tz::Europe::Paris;
const MANIFEST: &str = include_str!("../manifest.json");
const URL: &str = "https://agenda.example.com/private-1/basic.ics";

/// A local time in France.
fn at(s: &str) -> i64 {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap().and_local_timezone(PARIS).unwrap().timestamp()
}

fn file(events: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:Famille\r\n{events}END:VCALENDAR\r\n")
}

fn event(lines: &[&str]) -> String {
    format!("BEGIN:VEVENT\r\n{}\r\nEND:VEVENT\r\n", lines.join("\r\n"))
}

/// The local starts of the events between two local times.
fn starts(events: &str, from: &str, until: &str) -> Vec<String> {
    let c = Calendar::parse(&file(events), PARIS).unwrap();
    c.between(at(from), at(until)).iter().map(|o| DateTime::from_timestamp(o.from, 0).unwrap().with_timezone(&PARIS).format("%Y-%m-%d %H:%M").to_string()).collect()
}

fn rule(start: &str, rule: &str, from: &str, until: &str) -> Vec<String> {
    let e = event(&["UID:1", &format!("DTSTART;TZID=Europe/Paris:{start}"), "DURATION:PT1H", &format!("RRULE:{rule}")]);
    starts(&e, from, until)
}

#[test]
fn repeated_events() {
    // Every weekday, for years; the clocks change on 28 March 2027 and it stays at 8:30.
    let days = rule("20150105T083000", "FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR", "2027-03-26 00:00", "2027-03-31 00:00");
    assert_eq!(days, ["2027-03-26 08:30", "2027-03-29 08:30", "2027-03-30 08:30"]);
    let every_other = rule("20261201T100000", "FREQ=WEEKLY;INTERVAL=2", "2026-12-10 00:00", "2027-01-15 00:00");
    assert_eq!(every_other, ["2026-12-15 10:00", "2026-12-29 10:00", "2027-01-12 10:00"]);
    let count = rule("20261220T090000", "FREQ=DAILY;COUNT=3", "2026-12-21 00:00", "2027-01-15 00:00");
    assert_eq!(count, ["2026-12-21 09:00", "2026-12-22 09:00"]);
    let until = rule("20261220T090000", "FREQ=DAILY;UNTIL=20261222T080000Z", "2026-12-21 00:00", "2027-01-15 00:00");
    assert_eq!(until, ["2026-12-21 09:00", "2026-12-22 09:00"], "the last one included");
    let second_tuesday = rule("20260113T180000", "FREQ=MONTHLY;BYDAY=2TU", "2026-12-01 00:00", "2027-02-01 00:00");
    assert_eq!(second_tuesday, ["2026-12-08 18:00", "2027-01-12 18:00"]);
    let last_friday = rule("20260130T180000", "FREQ=MONTHLY;BYDAY=-1FR", "2026-12-01 00:00", "2027-02-01 00:00");
    assert_eq!(last_friday, ["2026-12-25 18:00", "2027-01-29 18:00"]);
    let last_workday = rule("20260130T180000", "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1", "2026-10-01 00:00", "2026-12-01 00:00");
    assert_eq!(last_workday, ["2026-10-30 18:00", "2026-11-30 18:00"]);
    // The 31st: only the months that have one; the last day of each.
    assert_eq!(rule("20260131T120000", "FREQ=MONTHLY", "2026-10-15 00:00", "2027-01-15 00:00"), ["2026-10-31 12:00", "2026-12-31 12:00"]);
    assert_eq!(rule("20260131T120000", "FREQ=MONTHLY;BYMONTHDAY=-1", "2026-11-15 00:00", "2027-01-15 00:00"), ["2026-11-30 12:00", "2026-12-31 12:00"]);
    // A birthday; a leap day; Thanksgiving.
    assert_eq!(rule("19800103T000000", "FREQ=YEARLY", "2026-12-22 00:00", "2027-02-22 00:00"), ["2027-01-03 00:00"]);
    assert_eq!(rule("20240229T000000", "FREQ=YEARLY", "2025-01-01 00:00", "2028-12-31 00:00"), ["2028-02-29 00:00"]);
    assert_eq!(rule("20201126T190000", "FREQ=YEARLY;BYMONTH=11;BYDAY=4TH", "2026-01-01 00:00", "2026-12-31 00:00"), ["2026-11-26 19:00"]);
}

#[test]
fn exceptions_moved_and_cancelled_ones() {
    let series =
        event(&["UID:s", "DTSTART;TZID=Europe/Paris:20261207T180000", "DTEND;TZID=Europe/Paris:20261207T190000", "RRULE:FREQ=WEEKLY", "EXDATE;TZID=Europe/Paris:20261214T180000"]);
    let moved = event(&["UID:s", "RECURRENCE-ID:20261221T170000Z", "DTSTART;TZID=Europe/Paris:20261222T200000", "DTEND;TZID=Europe/Paris:20261222T210000"]);
    let cancelled = event(&["UID:s", "RECURRENCE-ID;TZID=Europe/Paris:20261228T180000", "DTSTART;TZID=Europe/Paris:20261228T180000", "STATUS:CANCELLED"]);
    let all = format!("{series}{moved}{cancelled}");
    assert_eq!(starts(&all, "2026-12-01 00:00", "2027-01-05 00:00"), ["2026-12-07 18:00", "2026-12-22 20:00", "2027-01-04 18:00"]);
}

#[test]
fn files_as_they_come() {
    // Windows zones, a long line cut, an alarm in the event, escaped text, a rule not understood.
    let e = "BEGIN:VEVENT\r\nUID:1\r\nDTSTART;TZID=\"Romance Standard Time\":20261222T090000\r\nDTEND;TZID=\"Romance Standard Time\":20261222T100000\r\nSUMMARY;LANGUAGE=fr:Réunion\\, salle\r\n  2\\nétage\r\nBEGIN:VALARM\r\nTRIGGER:-PT15M\r\nSUMMARY:Alarme\r\nDURATION:PT5M\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VTODO\r\nSUMMARY:À faire\r\nDTSTART:20261222T090000Z\r\nEND:VTODO\r\n";
    let c = Calendar::parse(&file(e), PARIS).unwrap();
    assert_eq!(c.name.as_deref(), Some("Famille"));
    let o = c.between(at("2026-12-22 00:00"), at("2026-12-23 00:00"));
    assert_eq!(o, [Occurrence { from: at("2026-12-22 09:00"), until: at("2026-12-22 10:00"), all_day: false, title: "Réunion, salle 2 étage".into() }]);
    for (line, start) in [
        ("DTSTART:20261222T080000Z", "2026-12-22 09:00"),
        ("DTSTART:20261222T080000", "2026-12-22 08:00"),
        ("DTSTART;TZID=GMT+0500:20261222T080000", "2026-12-22 04:00"),
        ("DTSTART;TZID=/freeassociation.sourceforge.net/Europe/London:20261222T080000", "2026-12-22 09:00"),
        ("DTSTART;TZID=Nowhere:20261222T080000", "2026-12-22 08:00"),
        ("DTSTART;VALUE=DATE:20261222", "2026-12-22 00:00"),
    ] {
        assert_eq!(starts(&event(&[line]), "2026-12-22 00:00", "2026-12-23 00:00"), [start], "{line}");
    }
    assert!(Calendar::parse("<html>Sign in</html>", PARIS).is_none());
    // Broken on purpose: nothing of it, and no panic.
    for broken in ["DTSTART:2026", "DTSTART:20261222T9é0000", "DTSTART:20261322", "RRULE:FREQ=DAILY;BYDAY=é", "DTSTART"] {
        assert!(starts(&event(&[broken]), "2026-12-22 00:00", "2026-12-23 00:00").is_empty(), "{broken}");
    }
    let odd = event(&["DTSTART:20261222T080000Z", "RRULE:FREQ=WEEKLY;BYDAY=é,ZZ,XMO;INTERVAL=0;COUNT=x"]);
    assert_eq!(starts(&odd, "2026-12-22 00:00", "2026-12-23 00:00").len(), 1);
}

#[test]
fn whole_days_last_from_midnight_to_midnight() {
    let e = event(&["DTSTART;VALUE=DATE:20270327", "DTEND;VALUE=DATE:20270329", "SUMMARY:Week-end"]);
    let c = Calendar::parse(&file(&e), PARIS).unwrap();
    // 47 hours: the clocks go forward on the 28th.
    let o = &c.between(at("2027-03-28 12:00"), at("2027-04-28 00:00"))[0];
    assert_eq!((o.from, o.until), (at("2027-03-27 00:00"), at("2027-03-29 00:00")));
}

fn at_home(now: &str, body: &str, words: &str) -> Agendas {
    testing::reset();
    testing::set_now(at(now));
    testing::answer("GET", URL, 200, body.as_bytes().to_vec());
    testing::open(json!({"words": words, "timezone": "Europe/Paris"}), Some(json!({"url": URL.replace("https", "webcal")})))
}

fn day() -> String {
    file(
        &[
            event(&["UID:1", "DTSTART;TZID=Europe/Paris:20261222T090000", "DTEND;TZID=Europe/Paris:20261222T100000", "SUMMARY:Dentiste"]),
            event(&["UID:2", "DTSTART;VALUE=DATE:20261223", "DTEND;VALUE=DATE:20261224", "SUMMARY:Télétravail (Annecy)"]),
        ]
        .concat(),
    )
}

#[test]
fn what_is_on_and_what_comes_next() {
    let a = at_home("2026-12-22 08:45", &day(), "teletravail, congés, Télétravail");
    let s = testing::check(&a, MANIFEST);
    assert_eq!(s.len(), 3, "the calendar and two words");
    let of = |now: &str, r: &str| {
        testing::set_now(at(now));
        a.read().unwrap().into_iter().find(|(x, _)| x == r).unwrap().1
    };
    let before = &s["cal:file"];
    assert_eq!((&before["busy"], &before["next_title"], &before["next_in"], &before["next_at"]), (&json!(false), &json!("Dentiste"), &json!(15), &json!("2026-12-22 09:00")));
    let during = of("2026-12-22 09:00", "cal:file");
    assert_eq!((&during["busy"], &during["title"], &during["ends_in"], &during["next_at"]), (&json!(true), &json!("Dentiste"), &json!(60), &json!("2026-12-23")));
    assert_eq!(of("2026-12-22 10:00", "cal:file")["busy"], false);
    assert_eq!(of("2026-12-22 09:30", "word:teletravail")["busy"], false);
    let home = of("2026-12-23 00:00", "word:teletravail");
    assert_eq!((&home["busy"], &home["next_at"]), (&json!(true), &Value::Null));
    assert_eq!(of("2026-12-23 12:00", "word:conges")["busy"], false);
}

#[test]
fn a_calendar_away_keeps_what_was_read_a_refused_one_says_so() {
    let a = at_home("2026-12-22 08:00", &day(), "");
    a.read().unwrap();
    testing::answer("GET", URL, 503, b"".to_vec());
    testing::set_now(at("2026-12-22 09:30"));
    assert_eq!(a.read().unwrap()[0].1["busy"], true);
    // Asked again after five minutes only.
    let asked = testing::requests().len();
    a.read().unwrap();
    assert_eq!(testing::requests().len(), asked);
    testing::answer("GET", URL, 403, b"".to_vec());
    testing::set_now(at("2026-12-22 09:40"));
    assert!(matches!(a.read(), Err(Error::Invalid(_))));
    testing::answer("GET", URL, 200, day().into_bytes());
    testing::set_now(at("2026-12-22 09:50"));
    assert!(a.read().is_err(), "half an hour after a refusal");
    testing::set_now(at("2026-12-22 10:11"));
    assert!(a.read().is_ok());
}

#[test]
fn the_address_is_never_shown() {
    let a = at_home("2026-12-22 08:00", &day(), "");
    a.read().unwrap();
    let said = format!("{} {:?}", a.diagnostic().unwrap(), testing::logs());
    assert!(!said.contains("private-1") && !said.contains("Dentiste"), "{said}");
    // Sent elsewhere: only the server is named, and the password never leaves for it.
    testing::respond("GET", URL, |_, _| host::Answer {
        status: 302,
        headers: vec![breezone_module_sdk::bindings::breezone::module::types::Header { name: "location".into(), value: "https://other.example.org/private-1".into() }],
        body: vec![],
    });
    testing::set_now(at("2026-12-22 08:20"));
    let Err(Error::Invalid(m)) = a.read() else { panic!() };
    assert!(m.contains("other.example.org") && !m.contains("private-1"), "{m}");
}

#[test]
fn the_calendars_of_an_account() {
    testing::reset();
    testing::set_now(at("2026-12-22 09:30"));
    let answer = |url: &str, method: &str, inner: &str| {
        testing::answer(method, url, 207, format!(r#"<multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">{inner}</multistatus>"#).into_bytes());
    };
    let account = "https://caldav.icloud.com";
    answer(
        account,
        "PROPFIND",
        "<response><href>/</href><propstat><prop><current-user-principal><href>/12/principal/</href></current-user-principal></prop></propstat></response>",
    );
    answer(
        "https://caldav.icloud.com/12/principal/",
        "PROPFIND",
        "<response><href>/12/principal/</href><propstat><prop><C:calendar-home-set><href>https://p42-caldav.icloud.com:443/12/calendars/</href></C:calendar-home-set></prop></propstat></response>",
    );
    let calendar = |path: &str, name: &str, kind: &str, holds: &str| {
        format!("<response><href>/12/calendars/{path}/</href><propstat><prop><displayname>{name}</displayname><resourcetype><collection/>{kind}</resourcetype><C:supported-calendar-component-set><C:comp name=\"{holds}\"/></C:supported-calendar-component-set></prop></propstat></response>")
    };
    let list = [
        calendar("", "Tout", "", "VEVENT"),
        calendar("home", "Maison", "<C:calendar/>", "VEVENT"),
        calendar("work", "Travail", "<C:calendar/>", "VEVENT"),
        calendar("todo", "Rappels", "<C:calendar/>", "VTODO"),
    ];
    answer("https://p42-caldav.icloud.com:443/12/calendars/", "PROPFIND", &list.concat());
    let events = format!("<response><href>/1.ics</href><propstat><prop><C:calendar-data><![CDATA[{}]]></C:calendar-data></prop></propstat></response>", day());
    answer("https://p42-caldav.icloud.com:443/12/calendars/home/", "REPORT", &events);
    testing::answer("REPORT", "https://p42-caldav.icloud.com:443/12/calendars/work/", 500, b"".to_vec());

    let a: Agendas = testing::open(json!({"username": "moi", "timezone": "Europe/Paris"}), Some(json!({"url": account, "password": "abcd"})));
    let s = testing::check(&a, MANIFEST);
    assert_eq!(s.len(), 2, "neither the folder nor the reminders: {s:?}");
    assert_eq!((&s["cal:home"]["title"], &s["cal:work"]["busy"]), (&json!("Dentiste"), &json!(false)));
    let names: Vec<String> = a.describe().unwrap().devices.into_iter().map(|d| d.name).collect();
    assert_eq!(names, ["Maison", "Travail"]);
}
