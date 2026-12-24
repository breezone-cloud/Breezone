//! iCalendar (RFC 5545): the events of a file and when each takes place in a window, repeated ones
//! included. Tolerant: an event that cannot be read is left out, never the file.

use chrono::{DateTime, Datelike, Days, Duration, FixedOffset, LocalResult, Months, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Weekday};
use chrono_tz::Tz;
use std::collections::{HashMap, HashSet};

/// An event at one of its times (unix time; `until` excluded).
#[derive(Debug, Clone, PartialEq)]
pub struct Occurrence {
    pub from: i64,
    pub until: i64,
    pub all_day: bool,
    pub title: String,
}

/// An event without a duration (a reminder) is held so long, to be seen.
const MOMENT: i64 = 120;
/// Periods of a rule looked at, at most.
const MAX_PERIODS: u32 = 40_000;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Zone {
    Named(Tz),
    Fixed(FixedOffset),
}

impl Zone {
    fn unix(self, t: NaiveDateTime) -> i64 {
        fn of<T: TimeZone>(z: &T, t: NaiveDateTime) -> i64 {
            match z.from_local_datetime(&t) {
                LocalResult::Single(d) | LocalResult::Ambiguous(d, _) => d.timestamp(),
                // The hour skipped when summer time begins: the one after.
                LocalResult::None => z.from_local_datetime(&(t + Duration::hours(1))).earliest().map_or_else(|| t.and_utc().timestamp(), |d| d.timestamp()),
            }
        }
        match self {
            Zone::Named(z) => of(&z, t),
            Zone::Fixed(z) => of(&z, t),
        }
    }

    fn local(self, unix: i64) -> NaiveDateTime {
        let utc = DateTime::from_timestamp(unix, 0).unwrap_or_default();
        match self {
            Zone::Named(z) => utc.with_timezone(&z).naive_local(),
            Zone::Fixed(z) => utc.with_timezone(&z).naive_local(),
        }
    }
}

/// The names Windows gives its zones (Outlook, Exchange).
const WINDOWS: &[(&str, &str)] = &[
    ("Romance Standard Time", "Europe/Paris"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("Russian Standard Time", "Europe/Moscow"),
    ("Morocco Standard Time", "Africa/Casablanca"),
    ("Mauritius Standard Time", "Indian/Mauritius"),
    ("SA Western Standard Time", "America/Martinique"),
    ("SA Eastern Standard Time", "America/Cayenne"),
    ("Eastern Standard Time", "America/New_York"),
    ("Central Standard Time", "America/Chicago"),
    ("Mountain Standard Time", "America/Denver"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("Atlantic Standard Time", "America/Halifax"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("China Standard Time", "Asia/Shanghai"),
    ("India Standard Time", "Asia/Kolkata"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
];

fn zone(id: &str, home: Tz) -> Zone {
    let id = id.trim().trim_matches('"');
    if let Some((_, name)) = WINDOWS.iter().find(|(w, _)| w.eq_ignore_ascii_case(id)) {
        return Zone::Named(name.parse().unwrap_or(home));
    }
    // "/freeassociation.sourceforge.net/Europe/Paris": the end of it is the name.
    let named = std::iter::successors(Some(id.trim_start_matches('/')), |s| s.split_once('/').map(|(_, rest)| rest)).find_map(|s| s.parse::<Tz>().ok());
    if let Some(z) = named {
        return Zone::Named(z);
    }
    // "GMT+1100", "UTC+02:00".
    let fixed = id.strip_prefix("GMT").or_else(|| id.strip_prefix("UTC")).and_then(|o| {
        let digits: String = o.get(1..)?.chars().filter(char::is_ascii_digit).collect();
        let (h, m) = (digits.get(..2)?.parse::<i32>().ok()?, digits.get(2..4).map_or(Some(0), |m| m.parse::<i32>().ok())?);
        FixedOffset::east_opt((h * 3600 + m * 60) * if o.starts_with('-') { -1 } else { 1 })
    });
    fixed.map_or(Zone::Named(home), Zone::Fixed)
}

/// A line of the file: its name, its parameters, its value.
struct Line<'a> {
    name: String,
    params: Vec<(String, &'a str)>,
    value: &'a str,
}

impl<'a> Line<'a> {
    fn of(line: &'a str) -> Option<Self> {
        let mut quoted = false;
        let colon = line.char_indices().find(|(_, c)| {
            if *c == '"' {
                quoted = !quoted;
            }
            *c == ':' && !quoted
        })?;
        let mut head = line[..colon.0].split(';');
        let name = head.next()?.trim().to_ascii_uppercase();
        let params = head.filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_ascii_uppercase(), v)).collect();
        Some(Self { name, params, value: line[colon.0 + 1..].trim_end() })
    }

    fn param(&self, name: &str) -> Option<&'a str> {
        self.params.iter().find(|(k, _)| k == name).map(|(_, v)| *v)
    }
}

/// `\,`, `\;`, `\n`: as written, on one line.
fn text(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n' | 'N') => out.push(' '),
                Some(c) => out.push(c),
                None => {}
            },
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A date, or a date and time with its zone.
#[derive(Debug, Clone, Copy, PartialEq)]
struct When {
    at: NaiveDateTime,
    zone: Zone,
    all_day: bool,
}

impl When {
    fn parse(value: &str, tzid: Option<&str>, home: Tz) -> Option<Self> {
        let v = value.trim();
        let day = NaiveDate::parse_from_str(v.get(..8)?, "%Y%m%d").ok()?;
        let Some(time) = v.get(9..) else { return Some(Self { at: day.and_time(NaiveTime::MIN), zone: Zone::Named(home), all_day: true }) };
        let n = |r: std::ops::Range<usize>| time.get(r).and_then(|s| s.parse::<u32>().ok());
        let at = day.and_hms_opt(n(0..2)?, n(2..4)?, n(4..6).unwrap_or(0).min(59))?;
        let zone = if time.ends_with(['Z', 'z']) { Zone::Named(Tz::UTC) } else { tzid.map_or(Zone::Named(home), |id| zone(id, home)) };
        Some(Self { at, zone, all_day: false })
    }

    fn list(line: &Line<'_>, home: Tz) -> Vec<Self> {
        line.value.split(',').filter_map(|v| Self::parse(v.split('/').next()?, line.param("TZID"), home)).collect()
    }

    fn unix(self) -> i64 {
        self.zone.unix(self.at)
    }
}

/// `P1DT2H30M`, `PT15M`, `P2W`, in seconds.
fn duration(v: &str) -> Option<i64> {
    let v = v.trim().trim_start_matches('+').strip_prefix('P')?;
    let (mut total, mut n) = (0i64, 0i64);
    for c in v.chars() {
        let unit = match c {
            '0'..='9' => {
                n = n.saturating_mul(10).saturating_add(i64::from(c as u32 - '0' as u32));
                continue;
            }
            'T' => continue,
            'W' => 7 * 86_400,
            'D' => 86_400,
            'H' => 3600,
            'M' => 60,
            'S' => 1,
            _ => return None,
        };
        total = total.saturating_add(n.saturating_mul(unit));
        n = 0;
    }
    Some(total)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// A recurrence rule, its days worked out in the local time of the event.
#[derive(Debug, Clone)]
struct Rule {
    freq: Freq,
    interval: u32,
    count: Option<u32>,
    until: Option<When>,
    /// (which one, 0 for all; the day)
    by_day: Vec<(i32, Weekday)>,
    by_month_day: Vec<i32>,
    by_month: Vec<u32>,
    by_year_day: Vec<i32>,
    by_week: Vec<i32>,
    by_position: Vec<i32>,
    week_start: Weekday,
}

fn weekday(v: &str) -> Option<Weekday> {
    Some(match v {
        "MO" => Weekday::Mon,
        "TU" => Weekday::Tue,
        "WE" => Weekday::Wed,
        "TH" => Weekday::Thu,
        "FR" => Weekday::Fri,
        "SA" => Weekday::Sat,
        "SU" => Weekday::Sun,
        _ => return None,
    })
}

fn last_of_month(d: NaiveDate) -> u32 {
    d.with_day(1).and_then(|d| d.checked_add_months(Months::new(1))).and_then(|d| d.pred_opt()).map_or(28, |d| d.day())
}

impl Rule {
    fn parse(value: &str, home: Tz) -> Option<Self> {
        let value = value.to_ascii_uppercase();
        let parts: HashMap<&str, &str> = value.split(';').filter_map(|p| p.trim().split_once('=')).collect();
        fn numbers<T: std::str::FromStr>(v: Option<&&str>) -> Vec<T> {
            v.map(|v| v.split(',').filter_map(|n| n.trim().trim_start_matches('+').parse().ok()).collect()).unwrap_or_default()
        }
        let freq = match *parts.get("FREQ")? {
            "DAILY" => Freq::Daily,
            "WEEKLY" => Freq::Weekly,
            "MONTHLY" => Freq::Monthly,
            "YEARLY" => Freq::Yearly,
            // Several times a day: not something of an agenda.
            _ => return None,
        };
        let by_day = parts.get("BYDAY").map(|v| {
            v.split(',')
                .filter_map(|d| {
                    let d = d.trim();
                    let (n, day) = d.split_at_checked(d.len().checked_sub(2)?)?;
                    Some((if n.is_empty() { 0 } else { n.trim_start_matches('+').parse().ok()? }, weekday(day)?))
                })
                .collect()
        });
        Some(Self {
            freq,
            interval: parts.get("INTERVAL").and_then(|n| n.parse().ok()).unwrap_or(1).clamp(1, 1000),
            count: parts.get("COUNT").and_then(|n| n.parse().ok()),
            until: parts.get("UNTIL").and_then(|u| When::parse(u, None, home)),
            by_day: by_day.unwrap_or_default(),
            by_month_day: numbers(parts.get("BYMONTHDAY")),
            by_month: numbers(parts.get("BYMONTH")),
            by_year_day: numbers(parts.get("BYYEARDAY")),
            by_week: numbers(parts.get("BYWEEKNO")),
            by_position: numbers(parts.get("BYSETPOS")),
            week_start: parts.get("WKST").and_then(|d| weekday(d)).unwrap_or(Weekday::Mon),
        })
    }

    /// The first day of the `n`th period from the one of `start`, and the day after its last.
    fn period(&self, start: NaiveDate, n: u32) -> Option<(NaiveDate, NaiveDate)> {
        let step = n.checked_mul(self.interval)?;
        Some(match self.freq {
            Freq::Daily => {
                let d = start.checked_add_days(Days::new(u64::from(step)))?;
                (d, d.succ_opt()?)
            }
            Freq::Weekly => {
                let first = start.checked_sub_days(Days::new(u64::from(start.weekday().days_since(self.week_start))))?;
                let d = first.checked_add_days(Days::new(7 * u64::from(step)))?;
                (d, d.checked_add_days(Days::new(7))?)
            }
            Freq::Monthly => {
                let d = start.with_day(1)?.checked_add_months(Months::new(step))?;
                (d, d.checked_add_months(Months::new(1))?)
            }
            Freq::Yearly => {
                let year = start.year().checked_add(i32::try_from(step).ok()?)?;
                (NaiveDate::from_ymd_opt(year, 1, 1)?, NaiveDate::from_ymd_opt(year + 1, 1, 1)?)
            }
        })
    }

    /// Whether `d` is one of the days of the rule, for an event that began on `start`.
    fn takes(&self, d: NaiveDate, start: NaiveDate) -> bool {
        let from_end = |n: i32, len: u32| if n < 0 { len as i32 + 1 + n } else { n };
        if !self.by_month.is_empty() && !self.by_month.contains(&d.month()) {
            return false;
        }
        let month_len = last_of_month(d);
        let year_len = if NaiveDate::from_ymd_opt(d.year(), 2, 29).is_some() { 366 } else { 365 };
        if !self.by_month_day.is_empty() && !self.by_month_day.iter().any(|n| from_end(*n, month_len) == d.day() as i32) {
            return false;
        }
        if !self.by_year_day.is_empty() && !self.by_year_day.iter().any(|n| from_end(*n, year_len) == d.ordinal() as i32) {
            return false;
        }
        if !self.by_week.is_empty() && !self.by_week.contains(&(d.iso_week().week() as i32)) {
            return false;
        }
        if !self.by_day.is_empty() {
            // "The second Tuesday": of the month, or of the year for a yearly rule without months.
            let (day, len) = if self.freq == Freq::Yearly && self.by_month.is_empty() { (d.ordinal(), year_len) } else { (d.day(), month_len) };
            let (nth, from_last) = ((day as i32 - 1) / 7 + 1, -((len as i32 - day as i32) / 7 + 1));
            let counted = matches!(self.freq, Freq::Monthly | Freq::Yearly);
            return self.by_day.iter().any(|(n, w)| *w == d.weekday() && (*n == 0 || !counted || *n == nth || *n == from_last));
        }
        // Nothing said of the days: those of the first event.
        if !self.by_month_day.is_empty() || !self.by_year_day.is_empty() {
            return true;
        }
        match self.freq {
            Freq::Daily => true,
            Freq::Weekly => d.weekday() == start.weekday(),
            Freq::Monthly => d.day() == start.day(),
            Freq::Yearly if !self.by_week.is_empty() => d.weekday() == start.weekday(),
            Freq::Yearly => d.day() == start.day() && (!self.by_month.is_empty() || d.month() == start.month()),
        }
    }

    /// The starts of an event that began at `first`, from `from` (local days) to `until` (unix time).
    fn starts(&self, first: When, from: NaiveDate, until: i64) -> Vec<When> {
        let start = first.at.date();
        let stop = self.until.map(|u| if u.all_day { u.at.date().and_hms_opt(23, 59, 59).map_or(i64::MAX, |t| first.zone.unix(t)) } else { u.unix() });
        // Without a count, the periods long past are skipped.
        let past = (from - start).num_days().max(0) as u32;
        let skip = if self.count.is_some() {
            0
        } else {
            let longest = match self.freq {
                Freq::Daily => 1,
                Freq::Weekly => 7,
                Freq::Monthly => 31,
                Freq::Yearly => 366,
            };
            (past / longest / self.interval).saturating_sub(1)
        };
        let (mut out, mut given) = (vec![], 0u32);
        for n in skip..skip.saturating_add(MAX_PERIODS) {
            let Some((a, b)) = self.period(start, n) else { break };
            if first.zone.unix(a.and_time(NaiveTime::MIN)) > until {
                break;
            }
            let days: Vec<NaiveDate> = a.iter_days().take_while(|d| *d < b).filter(|d| self.takes(*d, start)).collect();
            let chosen: Vec<NaiveDate> = if self.by_position.is_empty() {
                days
            } else {
                let len = days.len() as i32;
                days.iter().enumerate().filter(|(i, _)| self.by_position.iter().any(|p| *p == *i as i32 + 1 || *p == *i as i32 - len)).map(|(_, d)| *d).collect()
            };
            for d in chosen.into_iter().filter(|d| *d >= start) {
                let w = When { at: d.and_time(first.at.time()), ..first };
                let at = w.unix();
                if at > until || stop.is_some_and(|s| at > s) || self.count.is_some_and(|c| given >= c) {
                    return out;
                }
                given += 1;
                if d >= from {
                    out.push(w);
                }
            }
        }
        out
    }
}

/// An event as written.
#[derive(Debug, Clone, Default)]
struct Event {
    uid: String,
    title: String,
    cancelled: bool,
    start: Option<When>,
    end: Option<When>,
    lasts: Option<i64>,
    rule: Option<Rule>,
    more: Vec<When>,
    except: Vec<When>,
    /// It takes the place of that one of the series.
    replaces: Option<When>,
}

impl Event {
    fn at(&self, w: When) -> Option<Occurrence> {
        let start = self.start?;
        let until = if w.all_day {
            let days = match (self.end, self.lasts) {
                (Some(e), _) => (e.at.date() - start.at.date()).num_days(),
                (None, Some(s)) => s / 86_400,
                _ => 1,
            };
            // By the days: one of them may last 23 or 25 hours.
            w.zone.unix(w.at + Duration::days(days.max(1)))
        } else {
            let lasts = self.end.map(|e| e.unix() - start.unix()).or(self.lasts).unwrap_or(0);
            w.unix() + if lasts > 0 { lasts } else { MOMENT }
        };
        Some(Occurrence { from: w.unix(), until, all_day: w.all_day, title: self.title.clone() })
    }

    fn excepted(&self, w: When) -> bool {
        self.except.iter().any(|x| if x.all_day { x.at.date() == w.at.date() } else { x.unix() == w.unix() })
    }
}

/// The name of the calendar (`X-WR-CALNAME`), and its events.
pub struct Calendar {
    pub name: Option<String>,
    events: Vec<Event>,
}

impl Calendar {
    /// `None`: not a calendar.
    pub fn parse(file: &str, home: Tz) -> Option<Self> {
        // A long line goes on, on the next ones that begin with a space.
        let file = file.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "");
        if !file.trim_start().get(..15).is_some_and(|s| s.eq_ignore_ascii_case("BEGIN:VCALENDAR")) {
            return None;
        }
        let mut out = Self { name: None, events: vec![] };
        let mut inside: Vec<String> = vec![];
        let mut e = Event::default();
        for line in file.lines().filter_map(Line::of) {
            match line.name.as_str() {
                "BEGIN" => {
                    inside.push(line.value.trim().to_ascii_uppercase());
                    if inside.last().is_some_and(|c| c == "VEVENT") {
                        e = Event::default();
                    }
                    continue;
                }
                "END" => {
                    if inside.pop().is_some_and(|c| c == "VEVENT") && e.start.is_some() {
                        out.events.push(std::mem::take(&mut e));
                    }
                    continue;
                }
                _ => {}
            }
            let when = || When::parse(line.value, line.param("TZID"), home);
            match (inside.last().map(String::as_str), line.name.as_str()) {
                (Some("VCALENDAR"), "X-WR-CALNAME") => out.name = Some(text(line.value)).filter(|n| !n.is_empty()),
                (Some("VEVENT"), "UID") => e.uid = line.value.to_string(),
                (Some("VEVENT"), "SUMMARY") => e.title = text(line.value).chars().take(200).collect(),
                (Some("VEVENT"), "STATUS") => e.cancelled = line.value.trim().eq_ignore_ascii_case("CANCELLED"),
                (Some("VEVENT"), "DTSTART") => e.start = when(),
                (Some("VEVENT"), "DTEND") => e.end = when(),
                (Some("VEVENT"), "DURATION") => e.lasts = duration(line.value),
                (Some("VEVENT"), "RRULE") => e.rule = Rule::parse(line.value, home),
                (Some("VEVENT"), "RDATE") => e.more.extend(When::list(&line, home)),
                (Some("VEVENT"), "EXDATE") => e.except.extend(When::list(&line, home)),
                (Some("VEVENT"), "RECURRENCE-ID") => e.replaces = when(),
                _ => {}
            }
        }
        Some(out)
    }

    /// What takes place between `from` and `until` (unix time), in order.
    pub fn between(&self, from: i64, until: i64) -> Vec<Occurrence> {
        // Those of a series that another event takes the place of.
        let replaced: HashSet<(&str, i64)> = self.events.iter().filter_map(|e| Some((e.uid.as_str(), e.replaces?.unix()))).collect();
        let mut out = vec![];
        for e in self.events.iter().filter(|e| !e.cancelled) {
            let Some(first) = e.start else { continue };
            let Some(once) = e.at(first) else { continue };
            let series = e.replaces.is_none();
            let mut starts = vec![];
            match &e.rule {
                Some(rule) if series => {
                    // One that began before and is not over yet counts too.
                    let since = first.zone.local(from - (once.until - once.from)).date() - Days::new(1);
                    starts.extend(rule.starts(first, since, until));
                }
                _ => starts.push(first),
            }
            starts.extend(e.more.iter().map(|w| When { all_day: first.all_day, ..*w }));
            let taken = starts.into_iter().filter(|w| !series || !(e.excepted(*w) || (!e.uid.is_empty() && replaced.contains(&(e.uid.as_str(), w.unix())))));
            out.extend(taken.filter_map(|w| e.at(w)).filter(|o| o.until > from && o.from < until));
        }
        out.sort_by(|a, b| (a.from, a.until, &a.title).cmp(&(b.from, b.until, &b.title)));
        out.dedup();
        out
    }
}
