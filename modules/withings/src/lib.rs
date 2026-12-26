//! What Withings scales, blood pressure monitors, thermometers, watches and sleep mats measure,
//! through Withings' open API:
//!
//!   POST wbsapi.withings.net/v2/oauth2 action=requesttoken   → the access (3 h), renewed
//!   POST /measure action=getmeas                              → the measures, value × 10^unit
//!   POST /v2/measure action=getactivity, /v2/sleep action=getsummary
//!   POST /v2/user action=getdevice                            → the devices and their battery
//!
//! The user makes an application on Withings' site. Every answer is an HTTP 200 with its own
//! `status`, 0 when all is well.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{code_of, day_text, devices, form, measure, need, number, round, shown, states, text, unsupported, Maker, Shown};
use std::cell::RefCell;

const API: &str = "https://wbsapi.withings.net";
const AUTHORIZE: &str = "https://account.withings.com/oauth2_user/authorize2";
/// Declared by the user in the application; the browser only shows the code in its address.
const REDIRECT: &str = "https://localhost/";
const SCOPES: &str = "user.info,user.metrics,user.activity";
const WITHINGS: Maker = Maker { kind: "withings", name: "Withings" };
const FRESH_S: i64 = 900;

/// What is measured: Withings' number, reference, label, unit, digits.
const MEASURES: [(i64, &str, &str, &str, i32); 17] = [
    (1, "weight", "Poids", "kg", 2),
    (6, "fat_ratio", "Masse grasse, part", "%", 1),
    (8, "fat_mass", "Masse grasse", "kg", 2),
    (5, "lean_mass", "Masse maigre", "kg", 2),
    (76, "muscle_mass", "Masse musculaire", "kg", 2),
    (88, "bone_mass", "Masse osseuse", "kg", 2),
    (77, "water", "Eau du corps", "kg", 2),
    (170, "visceral_fat", "Graisse viscérale, indice", "", 1),
    (10, "systolic", "Tension systolique", "mmHg", 0),
    (9, "diastolic", "Tension diastolique", "mmHg", 0),
    (11, "heart_rate", "Fréquence cardiaque", "bpm", 0),
    (54, "spo2", "Oxygène dans le sang", "%", 0),
    (12, "temperature", "Température", "°C", 1),
    (71, "body_temperature", "Température du corps", "°C", 1),
    (73, "skin_temperature", "Température de la peau", "°C", 1),
    (91, "pulse_wave", "Vitesse de l'onde de pouls", "m/s", 1),
    (155, "vascular_age", "Âge vasculaire", "ans", 0),
];
const ACTIVITY: [(&str, &str, &str); 4] =
    [("steps", "Pas du jour", ""), ("distance", "Distance du jour", "m"), ("calories", "Calories actives du jour", "kcal"), ("elevation", "Dénivelé du jour", "m")];
/// Of a night: Withings' field, reference, label, unit, what divides it.
const SLEEP: [(&str, &str, &str, &str, f64); 7] = [
    ("total_sleep_time", "sleep", "Sommeil", "h", 3600.0),
    ("deepsleepduration", "sleep_deep", "Sommeil profond", "h", 3600.0),
    ("lightsleepduration", "sleep_light", "Sommeil léger", "h", 3600.0),
    ("remsleepduration", "sleep_rem", "Sommeil paradoxal", "h", 3600.0),
    ("sleep_score", "sleep_score", "Score de la nuit", "", 1.0),
    ("wakeupcount", "wakeups", "Réveils de la nuit", "", 1.0),
    ("hr_average", "sleep_heart_rate", "Fréquence cardiaque de la nuit", "bpm", 1.0),
];

/// Asks for the access: Withings' status, and what to keep.
fn tokens(fields: &[(&str, &str)]) -> Result<std::result::Result<Value, i64>> {
    let body = format!("action=requesttoken&{}", form(fields));
    let a = WITHINGS.send("POST", &format!("{API}/v2/oauth2"), &[("Content-Type", "application/x-www-form-urlencoded")], Some(&body))?;
    let v = a.json().unwrap_or(Value::Null);
    let Some(access) = text(&v["body"], "access_token") else { return Ok(Err(v["status"].as_i64().unwrap_or(i64::from(a.status)))) };
    let ends = host::now() + number(&v["body"]["expires_in"]).unwrap_or(10_800.0) as i64;
    let mut kept = json!({"access_token": access, "expires_at": ends, "code": null, "resume": null});
    if let Some(refresh) = text(&v["body"], "refresh_token") {
        kept["refresh_token"] = json!(refresh);
    }
    Ok(Ok(kept))
}

fn login(account: &Value) -> Result<Value> {
    let refresh = text(account, "refresh_token").ok_or_else(|| WITHINGS.lost())?;
    let (id, secret) = (need(account, "client_id")?, need(account, "client_secret")?);
    match tokens(&[("grant_type", "refresh_token"), ("client_id", &id), ("client_secret", &secret), ("refresh_token", &refresh)])? {
        Ok(kept) => Ok(kept),
        Err(601) => Err(Error::Unreachable("Withings: too many calls, trying again later".into())),
        Err(_) => Err(WITHINGS.lost()),
    }
}

/// Trades the code of the authorisation for the access; without one, says where to get it.
fn link(account: &Value) -> Result<()> {
    let (id, secret) = (need(account, "client_id")?, need(account, "client_secret")?);
    if let Some(code) = text(account, "code").as_deref().and_then(code_of) {
        let form = [("grant_type", "authorization_code"), ("client_id", id.as_str()), ("client_secret", &secret), ("code", &code), ("redirect_uri", REDIRECT)];
        return match tokens(&form)? {
            Ok(kept) => host::account_update(&kept),
            Err(status) => Err(Error::Invalid(format!("Withings refuses the code ({status}): empty « Code » and connect again, a code serves once and for thirty seconds"))),
        };
    }
    if text(account, "refresh_token").is_some() {
        return Ok(());
    }
    host::account_update(&json!({"resume": true}))?;
    let query = form(&[("response_type", "code"), ("client_id", &id), ("scope", SCOPES), ("redirect_uri", REDIRECT), ("state", "breezone")]);
    Err(Error::Invalid(format!("Withings: open {AUTHORIZE}?{query} , agree, then copy the address reached (even if the page does not show) in « Code »")))
}

fn call(path: &str, fields: &[(&str, &str)]) -> Result<Value> {
    let body = form(fields);
    let v = WITHINGS.good(WITHINGS.call(login, |token| {
        let bearer = format!("Bearer {token}");
        let mut a = WITHINGS.send("POST", &format!("{API}{path}"), &[("Authorization", &bearer), ("Content-Type", "application/x-www-form-urlencoded")], Some(&body))?;
        // Its refusals of an access.
        if matches!(a.json().unwrap_or(Value::Null)["status"].as_i64(), Some(100..=102 | 200 | 401)) {
            a.status = 401;
        }
        Ok(a)
    })?)?;
    match v["status"].as_i64() {
        Some(0) => Ok(v["body"].clone()),
        Some(601) => Err(Error::Unreachable("Withings: too many calls, trying again later".into())),
        Some(s) => Err(Error::Unreachable(format!("Withings: status {s}"))),
        None => Err(WITHINGS.unexpected()),
    }
}

fn hardware() -> Result<Vec<Value>> {
    Ok(call("/v2/user", &[("action", "getdevice")])?["devices"].as_array().cloned().unwrap_or_default())
}

/// The last of each measure, by Withings' number: when, and its value.
#[derive(Default)]
struct Latest {
    measures: Vec<(i64, i64, f64)>,
    /// Asked from there on.
    since: i64,
    read_at: i64,
    shown: Vec<Shown>,
}

impl Latest {
    fn take(&mut self, groups: &Value) {
        for g in groups.as_array().into_iter().flatten() {
            let at = g["date"].as_i64().unwrap_or(0);
            for m in g["measures"].as_array().into_iter().flatten() {
                let (Some(kind), Some(v)) = (m["type"].as_i64(), m["value"].as_f64()) else { continue };
                let value = v * 10f64.powi(m["unit"].as_i64().unwrap_or(0) as i32);
                match self.measures.iter_mut().find(|(k, ..)| *k == kind) {
                    Some(old) if old.1 <= at => *old = (kind, at, value),
                    Some(_) => {}
                    None => self.measures.push((kind, at, value)),
                }
            }
        }
    }

    fn refresh(&mut self) -> Result<()> {
        let now = host::now();
        if !self.shown.is_empty() && now - self.read_at < FRESH_S {
            return Ok(());
        }
        let kinds = MEASURES.map(|(k, ..)| k.to_string()).join(",");
        let since = if self.since == 0 { now - 365 * 86_400 } else { self.since };
        let (mut offset, mut next) = (String::new(), None);
        // A year of measures may take several pages.
        for _ in 0..20 {
            let start = since.to_string();
            let mut fields = vec![("action", "getmeas"), ("meastypes", kinds.as_str()), ("category", "1"), ("lastupdate", &start)];
            if !offset.is_empty() {
                fields.push(("offset", &offset));
            }
            let v = call("/measure", &fields)?;
            self.take(&v["measuregrps"]);
            // The one of the first page: a measure sent meanwhile is asked again.
            next = next.or_else(|| v["updatetime"].as_i64());
            match v["offset"].as_i64().filter(|_| v["more"].as_i64().unwrap_or(0) != 0 || v["more"].as_bool() == Some(true)) {
                Some(o) => offset = o.to_string(),
                None => {
                    // Only once all is read: a page that fails is asked again.
                    self.since = next.unwrap_or(self.since);
                    break;
                }
            }
        }
        let mut out = vec![];
        for (kind, key, label, unit, digits) in MEASURES {
            if let Some((.., v)) = self.measures.iter().find(|(k, ..)| *k == kind) {
                out.push(measure(key, label, round(*v, digits), unit));
            }
        }
        if let Some(at) = self.measures.iter().map(|(_, at, _)| *at).max() {
            let day = day_text(at);
            out.push(shown("measured", "sensor", "generic.sensor@1", "Dernière mesure", json!({"text": format!("{}/{}/{}", &day[8..], &day[5..7], &day[..4])})));
        }
        let (from, to) = (day_text(now - 2 * 86_400), day_text(now + 86_400));
        let days = [("startdateymd", from.as_str()), ("enddateymd", to.as_str())];
        let activity = call("/v2/measure", &[&[("action", "getactivity"), ("data_fields", "steps,distance,elevation,calories")], &days[..]].concat())?;
        let last = |list: &Value, key: &str| list.as_array().into_iter().flatten().max_by_key(|a| a[key].as_str().map_or_else(|| a[key].to_string(), str::to_string)).cloned();
        if let Some(a) = last(&activity["activities"], "date") {
            out.extend(ACTIVITY.iter().filter_map(|(key, label, unit)| Some(measure(*key, *label, number(&a[*key])?.round(), unit))));
        }
        let wanted = SLEEP.map(|(f, ..)| f).join(",");
        let sleep = call("/v2/sleep", &[&[("action", "getsummary"), ("data_fields", wanted.as_str())], &days[..]].concat())?;
        if let Some(night) = last(&sleep["series"], "enddate") {
            out.extend(SLEEP.iter().filter_map(|(field, key, label, unit, by)| Some(measure(*key, *label, round(number(&night["data"][*field])? / by, 2), unit))));
        }
        for d in hardware()? {
            let Some(id) = text(&d, "deviceid").or_else(|| text(&d, "hash_deviceid")) else { continue };
            let word = match d["battery"].as_str() {
                Some("high") => "Pleine",
                Some("medium") => "Moyenne",
                Some("low") => "Faible",
                _ => continue,
            };
            let name = text(&d, "model").unwrap_or_else(|| "Withings".into());
            out.push(shown(format!("battery/{id}"), "sensor", "generic.sensor@1", format!("{name} – batterie"), json!({"text": word})));
        }
        self.read_at = now;
        self.shown = out;
        if self.shown.is_empty() {
            return Err(WITHINGS.empty());
        }
        Ok(())
    }
}

pub struct Withings {
    latest: RefCell<Latest>,
}

impl Driver for Withings {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Withings { latest: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let mut l = self.latest.borrow_mut();
        l.refresh()?;
        Ok(Described { model: "Withings".into(), firmware: None, identity: None, devices: devices(&l.shown) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut l = self.latest.borrow_mut();
        l.refresh()?;
        Ok(states(l.shown.clone()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(unsupported(reference, trait_name, action))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        link(&host::account(WITHINGS.kind)?)?;
        WITHINGS.tell(&hardware()?.iter().map(|d| text(d, "model").unwrap_or_else(|| "Withings".into())).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Withings, service: Account);
