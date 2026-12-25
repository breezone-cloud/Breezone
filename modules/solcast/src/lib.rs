//! Solcast: the solar production forecast for the panels declared in an account (« Home PV
//! System »), at `api.solcast.com.au`. A free account may ask 10 times a day, for all its roofs:
//! the forecast is kept, asked again by day only, and never more than the limit.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Curve, Described, Driver, Error, Result, State, Value};
use chrono::{DateTime, Days, NaiveDate, TimeZone, Timelike};
use std::cell::RefCell;

const API: &str = "https://api.solcast.com.au";
const REFERENCE: &str = "forecast";
const DEFAULT_CALLS: i64 = 10;
/// Asked between these hours: the forecast of tomorrow does not change what is done at night.
const HOURS: std::ops::Range<u32> = 4..20;
const WAIT_FAILED: i64 = 3600;

/// Half hours: end (seconds), length, mean power (kW).
type Period = (i64, i64, f64);

pub struct Solcast {
    key: String,
    calls: i64,
    tz: chrono_tz::Tz,
    kept: RefCell<Option<Kept>>,
}

#[derive(Clone, Debug, Default)]
struct Kept {
    asked: i64,
    sites: Vec<String>,
    periods: Vec<Period>,
}

impl Kept {
    fn load() -> Option<Kept> {
        let v: Value = serde_json::from_slice(&host::store_get("forecast")?).ok()?;
        let periods = v["periods"].as_array()?.iter().filter_map(|p| Some((p[0].as_i64()?, p[1].as_i64()?, p[2].as_f64()?))).collect();
        Some(Kept { asked: v["asked"].as_i64()?, sites: v["sites"].as_array()?.iter().filter_map(|s| s.as_str().map(str::to_string)).collect(), periods })
    }

    fn save(&self) {
        host::store_set("forecast", Some(json!({"asked": self.asked, "sites": self.sites, "periods": self.periods}).to_string().as_bytes()));
    }
}

/// `PT30M`, `PT1H`, in seconds.
fn length(period: &str) -> Option<i64> {
    let mut total = 0;
    let mut n = String::new();
    for c in period.strip_prefix("PT")?.chars() {
        match c {
            '0'..='9' => n.push(c),
            'H' => total += std::mem::take(&mut n).parse::<i64>().ok()? * 3600,
            'M' => total += std::mem::take(&mut n).parse::<i64>().ok()? * 60,
            _ => return None,
        }
    }
    (total > 0).then_some(total)
}

fn periods(answer: &Value) -> Vec<Period> {
    let read = |f: &Value| {
        let end = DateTime::parse_from_rfc3339(f["period_end"].as_str()?).ok()?.timestamp();
        Some((end, f["period"].as_str().and_then(length).unwrap_or(1800), f["pv_estimate"].as_f64()?.max(0.0)))
    };
    answer["forecasts"].as_array().into_iter().flatten().filter_map(read).collect()
}

/// The production of a stretch of time, in kWh.
fn energy(periods: &[Period], from: i64, until: i64) -> f64 {
    periods.iter().map(|(end, len, kw)| kw * (until.min(*end) - from.max(end - len)).max(0) as f64 / 3600.0).sum()
}

impl Solcast {
    fn get(&self, path: &str) -> Result<Value> {
        let auth = format!("Bearer {}", self.key);
        let a = host::request("GET", &format!("{API}{path}"), &[("Authorization", &auth), ("Accept", "application/json")], None, 20_000)?;
        match a.status {
            200 => a.json(),
            401 | 403 => Err(Error::Invalid("Solcast refuse cette clé API".into())),
            402 | 429 => Err(Error::Unreachable("Solcast : la limite de demandes de la journée est atteinte".into())),
            s => Err(Error::Unreachable(format!("Solcast: HTTP {s}"))),
        }
    }

    fn midnight(&self, day: NaiveDate) -> i64 {
        self.tz.from_local_datetime(&day.and_time(chrono::NaiveTime::MIN)).earliest().map_or(0, |t| t.timestamp())
    }

    fn today(&self, now: i64) -> NaiveDate {
        self.tz.timestamp_opt(now, 0).single().map(|t| t.date_naive()).unwrap_or_default()
    }

    /// When the forecast is asked again: the requests of a day shared over its useful hours.
    fn due(&self, k: &Kept, now: i64) -> bool {
        let hour = self.tz.timestamp_opt(now, 0).single().map_or(12, |t| t.hour());
        let refreshes = (self.calls / k.sites.len().max(1) as i64).max(1);
        k.periods.last().is_none_or(|(end, ..)| *end < now) || (HOURS.contains(&hour) && now - k.asked >= HOURS.len() as i64 * 3600 / refreshes)
    }

    fn ask(&self, before: &Kept, now: i64) -> Result<Kept> {
        let mut sites = before.sites.clone();
        if sites.is_empty() {
            let v = self.get("/rooftop_sites?format=json")?;
            sites = v["sites"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s["resource_id"].as_str())
                .filter(|id| id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
                .map(str::to_string)
                .collect();
            if sites.is_empty() {
                return Err(Error::Invalid("ce compte Solcast ne déclare aucun panneau : ajoutez un « Home PV System » sur son site".into()));
            }
        }
        let mut all: Vec<Period> = vec![];
        for site in &sites {
            for (end, len, kw) in periods(&self.get(&format!("/rooftop_sites/{site}/forecasts?format=json&hours=72"))?) {
                match all.iter_mut().find(|p| p.0 == end) {
                    Some(p) => p.2 += kw,
                    None => all.push((end, len, kw)),
                }
            }
        }
        // The answer starts now: what was forecast of the day before that is kept.
        let first = all.iter().map(|(end, len, _)| end - len).min().ok_or_else(|| Error::Unreachable("Solcast: empty forecast".into()))?;
        let morning = self.midnight(self.today(now));
        all.extend(before.periods.iter().filter(|(end, ..)| *end <= first && *end > morning));
        all.sort_by_key(|p| p.0);
        Ok(Kept { asked: now, sites, periods: all })
    }

    fn forecast(&self) -> Result<Kept> {
        let now = host::now();
        let known = self.kept.borrow().clone().or_else(Kept::load).unwrap_or_default();
        let retry: i64 = host::store_get("retry_at").and_then(|b| String::from_utf8(b).ok()?.parse().ok()).unwrap_or(0);
        if !self.due(&known, now) || (now < retry && !known.periods.is_empty()) {
            self.kept.replace(Some(known.clone()));
            return Ok(known);
        }
        if now < retry {
            return Err(Error::Unreachable("Solcast : pas de prévision pour l'instant, redemandée dans l'heure".into()));
        }
        match self.ask(&known, now) {
            Ok(k) => {
                k.save();
                self.kept.replace(Some(k.clone()));
                Ok(k)
            }
            Err(e) => {
                host::store_set("retry_at", Some((now + WAIT_FAILED).to_string().as_bytes()));
                if known.periods.is_empty() {
                    return Err(e);
                }
                host::log("info", &format!("{e:?}: the last forecast is kept"));
                self.kept.replace(Some(known.clone()));
                Ok(known)
            }
        }
    }

    fn state(&self, k: &Kept, now: i64) -> State {
        let day = self.today(now);
        let next = |d: NaiveDate, n: u64| self.midnight(d.checked_add_days(Days::new(n)).unwrap_or(d));
        let (start, end, after) = (self.midnight(day), next(day, 1), next(day, 2));
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let mut s = State::new();
        let power = k.periods.iter().find(|(end, len, _)| (end - len..*end).contains(&now)).map_or(0.0, |p| p.2);
        s.insert("power".into(), json!((power * 1000.0).round()));
        // Known since sunrise: the first half hour of the day kept is still dark.
        let first = k.periods.iter().find(|(e, ..)| *e > start);
        if first.is_some_and(|(e, len, kw)| *kw == 0.0 && *e <= end || e - len <= start) {
            s.insert("energy_today".into(), json!(round(energy(&k.periods, start, end))));
        }
        s.insert("energy_remaining".into(), json!(round(energy(&k.periods, now, end))));
        if k.periods.last().is_some_and(|(e, ..)| *e >= after) {
            s.insert("energy_tomorrow".into(), json!(round(energy(&k.periods, end, after))));
        }
        s
    }
}

impl Driver for Solcast {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let key = secret.as_ref().and_then(|s| s["api_key"].as_str()).map(str::trim).filter(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_graphic()));
        let key = key.ok_or_else(|| Error::Invalid("donnez la clé API de Solcast".into()))?.to_string();
        let calls = config["calls"].as_i64().or_else(|| config["calls"].as_str()?.trim().parse().ok()).unwrap_or(DEFAULT_CALLS).clamp(1, 500);
        let tz = config["timezone"].as_str().and_then(|t| t.parse().ok()).unwrap_or(chrono_tz::Europe::Paris);
        Ok(Solcast { key, calls, tz, kept: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.forecast()?;
        Ok(Described { model: "Solcast".into(), firmware: None, identity: None, devices: vec![device(REFERENCE, "solar.forecast", &["solar.forecast@1"], "Solcast")] })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(vec![(REFERENCE.into(), self.state(&self.forecast()?, host::now()))])
    }

    fn act(&self, _reference: &str, _trait_name: &str, _action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported("a forecast is only read".into()))
    }

    /// The power expected along today and tomorrow, at the middle of each half hour.
    fn forecast(&self, _reference: &str) -> Result<Vec<Curve>> {
        Ok(vec![Curve { name: "power".into(), points: self.forecast()?.periods.iter().map(|(end, len, kw)| (end - len / 2, (kw * 1000.0).round())).collect() }])
    }
}

module!(Solcast);
