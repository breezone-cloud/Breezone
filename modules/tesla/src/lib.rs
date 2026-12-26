//! Tesla cars, Powerwalls and Tesla Solar through Teslemetry or Tessie: Tesla only opens its Fleet
//! API to public servers of its own partners. Both speak it, with a token of the user.
//!
//!   GET  /api/1/products                               → the cars and the energy sites
//!   GET  /api/1/vehicles/{vin}/vehicle_data            → a car; 408 while it sleeps
//!   POST /api/1/vehicles/{vin}/command/{command}       → the car wakes up for it
//!   GET  /api/1/energy_sites/{id}/live_status, site_info; POST …/operation, …/backup
//!
//! A car is never woken up to be read: what it said last is kept.

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Result, Service, State, Value};
use car::{Can, Car, Command, Told};
use std::cell::{Cell, RefCell};

const ACCOUNT: &str = "tesla";
const TIMEOUT_MS: u32 = 30_000;
const DATA: &str = "charge_state%3Bclimate_state%3Bvehicle_state%3Bgui_settings%3Bvehicle_config";
const KM: f64 = 1.609_344;

/// Each reading of a car is counted by the service: rare at rest, closer while it charges.
const PARKED_S: i64 = 900;
const CHARGING_S: i64 = 300;
const SITE_S: i64 = 120;
const LIST_S: i64 = 6 * 3600;
const SOON_S: i64 = 45;
/// The service has no more credits, or asks to slow down.
const REST_S: i64 = 3600;

const MODES: [(&str, &str); 3] = [("self_consumption", "Autoconsommation"), ("autonomous", "Selon les tarifs"), ("backup", "Secours seulement")];

struct Unit {
    car: Car,
    next: i64,
}

#[derive(Default)]
struct Site {
    id: String,
    name: String,
    live: Value,
    info: Value,
    next: i64,
    info_at: i64,
}

enum Refusal {
    /// The car sleeps, or is out of the network.
    Asleep,
    Rest,
    Other(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Other(e)
    }
}

pub struct Tesla {
    units: RefCell<Vec<Unit>>,
    sites: RefCell<Vec<Site>>,
    listed: Cell<i64>,
    /// Nothing is asked before.
    until: Cell<i64>,
    told: Told,
}

fn credentials() -> Result<(&'static str, &'static str, String)> {
    let a = host::account(ACCOUNT).map_err(|_| Error::Invalid("Tesla: connect the account in Settings › Accounts and services".into()))?;
    let token = a["token"].as_str().map(str::trim).filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_graphic()));
    let token = token.ok_or_else(|| Error::Invalid("Tesla: the access token is required".into()))?.to_string();
    Ok(if a["service"] == "tessie" { ("Tessie", "https://api.tessie.com", token) } else { ("Teslemetry", "https://api.teslemetry.com", token) })
}

fn call(method: &str, path: &str, body: Option<&Value>) -> std::result::Result<Value, Refusal> {
    let (name, base, token) = credentials()?;
    let bearer = format!("Bearer {token}");
    let headers = [("Authorization", bearer.as_str()), ("Accept", "application/json"), ("Content-Type", "application/json")];
    let body = body.map(Value::to_string);
    let a = host::request(method, &format!("{base}/api/1/{path}"), &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
    let v = a.json().unwrap_or(Value::Null);
    let invalid = |m: String| Err(Refusal::Other(Error::Invalid(m)));
    match a.status {
        200..=299 => Ok(if v["response"].is_null() { v } else { v["response"].clone() }),
        401 => invalid("Tesla: the access token is refused".into()),
        402 if v["error"] == "insufficient_credits" => Err(Refusal::Rest),
        402 => invalid(format!("Tesla: this account has no subscription to {name}")),
        403 => invalid("Tesla: the access token lacks a permission, create it with the cars and the energy".into()),
        408 => Err(Refusal::Asleep),
        429 => Err(Refusal::Rest),
        s => Err(Refusal::Other(Error::Unreachable(format!("{name}: HTTP {s}")))),
    }
}

/// The refusal of an order, or of a list.
fn told(r: Refusal) -> Error {
    match r {
        Refusal::Asleep => Error::Unreachable("the car does not answer: it may be out of the network".into()),
        Refusal::Rest => Error::Unreachable("Tesla: too many calls, trying again later".into()),
        Refusal::Other(e) => e,
    }
}

fn model(vin: &str) -> &'static str {
    match vin.chars().nth(3) {
        Some('3') => "Tesla Model 3",
        Some('Y') => "Tesla Model Y",
        Some('S') => "Tesla Model S",
        Some('X') => "Tesla Model X",
        Some('C') => "Tesla Cybertruck",
        _ => "Tesla",
    }
}

fn word(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

/// Fills a car with what it says.
fn fill(car: &mut Car, v: &Value) {
    let (charge, climate, vehicle) = (&v["charge_state"], &v["climate_state"], &v["vehicle_state"]);
    let n = |v: &Value| v.as_f64();
    car.soc = n(&charge["battery_level"]);
    car.range = n(&charge["battery_range"]).map(|m| m * KM);
    let doing = charge["charging_state"].as_str();
    car.charging = doing.map(|d| matches!(d, "Charging" | "Starting"));
    car.plugged = doing.map(|d| d != "Disconnected");
    car.power = car.charging.map(|on| if on { n(&charge["charger_power"]).unwrap_or(0.0) * 1000.0 } else { 0.0 });
    car.remaining = n(&charge["minutes_to_full_charge"]).filter(|_| car.charging == Some(true));
    car.limit = n(&charge["charge_limit_soc"]);
    car.inside = n(&climate["inside_temp"]);
    car.outside = n(&climate["outside_temp"]);
    car.wanted = n(&climate["driver_temp_setting"]);
    car.climate = climate["is_climate_on"].as_bool();
    car.locked = vehicle["locked"].as_bool();
    car.mileage = n(&vehicle["odometer"]).map(|m| m * KM);
    let open = |keys: &[&str]| {
        let all: Vec<f64> = keys.iter().filter_map(|k| n(&vehicle[*k])).collect();
        (!all.is_empty()).then(|| all.iter().any(|x| *x != 0.0))
    };
    car.doors_open = open(&["df", "dr", "pf", "pr", "ft", "rt"]);
    car.windows_open = open(&["fd_window", "fp_window", "rd_window", "rp_window"]);
}

fn state(pairs: &[(&str, Value)]) -> State {
    pairs.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.to_string(), v.clone())).collect()
}

impl Site {
    fn parts(&self) -> Vec<(DeviceInfo, State)> {
        const POWER: &str = "energy.power@1";
        let mut out = vec![];
        let watts = |k: &str| self.live[k].as_f64().map(f64::round);
        let mut add = |part: &str, kind: &str, traits: &[&str], label: &str, s: State| {
            out.push((device(format!("site-{}/{part}", self.id), kind, traits, format!("{} – {label}", self.name)), s))
        };
        let has = |k: &str| self.info["components"][k].as_bool();
        if let Some(soc) = self.live["percentage_charged"].as_f64().filter(|_| has("battery") != Some(false)) {
            // Tesla counts what the battery gives; Breezone, what it takes.
            let p = 0.0 - watts("battery_power").unwrap_or(0.0);
            let status = if p > 50.0 {
                "charging"
            } else if p < -50.0 {
                "discharging"
            } else {
                "idle"
            };
            add(
                "battery",
                "energy.battery",
                &["energy.battery@1", POWER],
                "batterie",
                state(&[("soc", json!(soc.round().clamp(0.0, 100.0) as i64)), ("status", json!(status)), ("power", json!(p))]),
            );
            if let Some(mode) = MODES.iter().find(|(k, _)| self.info["default_real_mode"] == *k) {
                let options: Vec<&str> = MODES.iter().map(|(_, l)| *l).collect();
                add("mode", "generic.select", &["generic.select@1"], "mode de la batterie", state(&[("value", json!(mode.1)), ("options", json!(options))]));
            }
            if let Some(r) = self.info["backup_reserve_percent"].as_f64() {
                let s = state(&[("value", json!(r)), ("min", json!(0)), ("max", json!(100)), ("step", json!(1)), ("unit", json!("%"))]);
                add("reserve", "generic.number", &["generic.number@1"], "réserve de secours", s);
            }
        }
        for (part, key, label) in [("grid", "grid_power", "réseau"), ("home", "load_power", "consommation de la maison"), ("solar", "solar_power", "production solaire")] {
            let there = part != "solar" || has("solar") != Some(false);
            if let Some(w) = watts(key).filter(|_| there) {
                add(part, "energy.power", &[POWER], label, state(&[("power", json!(w))]));
            }
        }
        out
    }
}

impl Tesla {
    fn new() -> Tesla {
        Tesla { units: RefCell::default(), sites: RefCell::default(), listed: Cell::new(0), until: Cell::new(0), told: Told::default() }
    }

    fn list(&self) -> Result<()> {
        let v = call("GET", "products", None).map_err(told)?;
        let (mut units, mut sites) = (vec![], vec![]);
        for p in v.as_array().into_iter().flatten() {
            if let Some(vin) = word(&p["vin"]).filter(|v| v.chars().all(|c| c.is_ascii_alphanumeric())) {
                let name = word(&p["display_name"]).unwrap_or_else(|| model(&vin).into());
                let can = Can {
                    lock: true,
                    climate_on: true,
                    climate_off: true,
                    charge_on: true,
                    charge_off: true,
                    horn: true,
                    lights: true,
                    temperature: Some((15, 28)),
                    limit: Some((50, 100, 1)),
                };
                units.push(Unit { car: Car { id: vin, name, can, ..Car::default() }, next: 0 });
            } else if let Some(id) = p["energy_site_id"].as_i64() {
                let c = &p["components"];
                // A wall connector alone is a site too: it says nothing here.
                if c["battery"] == true || c["solar"] == true || p["resource_type"] == "battery" || p["resource_type"] == "solar" {
                    sites.push(Site { id: id.to_string(), name: word(&p["site_name"]).unwrap_or_else(|| "Powerwall".into()), ..Site::default() });
                }
            }
        }
        for u in &mut units {
            if let Some(old) = self.units.borrow_mut().iter_mut().find(|o| o.car.id == u.car.id) {
                let name = std::mem::take(&mut u.car.name);
                (u.car, u.next) = (Car { name, ..std::mem::take(&mut old.car) }, old.next);
            }
        }
        for s in &mut sites {
            if let Some(old) = self.sites.borrow_mut().iter_mut().find(|o| o.id == s.id) {
                (s.live, s.info, s.next, s.info_at) = (old.live.take(), old.info.take(), old.next, old.info_at);
            }
        }
        *self.units.borrow_mut() = units;
        *self.sites.borrow_mut() = sites;
        self.listed.set(host::now());
        Ok(())
    }

    fn refresh(&self) -> Result<()> {
        let now = host::now();
        let empty = || self.units.borrow().is_empty() && self.sites.borrow().is_empty();
        if empty() || now - self.listed.get() >= LIST_S {
            let listed = self.list();
            if empty() {
                listed?;
                return Err(Error::Invalid("Tesla: no car nor energy site in this account".into()));
            }
        }
        if now < self.until.get() {
            return Ok(());
        }
        let mut failed = None;
        let mut note = |r: Refusal| match r {
            Refusal::Asleep => {}
            Refusal::Rest => {
                self.until.set(now + REST_S);
                host::log("warn", "too many calls, or no more credits: an hour of rest");
            }
            Refusal::Other(e) => failed = Some(e),
        };
        for u in self.units.borrow_mut().iter_mut().filter(|u| now >= u.next) {
            let read = call("GET", &format!("vehicles/{}/vehicle_data?endpoints={DATA}", u.car.id), None);
            if let Ok(v) = &read {
                fill(&mut u.car, v);
            }
            u.next = now + if u.car.charging == Some(true) { CHARGING_S } else { PARKED_S };
            if let Err(r) = read {
                note(r);
            }
        }
        for s in self.sites.borrow_mut().iter_mut().filter(|s| now >= s.next) {
            s.next = now + SITE_S;
            if s.info.is_null() || now - s.info_at >= 3600 {
                match call("GET", &format!("energy_sites/{}/site_info", s.id), None) {
                    Ok(v) => (s.info, s.info_at) = (v, now),
                    Err(r) => note(r),
                }
            }
            match call("GET", &format!("energy_sites/{}/live_status", s.id), None) {
                Ok(v) => s.live = v,
                Err(r) => note(r),
            }
        }
        match failed {
            Some(e) if matches!(e, Error::Invalid(_)) => Err(e),
            Some(e) if self.units.borrow().iter().all(|u| u.car.soc.is_none()) && self.sites.borrow().iter().all(|s| s.live.is_null()) => Err(e),
            Some(e) => {
                host::log("info", &format!("{e:?}"));
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// The cars that have said something, with what was just asked of them.
    fn cars(&self) -> Vec<Car> {
        let now = host::now();
        let read = |u: &Unit| {
            let mut c = u.car.clone();
            self.told.over(&mut c, now);
            c
        };
        self.units.borrow().iter().filter(|u| u.car.soc.is_some()).map(read).collect()
    }

    /// Sends a command to a car, woken up when it sleeps.
    fn command(&self, vin: &str, name: &str, body: &Value) -> Result<()> {
        let path = format!("vehicles/{vin}/command/{name}");
        let mut said = call("POST", &path, Some(body));
        for _ in 0..4 {
            if !matches!(said, Err(Refusal::Asleep)) {
                break;
            }
            let _ = call("POST", &format!("vehicles/{vin}/wake_up"), None);
            host::wait(5000);
            said = call("POST", &path, Some(body));
        }
        let v = said.map_err(told)?;
        let reason = v["reason"].as_str().unwrap_or_default();
        // Already as asked: nothing to say.
        if v["result"] == false && !matches!(reason, "already_set" | "not_charging" | "requested" | "complete" | "is_charging") {
            return Err(Error::Invalid(format!("the car refuses: {reason}")));
        }
        Ok(())
    }

    fn act_site(&self, reference: &str, action: &str, params: &State) -> Result<()> {
        let unsupported = || Error::Unsupported(format!("{reference}: {action}"));
        let (id, part) = reference.trim_start_matches("site-").split_once('/').ok_or_else(unsupported)?;
        let mut sites = self.sites.borrow_mut();
        let s = sites.iter_mut().find(|s| s.id == id).ok_or_else(unsupported)?;
        let (path, key, v) = match (part, action) {
            ("mode", "set") => {
                let wanted = params.get("value").and_then(Value::as_str).unwrap_or_default();
                ("operation", "default_real_mode", json!(MODES.iter().find(|(_, l)| *l == wanted).ok_or_else(unsupported)?.0))
            }
            ("reserve", "set") => {
                let v = params.get("value").and_then(Value::as_f64).filter(|v| (0.0..=100.0).contains(v)).ok_or_else(|| Error::Invalid("from 0 to 100".into()))?;
                ("backup", "backup_reserve_percent", json!(v.round() as i64))
            }
            _ => return Err(unsupported()),
        };
        call("POST", &format!("energy_sites/{id}/{path}"), Some(&json!({ key: v }))).map_err(told)?;
        if let Some(info) = s.info.as_object_mut() {
            info.insert(key.into(), v);
        }
        Ok(())
    }
}

impl Driver for Tesla {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Tesla::new())
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let mut devices: Vec<DeviceInfo> = self.cars().iter().flat_map(Car::devices).collect();
        devices.extend(self.sites.borrow().iter().flat_map(Site::parts).map(|(d, _)| d));
        if devices.is_empty() {
            return Err(Error::Unreachable("the Tesla sleeps: it is added once it is awake, open its app or a door".into()));
        }
        Ok(Described { model: "Tesla".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        let mut out: Vec<(String, State)> = self.cars().iter().flat_map(Car::states).collect();
        out.extend(self.sites.borrow().iter().flat_map(Site::parts).map(|(d, s)| (d.reference, s)));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.refresh()?;
        if reference.starts_with("site-") {
            self.act_site(reference, action, params)?;
        } else {
            let cars = self.cars();
            let (car, part) = car::of(&cars, reference)?;
            let what = car.command(part, trait_name, action, params)?;
            let (name, body) = match what {
                Command::Lock(on) => (if on { "door_lock" } else { "door_unlock" }, json!({})),
                Command::Climate(on) => (if on { "auto_conditioning_start" } else { "auto_conditioning_stop" }, json!({})),
                Command::Temperature(t) => {
                    let t = (t * 2.0).round() / 2.0;
                    ("set_temps", json!({"driver_temp": t, "passenger_temp": t}))
                }
                Command::Charge(on) => (if on { "charge_start" } else { "charge_stop" }, json!({})),
                Command::Limit(v) => ("set_charge_limit", json!({"percent": v.round() as i64})),
                Command::Horn => ("honk_horn", json!({})),
                Command::Lights => ("flash_lights", json!({})),
            };
            self.command(&car.id, name, &body)?;
            let now = host::now();
            if let Some(u) = self.units.borrow_mut().iter_mut().find(|u| u.car.id == car.id) {
                u.next = u.next.min(now + SOON_S);
            }
            self.told.add(&car.id, what, now);
        }
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let cars: Vec<Value> = self.units.borrow().iter().map(|u| json!({"name": u.car.name, "soc": u.car.soc, "charging": u.car.charging, "next": u.next})).collect();
        let sites: Vec<Value> = self.sites.borrow().iter().map(|s| json!({"name": s.name, "live": s.live, "components": s.info["components"]})).collect();
        Ok(json!({"cars": cars, "sites": sites, "until": self.until.get()}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let all = Tesla::new();
        all.list()?;
        let mut names: Vec<String> = all.units.borrow().iter().map(|u| u.car.name.clone()).collect();
        names.extend(all.sites.borrow().iter().map(|s| s.name.clone()));
        if names.is_empty() {
            return Err(Error::Invalid("Tesla: no car nor energy site in this account".into()));
        }
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Tesla, service: Account);

#[cfg(test)]
mod tests;
