//! Renault, Dacia and Alpine cars through the account of My Renault or MyDacia.
//!
//!   GET  /persons/{person}                    → the accounts (My Renault, MyDacia)
//!   GET  /accounts/{account}/vehicles         → the cars, with their model
//!   GET  …/kamereon/kca/car-adapter/v2/cars/{vin}/battery-status, v1/…/cockpit, hvac-status, lock-status
//!   GET, POST …/kamereon/kcm/v1/vehicles/{vin}/ev/soc-levels  {socMin, socTarget}
//!   POST …/actions/hvac-start, charging-start, horn-lights    {data: {type, attributes: {action, …}}}
//!
//! What a car takes depends on its model: some stop a charge, most only start it. Renault counts
//! the calls: the cars are read every ten minutes, and sooner after a command.

mod account;

use account::Session;
use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use car::{Can, Car, Command, Told};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

const API: &str = "https://api-wired-prod-1-euw1.wrd-aws.com/commerce/v1";
const API_KEY: &str = "YjkKtHmGfaceeuExUDKGxrLZGGvtVS0J";
const TIMEOUT_MS: u32 = 25_000;
const EVERY_S: i64 = 600;
const SOON_S: i64 = 90;
/// An access lasts 15 minutes.
const ACCESS_S: i64 = 800;

/// How a model starts or stops its charge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    No,
    /// `actions/charging-start` of the car.
    Car,
    /// `charge/start`.
    Start,
    /// `charge/pause-resume`.
    Pause,
    /// Its programs, all switched off.
    Programs,
}

#[derive(Clone, Copy, Debug)]
struct Model {
    start: Way,
    stop: Way,
    climate: bool,
    /// What stops the climate control.
    climate_stop: Option<&'static str>,
    horn: bool,
    soc: bool,
    /// Its power of charge is in W, not in kW.
    watts: bool,
}

/// What each model takes; another one has the common commands.
fn model(code: &str) -> Model {
    const NONE: Model = Model { start: Way::No, stop: Way::No, climate: false, climate_stop: None, horn: false, soc: false, watts: false };
    const NEW: Model = Model { start: Way::Programs, climate: true, climate_stop: Some("stop"), horn: true, soc: true, ..NONE };
    match code {
        "A4E1VE" | "XDD1VE" => Model { climate_stop: Some("cancel"), ..NEW },
        "A5E1AE" | "R5E1VE" | "TWE1VE" | "XBG2VE" | "XCB1SE" | "Z1D1CE" => NEW,
        "XCB1VE" => Model { start: Way::Start, ..NEW },
        "X071VE" => Model { start: Way::Start, climate: true, ..NONE },
        "X101VE" => Model { start: Way::Car, climate: true, climate_stop: Some("cancel"), watts: true, ..NONE },
        "X102VE" => Model { start: Way::Car, stop: Way::Pause, climate: true, climate_stop: Some("cancel"), ..NONE },
        "XBG1VE" => Model { start: Way::Pause, stop: Way::Pause, climate: true, climate_stop: Some("stop"), ..NONE },
        "XFB2BK" | "XFK1EV" => Model { start: Way::Car, climate: true, ..NONE },
        "XJB1SU" => Model { climate: true, ..NONE },
        "XHN1CP" | "XHN1ML" | "XHN1SU" | "XJB2CP" | "XJB2SU" | "XJF2BI" => Model { horn: true, ..NONE },
        "BD11SL" | "DU31SU" | "XJA1VP" | "XJA2VP" | "XJL2TR" | "XFB2BI" => NONE,
        _ => Model { start: Way::Car, climate: true, ..NONE },
    }
}

/// A car of the account, and what goes with it for Renault.
struct Unit {
    account: String,
    code: String,
    car: Car,
    /// The lowest charge kept, sent with the highest.
    soc_min: f64,
    /// What it does not tell: not asked again.
    absent: BTreeSet<&'static str>,
}

/// What Renault says of a call that fails.
fn refusal(status: u16, v: &Value) -> Error {
    let code = v["errors"][0]["errorCode"].as_str().unwrap_or_default();
    match code {
        "err.func.wired.overloaded" => Error::Unreachable("Renault: too many calls, trying again later".into()),
        "err.func.privacy.on" => Error::Invalid("the car is in private mode: allow the sharing of its data on its screen".into()),
        "err.func.wired.low.battery.level" => Error::Invalid("the battery of the car is too low for this".into()),
        "err.func.403" | "err.func.wired.forbidden" | "err.func.wired.notFound" | "err.func.wired.not-found" | "err.tech.501" => Error::Unsupported(format!("Renault: {code}")),
        "" => Error::Unreachable(format!("Renault: HTTP {status}")),
        _ => Error::Unreachable(format!("Renault: {code}")),
    }
}

fn capital(word: &str) -> String {
    let mut c = word.chars();
    c.next().map(|f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect()).unwrap_or_default()
}

pub struct Renault {
    session: RefCell<Option<Session>>,
    access: RefCell<Option<(i64, String)>>,
    units: RefCell<Vec<Unit>>,
    next: Cell<i64>,
    told: Told,
}

impl Renault {
    fn new(session: Option<Session>) -> Self {
        Renault { session: RefCell::new(session), access: RefCell::default(), units: RefCell::default(), next: Cell::new(0), told: Told::default() }
    }

    /// The access of now, and the country of the account.
    fn access(&self) -> Result<(String, String, String)> {
        let now = host::now();
        let mut session = self.session.borrow_mut();
        if session.is_none() {
            *session = Some(Session::kept()?);
        }
        let s = session.as_mut().ok_or_else(|| Error::Unreachable("Renault".into()))?;
        let kept = self.access.borrow().as_ref().filter(|(at, _)| now - at < ACCESS_S).map(|(_, a)| a.clone());
        let access = match kept {
            Some(a) => a,
            None => {
                let a = s.access()?;
                *self.access.borrow_mut() = Some((now, a.clone()));
                a
            }
        };
        Ok((access, s.country.clone(), s.person.clone()))
    }

    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let text = body.map(Value::to_string);
        for again in [false, true] {
            let (access, country, person) = self.access()?;
            let url = format!("{API}{}?country={country}", path.replace("{person}", &person));
            let headers = [("Content-Type", "application/vnd.api+json"), ("apikey", API_KEY), ("x-gigya-id_token", access.as_str())];
            let a = host::request(method, &url, &headers, text.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
            let v = a.json().unwrap_or(Value::Null);
            let failed = !v["errors"][0]["errorCode"].is_null();
            match a.status {
                200..=299 if !failed => return Ok(v),
                401 if !again => *self.access.borrow_mut() = None,
                s => return Err(refusal(s, &v)),
            }
        }
        Err(Error::Unreachable("Renault: HTTP 401".into()))
    }

    fn of_car(&self, unit: &Unit, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        self.call(method, &format!("/accounts/{}/kamereon{}", unit.account, path.replace("{vin}", &unit.car.id)), body)
    }

    /// The cars of every account of this person.
    fn list(&self) -> Result<()> {
        let person = self.call("GET", "/persons/{person}", None)?;
        let mut units: Vec<Unit> = Vec::new();
        for a in person["accounts"].as_array().into_iter().flatten().filter(|a| a["accountType"] != "SFDC" && a["accountStatus"] != "INACTIVE") {
            let Some(account) = a["accountId"].as_str() else { continue };
            let all = match self.call("GET", &format!("/accounts/{account}/vehicles"), None) {
                Err(Error::Unsupported(_)) => continue,
                other => other?,
            };
            for v in all["vehicleLinks"].as_array().into_iter().flatten().filter(|v| v["status"].as_str().is_none_or(|s| s == "ACTIVE")) {
                let Some(vin) = v["vin"].as_str().filter(|vin| !units.iter().any(|u| u.car.id == *vin)) else { continue };
                let d = &v["vehicleDetails"];
                let brand = capital(d["brand"]["label"].as_str().or(v["brand"].as_str()).unwrap_or("Renault"));
                let name = format!("{brand} {}", d["model"]["label"].as_str().unwrap_or_default()).trim().to_string();
                units.push(Unit {
                    account: account.into(),
                    code: d["model"]["code"].as_str().unwrap_or_default().into(),
                    car: Car { id: vin.into(), name, ..Car::default() },
                    soc_min: 20.0,
                    absent: BTreeSet::new(),
                });
            }
        }
        *self.units.borrow_mut() = units;
        self.next.set(0);
        Ok(())
    }

    /// Reads a car; what it does not tell is not asked again.
    fn read_car(&self, unit: &mut Unit) -> Result<()> {
        const PARTS: [(&str, &str); 5] = [
            ("battery", "/kca/car-adapter/v2/cars/{vin}/battery-status"),
            ("cockpit", "/kca/car-adapter/v1/cars/{vin}/cockpit"),
            ("hvac", "/kca/car-adapter/v1/cars/{vin}/hvac-status"),
            ("lock", "/kca/car-adapter/v1/cars/{vin}/lock-status"),
            ("soc", "/kcm/v1/vehicles/{vin}/ev/soc-levels"),
        ];
        let m = model(&unit.code);
        let (mut read, mut last) = (false, None);
        for (part, path) in PARTS {
            if unit.absent.contains(part) || (part == "soc" && !m.soc) {
                continue;
            }
            match self.of_car(unit, "GET", path, None) {
                Ok(v) => {
                    read = true;
                    apply(unit, part, m, if part == "soc" { &v } else { &v["data"]["attributes"] });
                }
                Err(Error::Unsupported(_)) => {
                    unit.absent.insert(part);
                }
                Err(e) => last = Some(e),
            }
        }
        let c = &mut unit.car;
        let electric = c.soc.is_some();
        c.can = Can {
            climate_on: m.climate,
            climate_off: m.climate_stop.is_some(),
            charge_on: electric && m.start != Way::No,
            charge_off: electric && m.stop != Way::No,
            horn: m.horn,
            lights: m.horn,
            temperature: m.climate.then_some((16, 26)),
            limit: m.soc.then_some((55, 100, 5)),
            lock: false,
        };
        c.wanted = m.climate.then(|| wanted(&c.id));
        match last {
            Some(e) if !read => Err(e),
            _ => Ok(()),
        }
    }

    fn refresh(&self) -> Result<()> {
        if self.units.borrow().is_empty() {
            self.list()?;
        }
        let now = host::now();
        if now < self.next.get() {
            return Ok(());
        }
        let mut last = Ok(());
        let mut units = self.units.borrow_mut();
        let mut failed = 0;
        for u in units.iter_mut() {
            if let Err(e) = self.read_car(u) {
                failed += 1;
                last = Err(e);
            }
        }
        self.next.set(now + EVERY_S);
        if failed > 0 && failed == units.len() {
            return last;
        }
        Ok(())
    }

    fn cars(&self) -> Vec<Car> {
        let now = host::now();
        let mut cars: Vec<Car> = self.units.borrow().iter().map(|u| u.car.clone()).collect();
        cars.iter_mut().for_each(|c| self.told.over(c, now));
        cars
    }

    fn charge(&self, unit: &Unit, on: bool) -> Result<()> {
        const PROGRAMS: &str = "/kcm/v1/vehicles/{vin}/ev/settings";
        let m = model(&unit.code);
        let start = |path: &str, kind: &str, action: &str| self.of_car(unit, "POST", path, Some(&command(kind, &json!({"action": action})))).map(|_| ());
        match if on { m.start } else { m.stop } {
            Way::Car => start("/kca/car-adapter/v1/cars/{vin}/actions/charging-start", "ChargingStart", if on { "start" } else { "stop" }),
            Way::Start => start("/kcm/v1/vehicles/{vin}/charge/start", "ChargingStart", "start"),
            Way::Pause => start("/kcm/v1/vehicles/{vin}/charge/pause-resume", "ChargePauseResume", if on { "resume" } else { "pause" }),
            // Its charge waits for its programs: without them, it starts at once.
            Way::Programs => {
                let mut v = self.of_car(unit, "GET", PROGRAMS, None)?;
                for p in v["programs"].as_array_mut().into_iter().flatten() {
                    p["programActivationStatus"] = json!(false);
                }
                self.of_car(unit, "POST", PROGRAMS, Some(&v)).map(|_| ())
            }
            Way::No => Err(Error::Unsupported("charge".into())),
        }
    }
}

fn command(kind: &str, attributes: &Value) -> Value {
    json!({"data": {"type": kind, "attributes": attributes}})
}

/// The temperature kept for the next start of the climate control.
fn wanted(vin: &str) -> f64 {
    host::store_get(&format!("wanted:{vin}")).and_then(|v| String::from_utf8(v).ok()?.parse().ok()).unwrap_or(21.0)
}

/// Puts an answer in the car.
fn apply(unit: &mut Unit, part: &str, m: Model, a: &Value) {
    let n = |k: &str| a[k].as_f64();
    let c = &mut unit.car;
    match part {
        "battery" => {
            c.soc = n("batteryLevel").or(c.soc);
            c.range = n("batteryAutonomy").or(c.range);
            c.plugged = a["plugStatus"].as_i64().and_then(|p| match p {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            });
            c.charging = n("chargingStatus").map(|s| (s - 1.0).abs() < 0.01 || (s + 1.6).abs() < 0.01).or(c.charging);
            let charging = c.charging == Some(true);
            c.remaining = n("chargingRemainingTime").map(|r| if charging { r } else { 0.0 });
            c.power = n("chargingInstantaneousPower").map(|p| if charging { p * if m.watts { 1.0 } else { 1000.0 } } else { 0.0 });
        }
        "cockpit" => {
            c.mileage = n("totalMileage").or(c.mileage);
            c.fuel_range = n("fuelAutonomy").filter(|r| *r > 0.0).or(c.fuel_range);
        }
        "hvac" => {
            c.outside = n("externalTemperature");
            c.inside = n("internalTemperature");
            c.climate = a["hvacStatus"].as_str().map(|s| s == "on").or(c.climate);
        }
        "lock" => {
            c.locked = a["lockStatus"].as_str().map(|s| s == "locked");
            let doors: Vec<bool> = ["doorStatusRearLeft", "doorStatusRearRight", "doorStatusDriver", "doorStatusPassenger", "hatchStatus"]
                .iter()
                .filter_map(|d| a[*d].as_str())
                .map(|s| s == "open" || s == "opened")
                .collect();
            c.doors_open = (!doors.is_empty()).then(|| doors.contains(&true));
        }
        _ => {
            c.limit = n("socTarget").or(c.limit);
            unit.soc_min = n("socMin").unwrap_or(unit.soc_min);
        }
    }
}

impl Driver for Renault {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Self::new(None))
    }

    fn describe(&self) -> Result<Described> {
        self.list()?;
        self.refresh()?;
        let devices = self.cars().iter().flat_map(Car::devices).collect();
        Ok(Described { model: "Renault".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(self.cars().iter().flat_map(Car::states).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.refresh()?;
        let cars = self.cars();
        let (car, part) = car::of(&cars, reference)?;
        let what = car.command(part, trait_name, action, params)?;
        let units = self.units.borrow();
        let unit = units.iter().find(|u| u.car.id == car.id).ok_or_else(|| Error::Unsupported(format!("{reference}: unknown device")))?;
        let horn = |target: &str| {
            let body = command("HornLights", &json!({"action": "start", "target": target}));
            self.of_car(unit, "POST", "/kca/car-adapter/v1/cars/{vin}/actions/horn-lights", Some(&body)).map(|_| ())
        };
        match what {
            Command::Climate(on) => {
                let stop = model(&unit.code).climate_stop.unwrap_or("cancel");
                let attributes = if on { json!({"action": "start", "targetTemperature": wanted(&car.id)}) } else { json!({"action": stop}) };
                self.of_car(unit, "POST", "/kca/car-adapter/v1/cars/{vin}/actions/hvac-start", Some(&command("HvacStart", &attributes)))?;
            }
            Command::Temperature(v) => host::store_set(&format!("wanted:{}", car.id), Some(v.to_string().as_bytes())),
            Command::Charge(on) => self.charge(unit, on)?,
            Command::Limit(v) => {
                let body = json!({"socMin": unit.soc_min, "socTarget": v});
                self.of_car(unit, "POST", "/kcm/v1/vehicles/{vin}/ev/soc-levels", Some(&body))?;
            }
            Command::Horn => horn("horn")?,
            Command::Lights => horn("lights")?,
            Command::Lock(_) => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        if !matches!(what, Command::Horn | Command::Lights) {
            let now = host::now();
            self.told.add(&car.id, what, now);
            self.next.set(self.next.get().min(now + SOON_S));
            host::changed();
        }
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        Ok(
            json!({"cars": self.units.borrow().iter().map(|u| json!({"model": u.code, "name": u.car.name, "absent": u.absent, "electric": u.car.soc.is_some()})).collect::<Vec<_>>()}),
        )
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        account::RENAULT.release()?;
        let session = account::sign_in(&host::account("renault")?)?;
        let renault = Renault::new(Some(session));
        renault.list()?;
        let names: Vec<String> = renault.units.borrow().iter().map(|u| u.car.name.clone()).collect();
        if names.is_empty() {
            return Err(Error::Invalid("Renault: no car is linked to this account".into()));
        }
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Renault, service: Account);

#[cfg(test)]
mod tests;
