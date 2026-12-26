//! What the modules of car makers share: the devices of a car, their states and their commands.
//!
//! A car is `{id}` (its battery, or its mileage when it has none), and `{id}/…` for the rest:
//! `range`, `fuel_range`, `mileage`, `plugged`, `power`, `remaining`, `outside`, `inside`, `doors`,
//! `windows`, `lock`, `climate`, `temperature`, `charge`, `limit`, `horn`, `lights`. What the maker
//! does not tell is not made.

use breezone_module_sdk::{device, json, DeviceInfo, Error, Result, State, Value};

/// What a car says. Distances in km, powers in W, temperatures in °C.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Car {
    pub id: String,
    pub name: String,
    pub soc: Option<f64>,
    pub charging: Option<bool>,
    pub plugged: Option<bool>,
    pub power: Option<f64>,
    /// Minutes until the end of the charge.
    pub remaining: Option<f64>,
    pub range: Option<f64>,
    pub fuel_range: Option<f64>,
    pub mileage: Option<f64>,
    pub outside: Option<f64>,
    pub inside: Option<f64>,
    pub doors_open: Option<bool>,
    pub windows_open: Option<bool>,
    pub locked: Option<bool>,
    pub climate: Option<bool>,
    /// The temperature wanted by the climate control.
    pub wanted: Option<f64>,
    /// Where the charge stops, in %.
    pub limit: Option<f64>,
    pub can: Can,
}

/// What the car takes from afar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "one flag for each command")]
pub struct Can {
    pub lock: bool,
    pub climate_on: bool,
    pub climate_off: bool,
    pub charge_on: bool,
    pub charge_off: bool,
    pub horn: bool,
    pub lights: bool,
    /// Bounds of the temperature wanted.
    pub temperature: Option<(u8, u8)>,
    /// Bounds and step of the limit of the charge.
    pub limit: Option<(u8, u8, u8)>,
}

/// A command for a car.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    Lock(bool),
    Climate(bool),
    Temperature(f64),
    Charge(bool),
    Limit(f64),
    Horn,
    Lights,
}

fn state(pairs: &[(&str, Value)]) -> State {
    pairs.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect()
}

fn yes_no(v: bool) -> State {
    state(&[("code", json!(if v { "yes" } else { "no" })), ("text", json!(if v { "Oui" } else { "Non" }))])
}

impl Car {
    fn main_trait(&self) -> &'static str {
        if self.soc.is_some() {
            "energy.battery@1"
        } else {
            "generic.sensor@1"
        }
    }

    /// Its measures but the main one: reference, label, value, unit.
    fn measures(&self) -> Vec<(&'static str, &'static str, f64, &'static str)> {
        [
            ("range", "autonomie", self.range, "km"),
            ("fuel_range", "autonomie en carburant", self.fuel_range, "km"),
            ("mileage", "kilométrage", self.mileage.filter(|_| self.soc.is_some()), "km"),
            ("remaining", "fin de charge dans", self.remaining, "min"),
            ("outside", "température extérieure", self.outside, "°C"),
            ("inside", "température intérieure", self.inside, "°C"),
        ]
        .into_iter()
        .filter_map(|(r, l, v, u)| Some((r, l, v?, u)))
        .collect()
    }

    fn flags(&self) -> Vec<(&'static str, &'static str, bool)> {
        [("plugged", "branchée", self.plugged), ("doors", "porte ouverte", self.doors_open), ("windows", "vitre ouverte", self.windows_open)]
            .into_iter()
            .filter_map(|(r, l, v)| Some((r, l, v?)))
            .chain(self.locked.filter(|_| !self.can.lock).map(|l| ("locked", "verrouillée", l)))
            .chain(self.charging.filter(|_| !self.can.charge_off).map(|c| ("charging", "en charge", c)))
            .chain(self.climate.filter(|_| !(self.can.climate_on && self.can.climate_off)).map(|c| ("climate_on", "climatisation en marche", c)))
            .collect()
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let mut out = vec![device(self.id.clone(), if self.soc.is_some() { "battery" } else { "sensor" }, &[self.main_trait()], self.name.clone())];
        let mut add = |part: &str, kind: &str, one: &str, label: &str| out.push(device(format!("{}/{part}", self.id), kind, &[one], format!("{} – {label}", self.name)));
        for (part, label, _, _) in self.measures() {
            add(part, "sensor", "generic.sensor@1", label);
        }
        for (part, label, _) in self.flags() {
            add(part, "sensor", "generic.sensor@1", label);
        }
        if self.power.is_some() {
            add("power", "energy", "energy.power@1", "puissance de charge");
        }
        if self.can.lock && self.locked.is_some() {
            add("lock", "lock", "lock@1", "serrure");
        }
        match (self.can.climate_on, self.can.climate_off && self.climate.is_some()) {
            (true, true) => add("climate", "switch", "generic.switch@1", "climatisation"),
            (true, false) => add("start_climate", "button", "generic.button@1", "lancer la climatisation"),
            _ => {}
        }
        if self.can.temperature.is_some() {
            add("temperature", "number", "generic.number@1", "température voulue");
        }
        match (self.can.charge_on, self.can.charge_off && self.charging.is_some()) {
            (true, true) => add("charge", "switch", "generic.switch@1", "charge"),
            (true, false) => add("start_charge", "button", "generic.button@1", "lancer la charge"),
            _ => {}
        }
        if self.can.limit.is_some() && self.limit.is_some() {
            add("limit", "number", "generic.number@1", "limite de charge");
        }
        if self.can.horn {
            add("horn", "button", "generic.button@1", "klaxon");
        }
        if self.can.lights {
            add("lights", "button", "generic.button@1", "appel de phares");
        }
        out
    }

    pub fn states(&self) -> Vec<(String, State)> {
        let at = |part: &str| format!("{}/{part}", self.id);
        let mut out = Vec::new();
        if let Some(soc) = self.soc {
            let mut s = state(&[("soc", json!(soc.round().clamp(0.0, 100.0) as i64))]);
            if let Some(c) = self.charging {
                s.insert("status".into(), json!(if c { "charging" } else { "idle" }));
            }
            out.push((self.id.clone(), s));
        } else if let Some(km) = self.mileage {
            out.push((self.id.clone(), state(&[("value", json!(km.round())), ("unit", json!("km"))])));
        }
        for (part, _, v, unit) in self.measures() {
            let v = if unit == "°C" { (v * 10.0).round() / 10.0 } else { v.round() };
            out.push((at(part), state(&[("value", json!(v)), ("unit", json!(unit))])));
        }
        for (part, _, v) in self.flags() {
            out.push((at(part), yes_no(v)));
        }
        if let Some(w) = self.power {
            out.push((at("power"), state(&[("power", json!(w.round()))])));
        }
        if let Some(l) = self.locked.filter(|_| self.can.lock) {
            out.push((at("lock"), state(&[("locked", json!(l)), ("status", json!(if l { "locked" } else { "unlocked" }))])));
        }
        if let Some(c) = self.climate.filter(|_| self.can.climate_on && self.can.climate_off) {
            out.push((at("climate"), state(&[("on", json!(c))])));
        }
        if let (Some((min, max)), Some(v)) = (self.can.temperature, self.wanted) {
            out.push((at("temperature"), state(&[("value", json!(v)), ("min", json!(min)), ("max", json!(max)), ("step", json!(0.5)), ("unit", json!("°C"))])));
        }
        if let Some(c) = self.charging.filter(|_| self.can.charge_on && self.can.charge_off) {
            out.push((at("charge"), state(&[("on", json!(c))])));
        }
        if let (Some((min, max, step)), Some(v)) = (self.can.limit, self.limit) {
            out.push((at("limit"), state(&[("value", json!(v)), ("min", json!(min)), ("max", json!(max)), ("step", json!(step)), ("unit", json!("%"))])));
        }
        out
    }

    /// What an action asks of this car, refused when it does not take it.
    pub fn command(&self, part: &str, trait_name: &str, action: &str, params: &State) -> Result<Command> {
        let unsupported = || Error::Unsupported(format!("{}/{part}: {trait_name}.{action}", self.id));
        let flag = |key: &str| params.get(key).and_then(Value::as_bool).ok_or_else(|| Error::Invalid(format!("« {key} » is required")));
        let within = |bounds: Option<(u8, u8)>| {
            let (min, max) = bounds.ok_or_else(unsupported)?;
            params.get("value").and_then(Value::as_f64).filter(|v| (f64::from(min)..=f64::from(max)).contains(v)).ok_or_else(|| Error::Invalid(format!("from {min} to {max}")))
        };
        let c = self.can;
        match (part, trait_name, action) {
            ("lock", "lock", "set") if c.lock => Ok(Command::Lock(flag("locked")?)),
            ("climate", "generic.switch", "set") if c.climate_on && c.climate_off => Ok(Command::Climate(flag("on")?)),
            ("start_climate", "generic.button", "press") if c.climate_on => Ok(Command::Climate(true)),
            ("temperature", "generic.number", "set") => Ok(Command::Temperature(within(c.temperature)?)),
            ("charge", "generic.switch", "set") if c.charge_on && c.charge_off => Ok(Command::Charge(flag("on")?)),
            ("start_charge", "generic.button", "press") if c.charge_on => Ok(Command::Charge(true)),
            ("limit", "generic.number", "set") => Ok(Command::Limit(within(c.limit.map(|(a, b, _)| (a, b)))?)),
            ("horn", "generic.button", "press") if c.horn => Ok(Command::Horn),
            ("lights", "generic.button", "press") if c.lights => Ok(Command::Lights),
            _ => Err(unsupported()),
        }
    }
}

/// The car of a reference and the part of it, among those of the account.
pub fn of<'a>(cars: &'a [Car], reference: &'a str) -> Result<(&'a Car, &'a str)> {
    let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
    cars.iter().find(|c| c.id == id).map(|c| (c, part)).ok_or_else(|| Error::Unsupported(format!("{reference}: unknown device")))
}

/// What a car was just told, shown until its maker tells it back: their clouds take some minutes.
#[derive(Default)]
pub struct Told(std::cell::RefCell<Vec<(String, Command, i64)>>);

impl Told {
    const FOR_S: i64 = 300;

    pub fn add(&self, id: &str, command: Command, now: i64) {
        let mut all = self.0.borrow_mut();
        all.retain(|(i, c, _)| i != id || std::mem::discriminant(c) != std::mem::discriminant(&command));
        all.push((id.to_string(), command, now));
    }

    /// The car as it will be.
    pub fn over(&self, car: &mut Car, now: i64) {
        self.0.borrow_mut().retain(|(_, _, at)| now - at < Self::FOR_S);
        for (_, command, _) in self.0.borrow().iter().filter(|(id, _, _)| *id == car.id) {
            match *command {
                Command::Lock(on) => car.locked = car.locked.map(|_| on),
                Command::Climate(on) => car.climate = car.climate.map(|_| on),
                Command::Charge(on) => car.charging = car.charging.map(|_| on),
                Command::Limit(v) => car.limit = car.limit.map(|_| v),
                Command::Temperature(v) => car.wanted = car.wanted.map(|_| v),
                Command::Horn | Command::Lights => {}
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;

    fn car() -> Car {
        Car {
            id: "v1".into(),
            name: "Mégane".into(),
            soc: Some(54.6),
            charging: Some(true),
            plugged: Some(true),
            mileage: Some(12_000.4),
            locked: Some(true),
            limit: Some(80.0),
            can: Can { charge_on: true, limit: Some((50, 100, 5)), lock: true, ..Can::default() },
            ..Car::default()
        }
    }

    #[test]
    fn every_state_has_its_device() {
        let c = car();
        let known: Vec<_> = c.devices().into_iter().map(|d| d.reference).collect();
        assert_eq!(known, ["v1", "v1/mileage", "v1/plugged", "v1/charging", "v1/lock", "v1/start_charge", "v1/limit"]);
        for (r, _) in c.states() {
            assert!(known.contains(&r), "{r}");
        }
        assert_eq!(c.states()[0].1["soc"], 55);
        let thermal = Car { id: "v2".into(), mileage: Some(5.0), ..Car::default() };
        assert_eq!(thermal.states(), [("v2".to_string(), state(&[("value", json!(5.0)), ("unit", json!("km"))]))]);
    }

    #[test]
    fn what_was_told_is_shown_until_the_maker_says_it() {
        let (told, mut c) = (Told::default(), car());
        told.add("v1", Command::Lock(true), 0);
        told.add("v1", Command::Lock(false), 10);
        told.add("v2", Command::Limit(60.0), 10);
        told.over(&mut c, 20);
        assert_eq!((c.locked, c.limit), (Some(false), Some(80.0)));
        c.locked = Some(true);
        told.over(&mut c, 400);
        assert_eq!(c.locked, Some(true));
    }

    #[test]
    fn a_car_only_takes_what_it_can() {
        let c = car();
        let p = |k: &str, v: Value| state(&[(k, v)]);
        assert_eq!(c.command("limit", "generic.number", "set", &p("value", json!(70))).unwrap(), Command::Limit(70.0));
        assert!(c.command("limit", "generic.number", "set", &p("value", json!(40))).is_err());
        assert_eq!(c.command("start_charge", "generic.button", "press", &State::new()).unwrap(), Command::Charge(true));
        assert!(c.command("charge", "generic.switch", "set", &p("on", json!(false))).is_err());
        assert!(c.command("horn", "generic.button", "press", &State::new()).is_err());
        assert!(of(&[c], "other/lock").is_err());
    }
}
