//! Public and school holidays of a region, from OpenHolidays (openholidaysapi.org: open data, free,
//! no key, some 36 countries): one device (`calendar.day@1`) that says what today and tomorrow are.
//!
//!   GET {api}/Subdivisions?countryIsoCode=FR → [{code, isoCode, name: [{language, text}], children}]
//!   GET {api}/Groups?countryIsoCode=BE       → [{code, name}] (the communities of Belgium)
//!   GET {api}/PublicHolidays | /SchoolHolidays?countryIsoCode&validFrom&validTo
//!     → [{startDate, endDate (included), type, name, nationwide, temporalScope, subdivisions?, groups?}]
//!
//! In France the department says everything: its region has the school holidays of its zone, and
//! those of Alsace-Moselle have two public holidays more. The dates are asked again every three
//! days and kept in the store: they are known months ahead, so the service may be away a long time.

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Map, Result, State, Value};
use chrono::{Datelike, Days, NaiveDate, Weekday};
use std::cell::RefCell;

const API: &str = "https://openholidaysapi.org";
const DAY: &str = "day";
/// Seconds between two readings of the dates.
const ASK_EVERY: i64 = 3 * 86_400;
/// After a failure.
const WAIT_FAILED: i64 = 1800;
/// How far ahead the dates are asked.
const AHEAD_DAYS: u64 = 400;

/// What the user typed, as the service names it: a code ("FR-ZA", "BE-FR"), or the ISO code of a
/// French department ("FR-74").
pub fn region(typed: &str) -> Option<String> {
    let t = typed.trim().to_uppercase();
    let t = t.strip_prefix("ZONE").unwrap_or(&t).trim();
    if ["A", "B", "C"].contains(&t) {
        return Some(format!("FR-Z{t}"));
    }
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let department = match t.len() {
        1 if digits(t) => Some(format!("0{t}")),
        2 if digits(t) || ["2A", "2B"].contains(&t) => Some(t.to_string()),
        3 if digits(t) => Some(t.to_string()),
        // A postal code.
        5 if digits(t) => Some(match &t[..2] {
            "97" | "98" => t[..3].to_string(),
            "20" if t < "20200" => "2A".into(),
            "20" => "2B".into(),
            d => d.to_string(),
        }),
        _ => None,
    };
    if let Some(d) = department {
        return Some(format!("FR-{d}"));
    }
    let parts: Vec<&str> = t.split('-').collect();
    let country = parts[0].len() == 2 && parts[0].chars().all(|c| c.is_ascii_uppercase());
    (country && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric()))).then(|| t.to_string())
}

/// The name in the language of the region (`BE-FR`, `FR-ARA`), else English, else the first.
fn named(names: &Value, region: &str) -> String {
    let list = names.as_array().map(Vec::as_slice).unwrap_or_default();
    let in_language = |l: &str| list.iter().find(|n| n["language"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(l)));
    let own = region.split('-').skip(1).chain(region.split('-').take(1)).find_map(in_language);
    own.or_else(|| in_language("EN")).or_else(|| list.first()).and_then(|n| n["text"].as_str()).unwrap_or_default().trim().to_string()
}

/// The place of a region in a list of the service: its code and its name.
fn find(list: &Value, wanted: &str) -> Option<(String, String)> {
    list.as_array()?.iter().find_map(|s| {
        let is = |k: &str| s[k].as_str().is_some_and(|c| c.eq_ignore_ascii_case(wanted));
        if is("code") || is("isoCode") {
            return Some((s["code"].as_str()?.to_uppercase(), named(&s["name"], wanted)));
        }
        find(&s["children"], wanted)
    })
}

/// A stretch of days off, both ends included.
#[derive(Debug, Clone, PartialEq)]
pub struct Off {
    pub from: NaiveDate,
    pub until: NaiveDate,
    pub name: String,
}

impl Off {
    fn holds(&self, day: NaiveDate) -> bool {
        self.from <= day && day <= self.until
    }

    fn to_value(&self) -> Value {
        json!([self.from.to_string(), self.until.to_string(), self.name])
    }

    fn of(v: &Value) -> Option<Self> {
        Some(Self { from: v[0].as_str()?.parse().ok()?, until: v[1].as_str()?.parse().ok()?, name: v[2].as_str()?.to_string() })
    }
}

/// The holidays of `kind` that a region has: those of the whole country, of the region, or of what
/// it is a part of; whole days only.
pub fn of_region(answer: &Value, kind: &str, code: &str) -> Vec<Off> {
    let covers = |c: &Value| c["code"].as_str().is_some_and(|c| code == c || code.strip_prefix(c).is_some_and(|rest| rest.starts_with('-')));
    let mut out: Vec<Off> = answer
        .as_array()
        .into_iter()
        .flatten()
        .filter(|h| h["type"] == kind && h["temporalScope"].as_str().is_none_or(|s| s == "FullDay"))
        .filter(|h| h["nationwide"] == true || ["subdivisions", "groups"].iter().any(|k| h[*k].as_array().into_iter().flatten().any(covers)))
        .filter_map(|h| Some(Off { from: h["startDate"].as_str()?.parse().ok()?, until: h["endDate"].as_str()?.parse().ok()?, name: named(&h["name"], code) }))
        .collect();
    out.sort_by_key(|o| (o.from, o.until));
    out.dedup();
    out
}

/// The dates of a region.
#[derive(Debug, Clone, PartialEq)]
pub struct Dates {
    /// Its code for the service, and its name.
    pub code: String,
    pub name: String,
    pub public: Vec<Off>,
    /// None listed: the service does not have those of this region.
    pub school: Vec<Off>,
}

impl Dates {
    fn to_value(&self) -> Value {
        let list = |l: &[Off]| l.iter().map(Off::to_value).collect::<Vec<_>>();
        json!({"code": self.code, "name": self.name, "public": list(&self.public), "school": list(&self.school)})
    }

    fn of(v: &Value) -> Option<Self> {
        let list = |k: &str| Some(v[k].as_array()?.iter().filter_map(Off::of).collect());
        Some(Self { code: v["code"].as_str()?.into(), name: v["name"].as_str()?.into(), public: list("public")?, school: list("school")? })
    }

    /// The state of the device on `today`.
    pub fn state(&self, today: NaiveDate) -> State {
        let tomorrow = today + Days::new(1);
        let on = |list: &[Off], d: NaiveDate| list.iter().find(|o| o.holds(d)).map(|o| o.name.clone());
        let off = |d: NaiveDate| matches!(d.weekday(), Weekday::Sat | Weekday::Sun) || on(&self.public, d).is_some();
        let names: Vec<String> = [on(&self.public, today), on(&self.school, today)].into_iter().flatten().filter(|n| !n.is_empty()).collect();
        let school = |d: NaiveDate| if self.school.is_empty() { Value::Null } else { json!(on(&self.school, d).is_some()) };
        // The end of the last ones known is not the end of the holidays to come: nothing is said.
        let next = self.school.iter().filter(|o| o.until >= today).map(|o| (o.from - today).num_days().max(0)).min();
        let mut s = Map::new();
        s.insert("name".into(), if names.is_empty() { Value::Null } else { json!(names.join(" · ")) });
        s.insert("day_off".into(), json!(off(today)));
        s.insert("public_holiday".into(), json!(on(&self.public, today).is_some()));
        s.insert("school_holiday".into(), school(today));
        s.insert("day_off_tomorrow".into(), json!(off(tomorrow)));
        s.insert("public_holiday_tomorrow".into(), json!(on(&self.public, tomorrow).is_some()));
        s.insert("school_holiday_tomorrow".into(), school(tomorrow));
        s.insert("days_to_school_holiday".into(), json!(next));
        s
    }
}

pub struct Holidays {
    region: String,
    timezone: chrono_tz::Tz,
    /// The dates, and when they were asked (unix time).
    last: RefCell<Option<(i64, Dates)>>,
    /// Not asked again before, after a failure.
    not_before: RefCell<i64>,
}

fn get(path: &str) -> Result<Value> {
    let a = host::request("GET", &format!("{API}/{path}"), &[("Accept", "application/json")], None, 20_000)?;
    match a.status {
        200..=299 => a.json(),
        s => Err(Error::Unreachable(format!("OpenHolidays: HTTP {s}"))),
    }
}

impl Holidays {
    fn today(&self) -> NaiveDate {
        chrono::DateTime::from_timestamp(host::now(), 0).unwrap_or_default().with_timezone(&self.timezone).date_naive()
    }

    fn ask(&self, today: NaiveDate) -> Result<Dates> {
        let country = self.region.split('-').next().unwrap_or_default();
        let (code, name) = if country == self.region {
            find(&get("Countries")?, country).or_else(|| Some((country.to_string(), country.to_string())))
        } else {
            match find(&get(&format!("Subdivisions?countryIsoCode={country}"))?, &self.region) {
                Some(found) => Some(found),
                None => find(&get(&format!("Groups?countryIsoCode={country}"))?, &self.region),
            }
        }
        .ok_or_else(|| Error::Invalid(format!("OpenHolidays ne connaît pas la région {}", self.region)))?;
        let range = format!("countryIsoCode={country}&validFrom={}&validTo={}", today - Days::new(1), today + Days::new(AHEAD_DAYS));
        let public = of_region(&get(&format!("PublicHolidays?{range}"))?, "Public", &code);
        let school = of_region(&get(&format!("SchoolHolidays?{range}"))?, "School", &code);
        if public.is_empty() && school.is_empty() {
            return Err(Error::Invalid(format!("OpenHolidays n'a aucune date pour {}", self.region)));
        }
        Ok(Dates { code, name, public, school })
    }

    /// The last dates: in memory, else in the store of the source, for the region it has now.
    fn last(&self) -> Option<(i64, Dates)> {
        if let Some(l) = self.last.borrow().clone() {
            return Some(l);
        }
        let kept: Value = serde_json::from_slice(&host::store_get("dates")?).ok()?;
        if kept["region"] != self.region.as_str() {
            return None;
        }
        let l = (kept["asked"].as_i64()?, Dates::of(&kept["dates"])?);
        *self.last.borrow_mut() = Some(l.clone());
        Some(l)
    }

    pub fn dates(&self) -> Result<Dates> {
        let now = host::now();
        let last = self.last();
        if let Some((_, d)) = last.as_ref().filter(|(at, _)| now - at < ASK_EVERY) {
            return Ok(d.clone());
        }
        let asked = if now < *self.not_before.borrow() { Err(Error::Unreachable("OpenHolidays ne répond pas".into())) } else { self.ask(self.today()) };
        match asked {
            Ok(d) => {
                host::store_set("dates", Some(json!({"region": self.region, "asked": now, "dates": d.to_value()}).to_string().as_bytes()));
                *self.last.borrow_mut() = Some((now, d.clone()));
                Ok(d)
            }
            Err(e) => {
                if now >= *self.not_before.borrow() {
                    *self.not_before.borrow_mut() = now + WAIT_FAILED;
                }
                // What was asked covers a year: it holds for months without the service.
                match last.filter(|(at, _)| now - at < (AHEAD_DAYS as i64 - 60) * 86_400) {
                    Some((_, d)) => {
                        host::log("debug", &format!("{e:?}: the dates known are kept"));
                        Ok(d)
                    }
                    None => Err(e),
                }
            }
        }
    }
}

impl Driver for Holidays {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let typed = config["region"].as_str().map(str::to_string).or_else(|| config["region"].as_i64().map(|n| n.to_string())).unwrap_or_default();
        let region = region(&typed).ok_or_else(|| Error::Invalid("indiquez un département (74), une zone (A, B, C) ou une région (BE-FR, CH-GE)".into()))?;
        let timezone = config["timezone"].as_str().and_then(|z| z.parse().ok()).unwrap_or(chrono_tz::Europe::Paris);
        Ok(Self { region, timezone, last: RefCell::new(None), not_before: RefCell::new(0) })
    }

    fn describe(&self) -> Result<Described> {
        let d = self.dates()?;
        let device = device(DAY, "calendar.day", &["calendar.day@1"], format!("Jours fériés et vacances ({})", d.name));
        Ok(Described { model: format!("OpenHolidays ({})", d.code), firmware: None, identity: None, devices: vec![device] })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(vec![(DAY.into(), self.dates()?.state(self.today()))])
    }

    fn act(&self, _reference: &str, _trait_name: &str, _action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported("the holidays are only read".into()))
    }

    fn diagnostic(&self) -> Result<Value> {
        Ok(
            json!({"region": self.region, "timezone": self.timezone.name(), "today": self.today().to_string(), "last": self.last().map(|(asked, d)| json!({"asked": asked, "dates": d.to_value()}))}),
        )
    }
}

module!(Holidays);

#[cfg(test)]
mod tests;
