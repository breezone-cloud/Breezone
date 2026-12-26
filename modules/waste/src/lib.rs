//! Waste collection: the next days of each bin, for the automations (« the evening before, a
//! notification »). One calendar (`calendar.agenda@1`) with every collection, and one for each bin.
//!
//! The days come from the operator of the address when it publishes them (see operators.rs), or
//! are typed (see typed.rs); those typed win. A collection lasts its whole day, or from its hour
//! when it is in the afternoon or the evening: « 5 h before » is the evening before in the first
//! case, the same day in the second. The days are asked once a day and kept in the store.

mod hours;
mod operators;
mod typed;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Map, Result, State, Value};
use chrono::{DateTime, Datelike, Days, NaiveDate, NaiveTime, TimeZone};
use chrono_tz::Tz;
use operators::{Pickup, Place, KINDS};
use std::cell::RefCell;

/// The calendar with every collection.
const ALL: &str = "all";
const ASK_EVERY: i64 = 86_400;
const WAIT_FAILED: i64 = 1800;
/// Days worked out ahead: more than a year, so that a bin of one season keeps its calendar.
const AHEAD_DAYS: u64 = 400;
/// What was read holds so long without the operator.
const HOLDS: i64 = 90 * 86_400;

/// Lower case, without accents.
fn plain(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            '’' => '\'',
            c => c,
        })
        .collect()
}

/// What the operator of the address told.
#[derive(Debug, Clone, PartialEq)]
struct Read {
    /// When (unix time).
    at: i64,
    place: Place,
    operator: String,
    pickups: Vec<Pickup>,
}

impl Read {
    fn to_value(&self, address: &str) -> Value {
        // Kept small: a day and its hour, by bin.
        let of_kind = |kind: &str| {
            self.pickups
                .iter()
                .filter(|p| p.kind == kind)
                .map(|p| p.from.map_or_else(|| json!(p.day.num_days_from_ce()), |m| json!([p.day.num_days_from_ce(), m])))
                .collect::<Vec<_>>()
        };
        let pickups: Map<String, Value> = KINDS.iter().map(|(kind, _)| (kind.to_string(), json!(of_kind(kind)))).collect();
        json!({"address": address, "at": self.at, "place": self.place.to_value(), "operator": self.operator, "pickups": pickups})
    }

    fn of(v: &Value) -> Option<Self> {
        let pickup = |kind: &'static str, p: &Value| {
            let day = p.as_i64().or_else(|| p[0].as_i64())?;
            Some(Pickup { day: NaiveDate::from_num_days_from_ce_opt(day as i32)?, kind, from: p[1].as_u64().map(|m| m as u16) })
        };
        let of_kind = |kind: &'static str| v["pickups"][kind].as_array().into_iter().flatten().filter_map(move |p| pickup(kind, p));
        Some(Self {
            at: v["at"].as_i64()?,
            place: Place::of(&v["place"])?,
            operator: v["operator"].as_str()?.into(),
            pickups: KINDS.iter().flat_map(|(kind, _)| of_kind(kind)).collect(),
        })
    }
}

#[derive(Default)]
struct Asked {
    read: Option<Read>,
    looked_in_store: bool,
    not_before: i64,
    error: Option<Error>,
}

pub struct Waste {
    address: Option<String>,
    /// The days typed, by bin.
    typed: Vec<(&'static str, Vec<typed::Rule>)>,
    timezone: Tz,
    asked: RefCell<Asked>,
}

/// One collection day of a calendar.
#[derive(Debug, Clone, PartialEq)]
struct Event {
    from: i64,
    until: i64,
    title: String,
    all_day: bool,
}

/// The state at `now` of a calendar with these events (in order).
fn state(events: &[Event], now: i64, timezone: Tz) -> State {
    let current = events.iter().find(|e| e.from <= now && now < e.until);
    let next = events.iter().find(|e| e.from > now);
    let minutes = |t: i64| (t - now + 59) / 60;
    let at = |e: &Event| {
        let t = DateTime::from_timestamp(e.from, 0).unwrap_or_default().with_timezone(&timezone);
        t.format(if e.all_day { "%Y-%m-%d" } else { "%Y-%m-%d %H:%M" }).to_string()
    };
    let mut s = Map::new();
    s.insert("busy".into(), json!(current.is_some()));
    s.insert("title".into(), json!(current.map(|e| &e.title)));
    s.insert("ends_in".into(), json!(current.map(|e| minutes(e.until))));
    s.insert("next_title".into(), json!(next.map(|e| &e.title)));
    s.insert("next_at".into(), json!(next.map(at)));
    s.insert("next_in".into(), json!(next.map(|e| minutes(e.from))));
    s
}

impl Waste {
    fn today(&self) -> NaiveDate {
        DateTime::from_timestamp(host::now(), 0).unwrap_or_default().with_timezone(&self.timezone).date_naive()
    }

    fn moment(&self, day: NaiveDate, minutes: u16) -> i64 {
        let time = NaiveTime::from_num_seconds_from_midnight_opt(u32::from(minutes) * 60, 0).unwrap_or_default();
        // Midnight does not exist on some days, in some countries.
        self.timezone.from_local_datetime(&day.and_time(time)).earliest().map_or_else(|| day.and_time(time).and_utc().timestamp(), |t| t.timestamp())
    }

    fn ask(&self, address: &str, last: Option<&Read>, now: i64) -> Result<Read> {
        let place = match last {
            Some(l) => l.place.clone(),
            None => Place::find(address)?,
        };
        let days: Vec<NaiveDate> = (0..AHEAD_DAYS).map(|n| self.today() + Days::new(n)).collect();
        match operators::calendar(&place, &days)? {
            Some(c) => {
                let mut pickups = c.pickups;
                // Two rounds of the same bin on a day: the first one.
                pickups.sort();
                pickups.dedup_by_key(|p| (p.day, p.kind));
                Ok(Read { at: now, place, operator: c.operator.into(), pickups })
            }
            None => Err(Error::Invalid(format!("collecte des déchets : aucun calendrier public pour {} ; indiquez les jours de chaque bac", place.label))),
        }
    }

    /// Asks the operator again when it is time. What was read holds without it.
    fn refresh(&self) -> Result<()> {
        let Some(address) = &self.address else { return Ok(()) };
        let now = host::now();
        let mut a = self.asked.borrow_mut();
        if !std::mem::replace(&mut a.looked_in_store, true) {
            let kept: Option<Value> = host::store_get("collections").and_then(|b| serde_json::from_slice(&b).ok());
            a.read = kept.filter(|v| v["address"] == address.as_str()).as_ref().and_then(Read::of);
        }
        if now >= a.not_before && a.read.as_ref().is_none_or(|r| now - r.at >= ASK_EVERY) {
            match self.ask(address, a.read.as_ref(), now) {
                Ok(r) => {
                    host::store_set("collections", Some(r.to_value(address).to_string().as_bytes()));
                    *a = Asked { read: Some(r), looked_in_store: true, not_before: 0, error: None };
                }
                Err(e) => {
                    host::log("warn", &format!("{e:?}"));
                    a.not_before = now + if matches!(e, Error::Invalid(_)) { ASK_EVERY } else { WAIT_FAILED };
                    a.error = Some(e);
                }
            }
        }
        match &a.error {
            // The days typed are there anyway.
            Some(e) if self.typed.is_empty() && a.read.as_ref().is_none_or(|r| now - r.at > HOLDS) => Err(e.clone()),
            _ => Ok(()),
        }
    }

    /// The collections of each bin, from today on, in the order of the bins.
    fn collections(&self) -> Vec<(&'static str, &'static str, Vec<Pickup>)> {
        let (a, today) = (self.asked.borrow(), self.today());
        KINDS
            .iter()
            .filter_map(|(kind, name)| {
                let days = match self.typed.iter().find(|(k, _)| k == kind) {
                    Some((_, rules)) => {
                        let days = (0..AHEAD_DAYS).map(|n| today + Days::new(n));
                        days.filter(|d| rules.iter().any(|r| r.holds(*d))).map(|day| Pickup { day, kind, from: None }).collect()
                    }
                    None => {
                        let all: Vec<&Pickup> = a.read.iter().flat_map(|r| &r.pickups).filter(|p| p.kind == *kind).collect();
                        if all.is_empty() {
                            return None;
                        }
                        all.into_iter().filter(|p| p.day >= today).cloned().collect()
                    }
                };
                Some((*kind, *name, days))
            })
            .collect()
    }

    /// The events of a list of collections; the bins of a same day make one.
    fn events(&self, mut pickups: Vec<Pickup>) -> Vec<Event> {
        let place = |kind: &str| KINDS.iter().position(|(k, _)| *k == kind).unwrap_or_default();
        pickups.sort_by_key(|p| (p.day, p.from, place(p.kind)));
        let mut out: Vec<Event> = vec![];
        for p in pickups {
            let (from, until) = (self.moment(p.day, p.from.unwrap_or(0)), self.moment(p.day + Days::new(1), 0));
            let name = KINDS[place(p.kind)].1;
            match out.last_mut().filter(|e| e.until == until) {
                Some(e) => e.title = format!("{} · {name}", e.title),
                None => out.push(Event { from, until, title: name.into(), all_day: p.from.is_none() }),
            }
        }
        out
    }
}

impl Driver for Waste {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let given = |k: &str| config[k].as_str().map(str::trim).filter(|v| !v.is_empty());
        let mut typed = vec![];
        for (kind, _) in KINDS {
            if let Some(text) = given(kind) {
                let rules = typed::parse(text).ok_or_else(|| {
                    Error::Invalid(format!(
                        "collecte des déchets : « {text} » n'est pas compris. Exemples : lundi, jeudi ; mercredi semaines paires ; 1er mardi du mois ; 05/11/2026"
                    ))
                })?;
                typed.push((kind, rules));
            }
        }
        let address = given("address").map(str::to_string);
        if address.is_none() && typed.is_empty() {
            return Err(Error::Invalid("collecte des déchets : indiquez votre adresse, ou les jours d'au moins un bac".into()));
        }
        let timezone = config["timezone"].as_str().and_then(|z| z.parse().ok()).unwrap_or(chrono_tz::Europe::Paris);
        Ok(Self { address, typed, timezone, asked: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let calendar = |reference: &str, name: &str| device(reference, "calendar.agenda", &["calendar.agenda@1"], name);
        let mut devices = vec![calendar(ALL, "Collecte des déchets")];
        devices.extend(self.collections().iter().map(|(kind, name, _)| calendar(kind, name)));
        let a = self.asked.borrow();
        let model = a.read.as_ref().map_or_else(|| "Jours indiqués".to_string(), |r| format!("{} ({})", r.operator, r.place.label));
        Ok(Described { model, firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        let now = host::now();
        let collections = self.collections();
        let all = collections.iter().flat_map(|(_, _, p)| p.clone()).collect();
        let mut out = vec![(ALL.to_string(), state(&self.events(all), now, self.timezone))];
        out.extend(collections.into_iter().map(|(kind, _, p)| (kind.to_string(), state(&self.events(p), now, self.timezone))));
        Ok(out)
    }

    fn act(&self, _reference: &str, _trait_name: &str, _action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported("the collections are only read".into()))
    }

    /// Not the address: it is private.
    fn diagnostic(&self) -> Result<Value> {
        let next: Vec<Value> =
            self.collections().iter().map(|(kind, _, p)| json!({"kind": kind, "next": p.iter().take(5).map(|p| json!([p.day.to_string(), p.from])).collect::<Vec<_>>()})).collect();
        let a = self.asked.borrow();
        Ok(json!({
            "address": self.address.is_some(), "typed": self.typed.iter().map(|(k, _)| k).collect::<Vec<_>>(), "operator": a.read.as_ref().map(|r| &r.operator),
            "read_at": a.read.as_ref().map(|r| r.at), "not_before": a.not_before, "collections": next
        }))
    }
}

module!(Waste);

#[cfg(test)]
mod tests;
