//! Peugeot, Citroën, DS, Opel and Vauxhall cars through the account of their application.
//!
//!   GET /connectedcar/v4/user/vehicles               → the cars
//!   GET /connectedcar/v4/user/vehicles/{id}/status   → what the car last told: it is never woken
//!
//! Its commands take a code by SMS and a PIN, tied to one telephone: the cars are only read.

mod account;
mod apps;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use car::Car;
use cloud_account::{devices, encode, measure, number, states, text, unsupported, Maker, Shown};
use std::cell::{Cell, RefCell};

const API: &str = "https://api.groupe-psa.com/connectedcar/v4/user/vehicles";
const STELLANTIS: Maker = Maker { kind: "stellantis", name: "Stellantis" };
const FRESH_S: i64 = 300;
const LIST_S: i64 = 12 * 3600;

fn get(path: &str) -> Result<(u16, Value)> {
    let way = account::way(&host::account(STELLANTIS.kind)?)?;
    let url = format!("{API}{path}?{}", account::query(&way));
    STELLANTIS.call(account::login, |token| {
        let bearer = format!("Bearer {token}");
        // Another `Accept` is refused.
        STELLANTIS.send("GET", &url, &[("Accept", "application/hal+json"), ("Authorization", &bearer), ("x-introspect-realm", way.app.realm)], None)
    })
}

/// `PEUGEOT` → `Peugeot`; `DS`, `C5` and `e-208` stay.
fn tidy(words: &str) -> String {
    let word = |w: &str| {
        if w.chars().count() > 2 && w.chars().any(char::is_uppercase) && !w.chars().any(char::is_lowercase) {
            let mut c = w.chars();
            c.next().into_iter().chain(c.flat_map(char::to_lowercase)).collect()
        } else {
            w.to_string()
        }
    };
    words.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
}

/// The minutes of `PT1H30M`.
fn minutes(text: &str) -> Option<f64> {
    let (mut total, mut digits, mut time) = (0.0, String::new(), false);
    for c in text.strip_prefix('P')?.chars() {
        match c {
            'T' => time = true,
            '0'..='9' | '.' => digits.push(c),
            _ => {
                let by = match (c, time) {
                    ('D', false) => 1440.0,
                    ('H', true) => 60.0,
                    ('M', true) => 1.0,
                    ('S', true) => 1.0 / 60.0,
                    _ => return None,
                };
                total += std::mem::take(&mut digits).parse::<f64>().ok()? * by;
            }
        }
    }
    Some(total.round())
}

/// A car of the account.
struct Unit {
    /// Stellantis' own number, for its calls.
    id: String,
    electric: bool,
    burns: bool,
    car: Car,
    fuel: Option<f64>,
}

impl Unit {
    fn new(v: &Value) -> Option<Self> {
        let (id, vin) = (text(v, "id")?, text(v, "vin")?);
        let (brand, label) = (tidy(v["brand"].as_str().unwrap_or("Stellantis")), tidy(v["label"].as_str().unwrap_or_default()));
        let name = if label.to_lowercase().starts_with(&brand.to_lowercase()) { label } else { format!("{brand} {label}").trim().to_string() };
        let engine = v["motorization"].as_str().unwrap_or_default().to_lowercase();
        Some(Unit { id, electric: engine != "thermic", burns: !matches!(engine.as_str(), "electric" | "hydrogen"), car: Car { id: vin, name, ..Car::default() }, fuel: None })
    }

    fn take(&mut self, v: &Value) {
        let energies = v["energies"].as_array().or_else(|| v["energy"].as_array());
        let of = |kind: &str| energies.into_iter().flatten().find(|e| e["type"].as_str().is_some_and(|t| t.eq_ignore_ascii_case(kind)));
        let c = &mut self.car;
        if let Some(e) = of("electric").filter(|_| self.electric) {
            let (level, range) = (number(&e["level"]), number(&e["autonomy"]));
            // A car asleep may say it is full with no range: its last words are kept.
            if !(level.is_some_and(|l| l > 90.0) && range == Some(0.0)) {
                c.soc = level.or(c.soc);
                c.range = range.or(c.range);
            }
            let inside = &e["extension"]["electric"]["charging"];
            let charge = if inside.is_object() { inside } else { &e["charging"] };
            c.charging = charge["status"].as_str().map(|s| s == "InProgress");
            c.plugged = charge["plugged"].as_bool();
            // Kept at zero once known, so that it does not come and go.
            let left = charge["remainingTime"].as_str().and_then(minutes);
            c.remaining = if c.charging == Some(true) { left.or(c.remaining) } else { left.or(c.remaining).map(|_| 0.0) };
        }
        if let Some(e) = of("fuel").filter(|_| self.burns) {
            self.fuel = number(&e["level"]).or(self.fuel);
            c.fuel_range = number(&e["autonomy"]).or(c.fuel_range);
        }
        // Zero is a car that does not say.
        c.mileage = number(&v["odometer"]["mileage"]).filter(|km| *km > 0.0).or(c.mileage);
        c.outside = number(&v["environment"]["air"]["temp"]).or(c.outside);
        let doors = &v["doorsState"];
        let locks: Vec<String> = match &doors["lockedStates"] {
            Value::Array(all) => all.iter().filter_map(Value::as_str).map(str::to_lowercase).collect(),
            one => one.as_str().or_else(|| doors["lockedState"].as_str()).map(str::to_lowercase).into_iter().collect(),
        };
        if locks.iter().any(|l| l.ends_with("unlocked")) {
            c.locked = Some(false);
        } else if locks.iter().any(|l| l == "locked" || l == "superlocked") {
            c.locked = Some(true);
        }
        let mut open = doors["opening"].as_array().into_iter().flatten().filter_map(|o| match o["state"].as_str() {
            Some("Open") => Some(true),
            Some("Closed") => Some(false),
            _ => None,
        });
        if let Some(first) = open.next() {
            c.doors_open = Some(first || open.any(|o| o));
        }
        let air = |key: &str| v[key]["airConditioning"]["status"].as_str().map(str::to_lowercase);
        match air("preconditioning").or_else(|| air("preconditionning")).as_deref() {
            Some("enabled") => c.climate = Some(true),
            Some("disabled" | "finished" | "failure") => c.climate = Some(false),
            _ => {}
        }
    }

    fn fuel(&self) -> Option<Shown> {
        Some(measure(format!("{}/fuel", self.car.id), format!("{} – carburant", self.car.name), self.fuel?, "%"))
    }
}

fn units() -> Result<Vec<Unit>> {
    let v = STELLANTIS.good(get("")?)?;
    let all: Vec<Unit> = v["_embedded"]["vehicles"].as_array().into_iter().flatten().filter_map(Unit::new).collect();
    if all.is_empty() {
        return Err(Error::Invalid("no car in this account: is it the application of its brand?".into()));
    }
    Ok(all)
}

pub struct Stellantis {
    units: RefCell<Vec<Unit>>,
    listed_at: Cell<i64>,
    read_at: Cell<i64>,
    /// Their last answers, for a report of a problem.
    said: RefCell<Vec<Value>>,
}

impl Stellantis {
    fn refresh(&self) -> Result<()> {
        let now = host::now();
        let mut units = self.units.borrow_mut();
        if units.is_empty() || now - self.listed_at.get() >= LIST_S {
            for new in self::units()? {
                if !units.iter().any(|u| u.car.id == new.car.id) {
                    units.push(new);
                    self.read_at.set(0);
                }
            }
            self.listed_at.set(now);
        }
        if now - self.read_at.get() < FRESH_S {
            return Ok(());
        }
        let mut said = vec![];
        for u in units.iter_mut() {
            match get(&format!("/{}/status", encode(&u.id)))? {
                // A car that told nothing yet, or whose services ended, does not hide the others.
                (403 | 404, _) => host::log("warn", &format!("{}: Stellantis has no state for it", u.car.name)),
                answer => {
                    let v = STELLANTIS.good(answer)?;
                    u.take(&v);
                    said.push(v);
                }
            }
        }
        *self.said.borrow_mut() = said;
        self.read_at.set(now);
        Ok(())
    }
}

impl Driver for Stellantis {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Stellantis { units: RefCell::default(), listed_at: Cell::default(), read_at: Cell::default(), said: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let units = self.units.borrow();
        let all = units.iter().flat_map(|u| u.car.devices().into_iter().chain(devices(&u.fuel().into_iter().collect::<Vec<_>>()))).collect();
        Ok(Described { model: "Stellantis".into(), firmware: None, identity: None, devices: all })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(self.units.borrow().iter().flat_map(|u| u.car.states().into_iter().chain(states(u.fuel().into_iter().collect()))).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(unsupported(reference, trait_name, action))
    }

    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        let mut said = self.said.borrow().clone();
        for v in said.iter_mut().filter_map(Value::as_object_mut) {
            // Where the car is stays at home.
            v.retain(|k, _| !matches!(k.as_str(), "lastPosition" | "_links" | "_embedded" | "id" | "vin"));
        }
        Ok(json!({"cars": said}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        account::link(&host::account(STELLANTIS.kind)?)?;
        STELLANTIS.tell(&units()?.into_iter().map(|u| u.car.name).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Stellantis, service: Account);
