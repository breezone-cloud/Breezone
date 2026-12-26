//! The Gardena smart system (watering, Sileno mowers, sockets, soil sensors), through Husqvarna's
//! official API: the gateway has no local interface.
//!
//!   POST api.authentication.husqvarnagroup.dev/v1/oauth2/token  the application of the user → a day
//!   GET  api.smart.gardena.dev/v2/locations, /v2/locations/{id} → every service of every device
//!   POST /v2/websocket                                          → an address, good for one stream
//!   PUT  /v2/command/{service}                                  {data: {type, attributes: {command}}}
//!
//! Husqvarna takes 700 calls a week: the changes come by the stream, which it closes after two
//! hours; the whole garden is read again at that pace.

use breezone_module_sdk::{device, host, json, module, serde_json, Described, DeviceInfo, Driver, Error, Result, Service, State, Value};
use cloud_account::Maker;
use std::cell::RefCell;
use std::collections::BTreeMap;

const AUTH: &str = "https://api.authentication.husqvarnagroup.dev/v1/oauth2/token";
const API: &str = "https://api.smart.gardena.dev/v2";
const ACCOUNT: &str = "gardena";
const GARDENA: Maker = Maker { kind: ACCOUNT, name: "Gardena" };
const TIMEOUT_MS: u32 = 20_000;
const REFUSED: &str = "Gardena refuses the key or the secret of the application";
const NO_API: &str = "Gardena: connect « Authentication API » and « GARDENA smart system API » to the application, on developer.husqvarnagroup.cloud";

/// The garden is read again, and its stream opened again before Husqvarna closes it.
const AGAIN_S: i64 = 110 * 60;
/// A stream that closes sooner is not opened again at once: each one costs a call.
const REOPEN_S: i64 = 20 * 60;
/// After too many calls.
const REST_S: i64 = 3600;
const MINUTES: f64 = 30.0;
const HOUR: f64 = 60.0;

/// What a mower is doing, as Husqvarna says it.
const ACTIVITIES: &[(&str, &str)] = &[
    ("OK_CUTTING", "Tond"),
    ("OK_CUTTING_TIMER_OVERRIDDEN", "Tond, hors programme"),
    ("OK_SEARCHING", "Cherche sa base"),
    ("OK_LEAVING", "Quitte sa base"),
    ("OK_CHARGING", "En charge"),
    ("PAUSED", "En pause"),
    ("PAUSED_IN_CS", "En pause sur sa base"),
    ("PARKED_TIMER", "À la base, selon le programme"),
    ("PARKED_PARK_SELECTED", "À la base"),
    ("PARKED_AUTOTIMER", "À la base, l'herbe est assez courte"),
    ("PARKED_FROST", "À la base, risque de gel"),
    ("STOPPED_IN_GARDEN", "Arrêtée dans le jardin"),
    ("NONE", "À l'arrêt"),
];
const MOWING: [&str; 4] = ["OK_CUTTING", "OK_CUTTING_TIMER_OVERRIDDEN", "OK_SEARCHING", "OK_LEAVING"];

type Attributes = serde_json::Map<String, Value>;

#[derive(Default)]
struct Garden {
    token: Option<(String, i64)>,
    locations: Vec<(String, String)>,
    /// By type then id: a device has several services with the same id.
    services: BTreeMap<(String, String), Attributes>,
    /// The stream of each location.
    streams: Vec<u32>,
    read_at: i64,
    opened_at: i64,
    /// Nothing is asked before.
    until: i64,
}

fn text(a: &Value, key: &str) -> Option<String> {
    a[key].as_str().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

fn keys() -> Result<(String, String)> {
    let a = host::account(ACCOUNT).map_err(|_| Error::Invalid("Gardena: connect the account in Settings › Accounts and services".into()))?;
    text(&a, "client_id").zip(text(&a, "client_secret")).ok_or_else(|| Error::Invalid("Gardena: the key and the secret of the application are required".into()))
}

fn state(pairs: &[(&str, Value)]) -> State {
    pairs.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.to_string(), v.clone())).collect()
}

/// How long a valve waters or a mower mows, as chosen by the user.
fn minutes(id: &str, default: f64) -> f64 {
    host::store_get(&format!("minutes/{id}")).and_then(|b| String::from_utf8(b).ok()?.parse().ok()).unwrap_or(default)
}

fn duration(id: &str, default: f64) -> State {
    state(&[("value", json!(minutes(id, default))), ("min", json!(1)), ("max", json!(360)), ("step", json!(1)), ("unit", json!("min"))])
}

impl Garden {
    fn token(&mut self) -> Result<String> {
        if let Some((t, _)) = self.token.as_ref().filter(|(_, until)| *until > host::now() + 300) {
            return Ok(t.clone());
        }
        let (id, secret) = keys()?;
        let form = format!("grant_type=client_credentials&client_id={}&client_secret={}", encode(&id), encode(&secret));
        let a = host::request("POST", AUTH, &[("Content-Type", "application/x-www-form-urlencoded")], Some(form.as_bytes()), TIMEOUT_MS)?;
        let v = a.json().unwrap_or(Value::Null);
        match (a.status, text(&v, "access_token")) {
            (200..=299, Some(t)) => {
                self.token = Some((t.clone(), host::now() + v["expires_in"].as_i64().unwrap_or(3600)));
                Ok(t)
            }
            (429 | 500.., _) => Err(Error::Unreachable(format!("Gardena: HTTP {}", a.status))),
            _ => Err(Error::Invalid(REFUSED.into())),
        }
    }

    fn call(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        if host::now() < self.until {
            return Err(Error::Unreachable("Gardena: too many calls this week, trying again later".into()));
        }
        let bearer = format!("Bearer {}", self.token()?);
        let (key, _) = keys()?;
        let headers = [("Authorization", bearer.as_str()), ("Authorization-Provider", "husqvarna"), ("X-Api-Key", &key), ("Content-Type", "application/vnd.api+json")];
        let body = body.map(Value::to_string);
        let a = host::request(method, &format!("{API}{path}"), &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
        let v = a.json().unwrap_or(Value::Null);
        match a.status {
            200..=299 => Ok(v),
            401 => {
                self.token = None;
                Err(Error::Invalid(REFUSED.into()))
            }
            403 => Err(Error::Invalid(NO_API.into())),
            429 => {
                self.until = host::now() + REST_S;
                Err(Error::Unreachable("Gardena: too many calls this week, trying again later".into()))
            }
            s => Err(match text(&v["errors"][0], "title") {
                Some(said) if s < 500 => Error::Invalid(format!("Gardena: {said}")),
                _ => Error::Unreachable(format!("Gardena: HTTP {s}")),
            }),
        }
    }

    fn list(&mut self) -> Result<()> {
        let v = self.call("GET", "/locations", None)?;
        let read = |l: &Value| Some((text(l, "id")?, text(&l["attributes"]["name"], "value").or(text(&l["attributes"], "name")).unwrap_or_else(|| "Jardin".into())));
        self.locations = v["data"].as_array().into_iter().flatten().filter_map(read).filter(|(id, _)| id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).collect();
        if self.locations.is_empty() {
            return Err(Error::Invalid("Gardena: no garden in this account".into()));
        }
        Ok(())
    }

    /// A service, whole or only what changed; true when it says something new.
    fn hear(&mut self, service: &Value) -> bool {
        let (Some(kind), Some(id), Some(new)) = (text(service, "type"), text(service, "id"), service["attributes"].as_object()) else { return false };
        if !matches!(kind.as_str(), "COMMON" | "MOWER" | "VALVE" | "POWER_SOCKET" | "SENSOR") {
            return false;
        }
        let known = self.services.entry((kind, id)).or_default();
        let mut changed = false;
        for (k, v) in new {
            let v = v.get("value").cloned().unwrap_or(Value::Null);
            if known.get(k) != Some(&v) {
                known.insert(k.clone(), v);
                changed = true;
            }
        }
        changed
    }

    fn read_all(&mut self) -> Result<()> {
        if self.locations.is_empty() {
            self.list()?;
        }
        let old = std::mem::take(&mut self.services);
        for (id, _) in self.locations.clone() {
            match self.call("GET", &format!("/locations/{id}"), None) {
                Ok(v) => v["included"].as_array().into_iter().flatten().for_each(|s| {
                    self.hear(s);
                }),
                Err(e) => {
                    self.services = old;
                    return Err(e);
                }
            }
        }
        self.read_at = host::now();
        Ok(())
    }

    fn close(&mut self) {
        self.streams.drain(..).for_each(host::unsubscribe);
    }

    fn open(&mut self) -> Result<()> {
        self.close();
        self.opened_at = host::now();
        for (id, _) in self.locations.clone() {
            let v = self.call("POST", "/websocket", Some(&json!({"data": {"id": "breezone", "type": "WEBSOCKET", "attributes": {"locationId": id}}})))?;
            let url = text(&v["data"]["attributes"], "url").filter(|u| u.starts_with("wss://")).ok_or_else(|| Error::Unreachable("Gardena: unexpected answer".into()))?;
            self.streams.push(host::subscribe(&url)?);
        }
        Ok(())
    }

    fn refresh(&mut self) -> Result<()> {
        let now = host::now();
        if self.read_at == 0 || now - self.read_at >= AGAIN_S {
            GARDENA.held(&host::account(ACCOUNT).unwrap_or_default())?;
            if let Err(e) = self.read_all() {
                // Each attempt takes from the calls of the week.
                if matches!(e, Error::Invalid(_)) {
                    return Err(GARDENA.hold(e, AGAIN_S));
                }
                if self.read_at == 0 {
                    return Err(if self.until > now { GARDENA.hold(e, REST_S) } else { e });
                }
                self.read_at = now - AGAIN_S + REOPEN_S;
                host::log("info", &format!("{e:?}"));
            }
        }
        let age = now - self.opened_at;
        // A stream that says nothing is dropped by Husqvarna: this keeps it, and tells whether it is still there.
        let alive = !self.streams.is_empty() && self.streams.iter().all(|s| host::send(*s, b"{}").is_ok());
        if age >= AGAIN_S || (!alive && age >= REOPEN_S) {
            if let Err(e) = self.open() {
                host::log("warn", &format!("the stream of Gardena: {e:?}"));
            }
        }
        Ok(())
    }

    fn get(&self, kind: &str, id: &str) -> Option<&Attributes> {
        self.services.get(&(kind.to_string(), id.to_string()))
    }

    fn name(&self, id: &str) -> String {
        let id = id.split(':').next().unwrap_or_default();
        self.get("COMMON", id).and_then(|c| c.get("name")?.as_str()).unwrap_or("Gardena").to_string()
    }

    fn parts(&self) -> Vec<(DeviceInfo, State)> {
        const SWITCH: &str = "generic.switch@1";
        const SENSOR: &str = "generic.sensor@1";
        const NUMBER: &str = "generic.number@1";
        let mut out = vec![];
        for ((kind, id), a) in &self.services {
            let name = self.name(id);
            let word = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or_default();
            let number = |k: &str| a.get(k).and_then(Value::as_f64);
            let mut add = |part: &str, kind: &str, one: &str, name: String, s: State| {
                let reference = if part.is_empty() { id.clone() } else { format!("{id}/{part}") };
                out.push((device(reference, kind, &[one], name), s));
            };
            match kind.as_str() {
                "VALVE" => {
                    let several = self.services.keys().filter(|(k, i)| k == "VALVE" && i.split(':').next() == id.split(':').next()).count() > 1;
                    let own = a.get("name").and_then(Value::as_str).filter(|n| several && !n.is_empty());
                    let name = own.map_or(name.clone(), |n| format!("{name} – {n}"));
                    let on = matches!(word("activity"), "MANUAL_WATERING" | "SCHEDULED_WATERING");
                    add("", "generic.switch", SWITCH, name.clone(), state(&[("on", json!(on))]));
                    add("minutes", "generic.number", NUMBER, format!("{name} – durée d'arrosage"), duration(id, MINUTES));
                }
                "POWER_SOCKET" => add("", "generic.switch", SWITCH, name, state(&[("on", json!(matches!(word("activity"), "FOREVER_ON" | "TIME_LIMITED_ON")))])),
                "MOWER" => {
                    let doing = word("activity");
                    add("", "generic.switch", SWITCH, name.clone(), state(&[("on", json!(MOWING.contains(&doing)))]));
                    let said = ACTIVITIES.iter().find(|(k, _)| *k == doing).map_or(doing, |(_, fr)| fr);
                    add("activity", "sensor", SENSOR, format!("{name} – activité"), state(&[("text", json!(if said.is_empty() { "—" } else { said }))]));
                    add("minutes", "generic.number", NUMBER, format!("{name} – durée de tonte"), duration(id, HOUR));
                    let trouble = matches!(word("state"), "ERROR" | "WARNING");
                    add("problem", "sensor", SENSOR, format!("{name} – problème"), state(&[("code", json!(if trouble { "yes" } else { "no" }))]));
                    if let Some(h) = number("operatingHours") {
                        add("hours", "sensor", SENSOR, format!("{name} – heures de tonte"), state(&[("value", json!(h)), ("unit", json!("h"))]));
                    }
                    let button = "generic.button@1";
                    add("schedule", "generic.button", button, format!("{name} – reprendre le programme"), State::new());
                    add("park", "generic.button", button, format!("{name} – rentrer et y rester"), State::new());
                }
                "SENSOR" => {
                    if number("ambientTemperature").is_some() || number("lightIntensity").is_some() {
                        let battery = self.get("COMMON", id).and_then(|c| c.get("batteryLevel")?.as_f64());
                        let s = [("temperature", json!(number("ambientTemperature"))), ("illuminance", json!(number("lightIntensity"))), ("battery", json!(battery))];
                        add("", "sensor", "environment.sensor@1", name.clone(), state(&s));
                    }
                    for (key, label, unit) in [("soilHumidity", "humidité du sol", "%"), ("soilTemperature", "température du sol", "°C")] {
                        if let Some(v) = number(key) {
                            add(key, "sensor", SENSOR, format!("{name} – {label}"), state(&[("value", json!(v)), ("unit", json!(unit))]));
                        }
                    }
                }
                "COMMON" => {
                    let light = self.get("SENSOR", id).is_some_and(|s| s.contains_key("ambientTemperature") || s.contains_key("lightIntensity"));
                    if let Some(b) = number("batteryLevel").filter(|_| !light && word("batteryState") != "NO_BATTERY") {
                        add("battery", "sensor", SENSOR, format!("{name} – batterie"), state(&[("value", json!(b)), ("unit", json!("%"))]));
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The command of an order: its attributes, and the activity it leads to.
    fn order(&self, id: &str, part: &str, action: &str, params: &State) -> Option<(&'static str, Value, &'static str)> {
        let on = params.get("on").and_then(Value::as_bool);
        let seconds = |default: f64| (minutes(id, default) * 60.0).round() as i64;
        let has = |kind: &str| self.get(kind, id).is_some();
        let simple = |kind: &'static str, command: &str, then: &'static str| Some((kind, json!({"command": command}), then));
        match (part, action, on) {
            ("", "set", Some(true)) if has("VALVE") => Some(("VALVE", json!({"command": "START_SECONDS_TO_OVERRIDE", "seconds": seconds(MINUTES)}), "MANUAL_WATERING")),
            ("", "set", Some(false)) if has("VALVE") => simple("VALVE", "STOP_UNTIL_NEXT_TASK", "CLOSED"),
            ("", "set", Some(true)) if has("POWER_SOCKET") => simple("POWER_SOCKET", "START_OVERRIDE", "FOREVER_ON"),
            ("", "set", Some(false)) if has("POWER_SOCKET") => simple("POWER_SOCKET", "STOP_UNTIL_NEXT_TASK", "OFF"),
            ("", "set", Some(true)) if has("MOWER") => Some(("MOWER", json!({"command": "START_SECONDS_TO_OVERRIDE", "seconds": seconds(HOUR)}), "OK_LEAVING")),
            ("", "set", Some(false)) if has("MOWER") => simple("MOWER", "PARK_UNTIL_NEXT_TASK", "PARKED_TIMER"),
            ("schedule", "press", _) if has("MOWER") => simple("MOWER", "START_DONT_OVERRIDE", ""),
            ("park", "press", _) if has("MOWER") => simple("MOWER", "PARK_UNTIL_FURTHER_NOTICE", "PARKED_PARK_SELECTED"),
            _ => None,
        }
    }
}

pub struct Gardena {
    garden: RefCell<Garden>,
}

impl Driver for Gardena {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Gardena { garden: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let mut g = self.garden.borrow_mut();
        g.refresh()?;
        let identity = g.locations.first().map(|(id, _)| format!("gardena-{id}"));
        Ok(Described { model: "Gardena smart system".into(), firmware: None, identity, devices: g.parts().into_iter().map(|(d, _)| d).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut g = self.garden.borrow_mut();
        g.refresh()?;
        Ok(g.parts().into_iter().map(|(d, s)| (d.reference, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let mut g = self.garden.borrow_mut();
        g.refresh()?;
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        if part == "minutes" && action == "set" && (g.get("VALVE", id).is_some() || g.get("MOWER", id).is_some()) {
            let v = params.get("value").and_then(Value::as_f64).filter(|v| (1.0..=360.0).contains(v)).ok_or_else(|| Error::Invalid("from 1 to 360".into()))?;
            host::store_set(&format!("minutes/{id}"), Some(v.round().to_string().as_bytes()));
        } else {
            let (kind, attributes, then) = g.order(id, part, action, params).ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
            g.call("PUT", &format!("/command/{id}"), Some(&json!({"data": {"id": "breezone", "type": format!("{kind}_CONTROL"), "attributes": attributes}})))?;
            if let Some(a) = g.services.get_mut(&(kind.to_string(), id.to_string())).filter(|_| !then.is_empty()) {
                a.insert("activity".into(), json!(then));
            }
        }
        drop(g);
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let mut g = self.garden.borrow_mut();
        let v: Value = serde_json::from_slice(data).unwrap_or(Value::Null);
        let changed = g.streams.contains(&subscription) && g.hear(&v);
        drop(g);
        if changed {
            host::changed();
        }
        Ok(())
    }

    fn close(&self) {
        self.garden.borrow_mut().close();
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        GARDENA.release()?;
        let mut g = Garden::default();
        g.list()?;
        let names: Vec<&String> = g.locations.iter().map(|(_, n)| n).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Gardena, service: Account);

#[cfg(test)]
mod tests;
