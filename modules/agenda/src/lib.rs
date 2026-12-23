//! Calendars for the automations: an ICS address (the secret one of a Google calendar, a published
//! Outlook one, a school's or a rental's), or a CalDAV account (iCloud, Nextcloud, Fastmail…), whose
//! calendars each make a device (`calendar.agenda@1`): whether an event is on, which, and the next
//! one. Words of the user make devices of their own, with the events that have them in their title.
//!
//! The calendars are read every 15 minutes, two months ahead; between two readings the state is
//! worked out from what was read. The address of a calendar is a secret: never logged nor shown.

mod dav;
mod http;
mod ics;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Map, Result, State, Value};
use chrono::DateTime;
use chrono_tz::Tz;
use ics::{Calendar, Occurrence};
use std::cell::RefCell;

/// Seconds between two readings of the calendars.
const ASK_EVERY: i64 = 900;
/// After a failure, and after a refusal (a wrong password too often locks an account).
const WAIT_FAILED: i64 = 300;
const WAIT_REFUSED: i64 = 1800;
/// What was read holds so long without the server.
const HOLDS: i64 = 7 * 86_400;
/// How far ahead the events are looked for.
const AHEAD: i64 = 62 * 86_400;
/// Events kept of a calendar.
const MAX_EVENTS: usize = 2000;

/// One calendar as last read.
#[derive(Debug, Clone, Default)]
struct Agenda {
    reference: String,
    name: String,
    /// Its address (CalDAV: that of the calendar).
    url: String,
    etag: Option<String>,
    events: Vec<Occurrence>,
}

#[derive(Default)]
struct Read {
    agendas: Vec<Agenda>,
    /// When (unix time), 0 for never.
    at: i64,
    not_before: i64,
    /// Why the last reading failed.
    error: Option<Error>,
}

pub struct Agendas {
    url: String,
    auth: Option<http::Auth>,
    /// The address is an account (CalDAV), not a file.
    account: bool,
    words: Vec<String>,
    timezone: Tz,
    read: RefCell<Read>,
}

/// Lower case, without accents: « Télétravail » is found by « teletravail ».
fn plain(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            '’' => '\'',
            c => c,
        })
        .collect()
}

/// The end of an address, as a reference: the same at each reading.
fn reference(url: &str) -> String {
    let last = url.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    let kept: String = last.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')).take(80).collect();
    format!("cal:{kept}")
}

fn word_reference(word: &str) -> String {
    format!("word:{}", plain(word).replace(' ', "_"))
}

/// The state at `now` of a calendar with these events (in order).
fn state(events: &[&Occurrence], now: i64, timezone: Tz) -> State {
    let current: Vec<&&Occurrence> = events.iter().filter(|e| e.from <= now && now < e.until).collect();
    let next = events.iter().find(|e| e.from > now);
    let minutes = |t: i64| (t - now + 59) / 60;
    let titles: Vec<&str> = current.iter().map(|e| e.title.as_str()).filter(|t| !t.is_empty()).take(3).collect();
    let at = |e: &Occurrence| {
        let t = DateTime::from_timestamp(e.from, 0).unwrap_or_default().with_timezone(&timezone);
        t.format(if e.all_day { "%Y-%m-%d" } else { "%Y-%m-%d %H:%M" }).to_string()
    };
    let mut s = Map::new();
    s.insert("busy".into(), json!(!current.is_empty()));
    s.insert("title".into(), if titles.is_empty() { Value::Null } else { json!(titles.join(" · ")) });
    s.insert("ends_in".into(), json!(current.iter().map(|e| minutes(e.until)).max()));
    s.insert("next_title".into(), json!(next.map(|e| &e.title).filter(|t| !t.is_empty())));
    s.insert("next_at".into(), json!(next.map(|e| at(e))));
    s.insert("next_in".into(), json!(next.map(|e| minutes(e.from))));
    s
}

impl Agendas {
    /// The events of a file that matter now.
    fn events(calendar: &Calendar, now: i64) -> Vec<Occurrence> {
        let mut events = calendar.between(now, now + AHEAD);
        events.truncate(MAX_EVENTS);
        events
    }

    fn read_file(&self, last: Option<&Agenda>, now: i64) -> Result<Vec<Agenda>> {
        // The rule of a series goes on beyond what was worked out: read again once a day at least.
        let etag = last.and_then(|a| a.etag.clone()).filter(|_| self.read.borrow().at / 86_400 == now / 86_400);
        let mut headers = vec![("Accept", "text/calendar, */*;q=0.5")];
        if let Some(e) = &etag {
            headers.push(("If-None-Match", e));
        }
        let page = http::send("GET", &self.url, &headers, None, self.auth.as_ref()).map_err(|e| match e {
            Error::Unsupported(m) => Error::Invalid(m),
            e => e,
        })?;
        if let (true, Some(last)) = (page.same, last) {
            return Ok(vec![last.clone()]);
        }
        let calendar = Calendar::parse(&page.body, self.timezone).ok_or_else(|| {
            Error::Invalid("agenda : cette adresse ne donne pas un agenda (ICS) ; pour iCloud ou Nextcloud, indiquez aussi l'identifiant et le mot de passe".into())
        })?;
        let events = Self::events(&calendar, now);
        Ok(vec![Agenda { reference: "cal:file".into(), name: calendar.name.unwrap_or_else(|| "Agenda".into()), url: self.url.clone(), etag: page.etag, events }])
    }

    fn read_account(&self, auth: &http::Auth, last: &[Agenda], now: i64) -> Result<Vec<Agenda>> {
        let found = dav::discover(&self.url, auth).map_err(|e| match e {
            Error::Unsupported(m) => Error::Invalid(m),
            e => e,
        })?;
        let time = |t: i64| DateTime::from_timestamp(t, 0).unwrap_or_default().format("%Y%m%dT%H%M%SZ").to_string();
        let (mut out, mut failed) = (vec![], None);
        for c in found {
            let mut a = Agenda { reference: reference(&c.url), name: c.name, url: c.url, ..Agenda::default() };
            match dav::events(&a.url, &time(now), &time(now + AHEAD), auth) {
                Ok(files) => {
                    a.events = files.iter().filter_map(|f| Calendar::parse(f, self.timezone)).flat_map(|c| Self::events(&c, now)).collect();
                    a.events.sort_by_key(|e| (e.from, e.until));
                    a.events.truncate(MAX_EVENTS);
                }
                // One that does not answer keeps what it had.
                Err(e) => {
                    host::log("warn", &format!("{}: {e:?}", a.reference));
                    a.events = last.iter().find(|l| l.reference == a.reference).map(|l| l.events.clone()).unwrap_or_default();
                    failed = Some(e);
                }
            }
            out.push(a);
        }
        match failed {
            Some(e) if out.iter().all(|a| a.events.is_empty()) => Err(e),
            _ => Ok(out),
        }
    }

    /// Reads the calendars again when it is time.
    fn refresh(&self) -> Result<()> {
        let now = host::now();
        let (at, not_before) = (self.read.borrow().at, self.read.borrow().not_before);
        if now >= not_before && now - at >= ASK_EVERY {
            let last = self.read.borrow().agendas.clone();
            let asked = match &self.auth {
                Some(auth) if self.account => self.read_account(auth, &last, now),
                _ => self.read_file(last.first(), now),
            };
            let mut r = self.read.borrow_mut();
            match asked {
                Ok(agendas) => *r = Read { agendas, at: now, not_before: 0, error: None },
                Err(e) => {
                    r.not_before = now + if matches!(e, Error::Invalid(_)) { WAIT_REFUSED } else { WAIT_FAILED };
                    r.error = Some(e);
                }
            }
        }
        let r = self.read.borrow();
        match &r.error {
            // A refusal is told at once; without the network, what was read still holds.
            Some(e) if r.at == 0 || matches!(e, Error::Invalid(_)) || now - r.at > HOLDS => Err(e.clone()),
            _ => Ok(()),
        }
    }
}

impl Driver for Agendas {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let given = |k: &str| {
            let v = secret.as_ref().and_then(|s| s[k].as_str()).or_else(|| config[k].as_str());
            v.map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
        };
        let typed = given("url").ok_or_else(|| Error::Invalid("agenda : l'adresse est requise".into()))?;
        let url = match typed.split_once("://") {
            None => format!("https://{typed}"),
            Some((scheme, rest)) => match scheme.to_ascii_lowercase().as_str() {
                "webcal" | "webcals" | "https" => format!("https://{rest}"),
                "http" => format!("http://{rest}"),
                _ => return Err(Error::Invalid("agenda : adresse https://, http:// ou webcal:// attendue".into())),
            },
        };
        let auth = given("username").map(|u| http::Auth::new(&u, &given("password").unwrap_or_default()));
        let file = url.split(['?', '#']).next().is_some_and(|p| p.to_ascii_lowercase().ends_with(".ics")) || url.contains("?export");
        let mut words: Vec<String> = vec![];
        for w in given("words").unwrap_or_default().split([',', ';']).map(str::trim).filter(|w| !w.is_empty()) {
            if !words.iter().any(|x| plain(x) == plain(w)) && words.len() < 20 {
                words.push(w.chars().take(60).collect());
            }
        }
        let timezone = config["timezone"].as_str().and_then(|z| z.parse().ok()).unwrap_or(chrono_tz::Europe::Paris);
        Ok(Self { account: auth.is_some() && !file, url, auth, words, timezone, read: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let r = self.read.borrow();
        let agenda = |reference: &str, name: &str| device(reference, "calendar.agenda", &["calendar.agenda@1"], name);
        let mut devices: Vec<_> = r.agendas.iter().map(|a| agenda(&a.reference, &a.name)).collect();
        devices.extend(self.words.iter().map(|w| agenda(&word_reference(w), w)));
        Ok(Described { model: if self.account { "CalDAV" } else { "ICS" }.into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        let (r, now) = (self.read.borrow(), host::now());
        let mut out: Vec<(String, State)> = r.agendas.iter().map(|a| (a.reference.clone(), state(&a.events.iter().collect::<Vec<_>>(), now, self.timezone))).collect();
        for w in &self.words {
            let word = plain(w);
            let mut events: Vec<&Occurrence> = r.agendas.iter().flat_map(|a| &a.events).filter(|e| plain(&e.title).contains(&word)).collect();
            events.sort_by_key(|e| (e.from, e.until));
            out.push((word_reference(w), state(&events, now, self.timezone)));
        }
        Ok(out)
    }

    fn act(&self, _reference: &str, _trait_name: &str, _action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported("the calendars are only read".into()))
    }

    /// Neither the address nor the titles: they are private.
    fn diagnostic(&self) -> Result<Value> {
        let r = self.read.borrow();
        let agendas: Vec<Value> = r.agendas.iter().map(|a| json!({"events": a.events.len(), "all_day": a.events.iter().filter(|e| e.all_day).count()})).collect();
        Ok(json!({"account": self.account, "timezone": self.timezone.name(), "words": self.words.len(), "read_at": r.at, "not_before": r.not_before, "agendas": agendas}))
    }
}

module!(Agendas);

#[cfg(test)]
mod tests;
