//! What the modules of solar installations share. A module fills a [`Plant`] with what it read; the
//! devices and their states come from it, the same way for each brand.
//!
//! Signs, everywhere: a meter is positive when the house takes from the grid, a battery when it
//! charges, an inverter when its panels produce.

use breezone_module_sdk::{device, host, json, DeviceInfo, Error, Result, State, Value};
use modbus::{battery_state, round, Link};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// An input of an inverter: a string of panels, or one panel.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Panel {
    /// From 1.
    pub port: u16,
    pub name: Option<String>,
    pub volts: Option<f64>,
    pub amps: Option<f64>,
    /// Volts by amps when it is not given.
    pub watts: Option<f64>,
    /// kWh.
    pub today: Option<f64>,
    pub total: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inverter {
    /// `inverter`, or `inverter:…` when there are several.
    pub key: String,
    pub name: String,
    pub power: f64,
    pub voltage: Option<f64>,
    pub frequency: Option<f64>,
    pub temperature: Option<f64>,
    /// kWh. Without it, the day is counted from `total`.
    pub today: Option<f64>,
    pub total: Option<f64>,
    pub panels: Vec<Panel>,
}

/// The meter at the entrance of the house, or another.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Meter {
    pub key: String,
    pub name: String,
    pub power: f64,
    pub phases: [Option<f64>; 3],
    pub voltage: Option<f64>,
    /// kWh taken, then given. Without the first, Breezone counts from the power.
    pub energy_in: Option<f64>,
    pub energy_out: Option<f64>,
    /// It measures a use of the house, not its entrance.
    pub load: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Battery {
    pub key: String,
    pub name: String,
    pub soc: Option<f64>,
    pub power: f64,
    /// kWh.
    pub capacity: Option<f64>,
}

/// A setting with a list of choices.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Choice {
    pub key: String,
    pub name: String,
    pub value: String,
    pub options: Vec<String>,
}

/// A setting with a number.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Level {
    pub key: String,
    pub name: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub unit: String,
}

/// Something else that is measured: a temperature (`°C`) or any value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    pub key: String,
    pub name: String,
    pub value: f64,
    pub unit: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plant {
    pub inverters: Vec<Inverter>,
    pub meters: Vec<Meter>,
    pub batteries: Vec<Battery>,
    pub choices: Vec<Choice>,
    pub levels: Vec<Level>,
    pub readings: Vec<Reading>,
}

fn put(s: &mut State, name: &str, value: Option<f64>, decimals: i32) {
    if let Some(v) = value.filter(|v| v.is_finite()) {
        s.insert(name.into(), json!(round(v, decimals)));
    }
}

impl Inverter {
    fn panel(&self, port: u16) -> String {
        format!("{}:{port}", self.key.replacen("inverter", "pv", 1))
    }
}

impl Plant {
    /// The same devices, their references after `prefix`: for a second inverter behind an address.
    pub fn prefixed(mut self, prefix: &str) -> Plant {
        let keys = (self.inverters.iter_mut().map(|x| &mut x.key))
            .chain(self.meters.iter_mut().map(|x| &mut x.key))
            .chain(self.batteries.iter_mut().map(|x| &mut x.key))
            .chain(self.choices.iter_mut().map(|x| &mut x.key))
            .chain(self.levels.iter_mut().map(|x| &mut x.key))
            .chain(self.readings.iter_mut().map(|x| &mut x.key));
        for key in keys {
            key.insert_str(0, prefix);
        }
        self
    }

    pub fn append(&mut self, mut other: Plant) {
        self.inverters.append(&mut other.inverters);
        self.meters.append(&mut other.meters);
        self.batteries.append(&mut other.batteries);
        self.choices.append(&mut other.choices);
        self.levels.append(&mut other.levels);
        self.readings.append(&mut other.readings);
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let mut out = vec![];
        for i in &self.inverters {
            out.push(device(i.key.clone(), "solar.inverter", &["energy.power@1", "solar.inverter@1"], i.name.clone()));
            for p in &i.panels {
                let name = p.name.clone().unwrap_or_else(|| format!("Entrée {} ({})", p.port, i.name));
                out.push(device(i.panel(p.port), "solar.panel", &["solar.panel@1"], name));
            }
        }
        for m in &self.meters {
            let traits: &[&str] = if m.energy_in.is_some() { &["energy.power@1", "energy.meter@1"] } else { &["energy.power@1"] };
            out.push(device(m.key.clone(), if m.load { "energy.power" } else { "energy.meter" }, traits, m.name.clone()));
        }
        for b in &self.batteries {
            out.push(device(b.key.clone(), "energy.battery", &["energy.battery@1", "energy.power@1"], b.name.clone()));
        }
        for c in &self.choices {
            out.push(device(c.key.clone(), "generic.select", &["generic.select@1"], c.name.clone()));
        }
        for l in &self.levels {
            out.push(device(l.key.clone(), "generic.number", &["generic.number@1"], l.name.clone()));
        }
        for r in &self.readings {
            let kind = if r.unit == "°C" { "environment.sensor" } else { "generic.sensor" };
            out.push(device(r.key.clone(), kind, &[&format!("{kind}@1")], r.name.clone()));
        }
        out
    }

    pub fn states(&self, days: &Days) -> Vec<(String, State)> {
        let mut out = vec![];
        for i in &self.inverters {
            let mut s = State::new();
            put(&mut s, "power", Some(i.power.max(0.0)), 1);
            put(&mut s, "voltage", i.voltage.filter(|v| *v > 0.0), 1);
            put(&mut s, "frequency", i.frequency.filter(|v| *v > 0.0), 2);
            put(&mut s, "temperature", i.temperature, 1);
            put(&mut s, "energy_today", Some(days.today(&i.key, i.today, i.total)), 3);
            put(&mut s, "energy_total", i.total, 3);
            s.insert("panels".into(), json!(i.panels.len()));
            out.push((i.key.clone(), s));
            for p in &i.panels {
                let reference = i.panel(p.port);
                let mut s = State::new();
                let watts = p.watts.or_else(|| Some(p.volts? * p.amps?)).unwrap_or(0.0);
                put(&mut s, "power", Some(watts.max(0.0)), 1);
                put(&mut s, "voltage", p.volts, 1);
                put(&mut s, "current", p.amps, 2);
                put(&mut s, "energy_today", Some(days.today(&reference, p.today, p.total)), 3);
                put(&mut s, "energy_total", p.total, 3);
                s.insert("inverter".into(), json!(i.key));
                s.insert("port".into(), json!(p.port));
                out.push((reference, s));
            }
        }
        for m in &self.meters {
            let mut s = State::new();
            put(&mut s, "power", Some(m.power), 1);
            for (k, w) in ["power_a", "power_b", "power_c"].into_iter().zip(m.phases) {
                put(&mut s, k, w, 1);
            }
            put(&mut s, "voltage", m.voltage.filter(|v| *v > 0.0), 1);
            if m.energy_in.is_some() {
                put(&mut s, "energy_in", m.energy_in, 3);
                put(&mut s, "energy_out", m.energy_out, 3);
            }
            out.push((m.key.clone(), s));
        }
        for b in &self.batteries {
            // The charge is always there: a battery that does not say it is taken for empty.
            let mut s = battery_state(Some(b.soc.unwrap_or(0.0)), b.power);
            put(&mut s, "capacity", b.capacity.filter(|c| *c > 0.0), 2);
            out.push((b.key.clone(), s));
        }
        for c in &self.choices {
            let mut options = c.options.clone();
            // A choice made elsewhere, which Breezone does not offer, is shown.
            if !options.contains(&c.value) {
                options.push(c.value.clone());
            }
            let mut s = State::new();
            s.insert("value".into(), json!(c.value));
            s.insert("options".into(), json!(options));
            out.push((c.key.clone(), s));
        }
        for l in &self.levels {
            let mut s = State::new();
            s.insert("value".into(), json!(round(l.value, 2)));
            for (k, v) in [("min", json!(l.min)), ("max", json!(l.max)), ("step", json!(l.step)), ("unit", json!(l.unit))] {
                s.insert(k.into(), v);
            }
            out.push((l.key.clone(), s));
        }
        for r in &self.readings {
            let mut s = State::new();
            if r.unit == "°C" {
                put(&mut s, "temperature", Some(r.value), 1);
            } else {
                put(&mut s, "value", Some(r.value), 1);
                s.insert("unit".into(), json!(r.unit));
            }
            out.push((r.key.clone(), s));
        }
        out
    }
}

/// The value an action `set` of `generic.number` asks for, within its limits.
pub fn wanted_level(params: &State, min: f64, max: f64) -> Result<f64> {
    params.get("value").and_then(Value::as_f64).filter(|v| (min..=max).contains(v)).ok_or_else(|| Error::Invalid(format!("a value from {min} to {max} is expected")))
}

/// The code of the choice an action `set` of `generic.select` asks for.
pub fn wanted_choice<T: Copy>(params: &State, choices: &[(T, &str)]) -> Result<T> {
    let wanted = params.get("value").and_then(Value::as_str).unwrap_or_default();
    choices.iter().find(|(_, n)| *n == wanted).map(|(c, _)| *c).ok_or_else(|| Error::Invalid(format!("{wanted}: no such choice")))
}

/// A number written as one or as text.
pub fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|n| n.is_finite())
}

/// `text` in an address or a form: letters and digits stay, the rest is escaped.
pub fn escaped(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// A field of a secret (a password, a key), when it is filled.
pub fn secret_of(secret: Option<&Value>, name: &str) -> Option<String> {
    secret?[name].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

// ---------------------------------------------------------------------------------------
// An inverter that speaks Modbus TCP
// ---------------------------------------------------------------------------------------

/// The form of a source on Modbus TCP, and the connection to it.
pub struct Site {
    pub host: String,
    pub port: Option<u16>,
    pub units: Vec<u8>,
    /// Serial number expected at this address (from the scanner).
    device_id: Option<String>,
    pub days: Days,
    link: RefCell<Option<Rc<Link>>>,
}

impl Site {
    pub fn new(config: &Value) -> Result<Site> {
        Ok(Site {
            host: modbus::host_of(config)?,
            port: modbus::port_of(config)?,
            units: modbus::units_of(config)?,
            device_id: config["device_id"].as_str().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string),
            days: Days::new(config),
            link: RefCell::default(),
        })
    }

    /// The connection, on the port typed or else on `port`.
    pub fn link(&self, port: u16, settle_ms: u32, timeout_ms: u32) -> Rc<Link> {
        let mut link = self.link.borrow_mut();
        Rc::clone(link.get_or_insert_with(|| Rc::new(Link::new(&format!("{}:{}", self.host, self.port.unwrap_or(port)), settle_ms, timeout_ms))))
    }

    /// Refuses another inverter than the one chosen: the address may have changed hands.
    pub fn expect(&self, serial: &str) -> Result<()> {
        match &self.device_id {
            Some(expected) if expected != serial && !serial.is_empty() => {
                Err(Error::Invalid(format!("another inverter answers at this address ({serial}): scan the network again")))
            }
            _ => Ok(()),
        }
    }
}

/// What to say when nothing answers on Modbus TCP.
pub fn no_modbus(e: Error) -> Error {
    match e {
        Error::Unreachable(_) => Error::Unreachable("no answer: Modbus TCP is off, or another program holds the connection".into()),
        e => e,
    }
}

// ---------------------------------------------------------------------------------------
// The energy of the day
// ---------------------------------------------------------------------------------------

/// Seconds after which a gap between two reads is not counted.
const MAX_GAP_S: i64 = 900;
/// How often what is counted here is written down.
const SAVE_EVERY_S: i64 = 300;

#[derive(Debug, Clone, Copy, Default)]
struct Counted {
    at: i64,
    saved: i64,
    kwh: f64,
}

/// What a lifetime counter said last.
#[derive(Debug, Clone, Copy, Default)]
struct Held {
    /// The energy of the day.
    day: f64,
    /// A total lower than the start, until another read says the same.
    lower: Option<f64>,
}

/// The energy of the day, for the inverters that do not count it: from their lifetime counter, or
/// from their power.
pub struct Days {
    tz: chrono_tz::Tz,
    counted: RefCell<BTreeMap<String, Counted>>,
    held: RefCell<BTreeMap<String, Held>>,
}

impl Days {
    /// `timezone` of the form is filled by the server (`fills` of the manifest).
    pub fn new(config: &Value) -> Days {
        let tz = config["timezone"].as_str().and_then(|t| t.parse().ok()).unwrap_or(chrono_tz::Europe::Paris);
        Days { tz, counted: RefCell::default(), held: RefCell::default() }
    }

    pub fn tz(&self) -> chrono_tz::Tz {
        self.tz
    }

    /// The date here, "2026-12-27".
    pub fn date(&self) -> String {
        chrono::DateTime::from_timestamp(host::now(), 0).map(|t| t.with_timezone(&self.tz).date_naive().to_string()).unwrap_or_default()
    }

    fn today(&self, reference: &str, today: Option<f64>, total: Option<f64>) -> f64 {
        match (today, total) {
            (Some(kwh), _) => kwh.max(0.0),
            (None, Some(total)) => self.since_midnight(reference, total),
            (None, None) => 0.0,
        }
    }

    /// `total` less what it was at the first read of the day, kept as "2026-12-11 12345.678".
    ///
    /// An inverter that wakes up or restarts may say zero, or less than before, for a moment: a
    /// lower total is believed only when the next read confirms it.
    fn since_midnight(&self, reference: &str, total: f64) -> f64 {
        let (key, day) = (format!("day:{reference}"), self.date());
        let before = written(&key);
        let start = before.as_ref().filter(|(d, _)| *d == day).map(|(_, v)| *v);
        let mut all = self.held.borrow_mut();
        let held = all.entry(reference.to_string()).or_default();
        let low = total <= 0.0 || before.is_some_and(|(_, v)| total < v);
        let confirmed = held.lower.filter(|l| low && *l > 0.0 && *l <= total);
        held.lower = (low && confirmed.is_none()).then_some(total);
        if held.lower.is_some() {
            return if start.is_some() { held.day } else { 0.0 };
        }
        let from = confirmed.or(start).unwrap_or(total);
        if start != Some(from) {
            host::store_set(&key, Some(format!("{day} {from}").as_bytes()));
        }
        held.day = total - from;
        held.day
    }

    /// Whether something was ever counted under this name.
    pub fn known(&self, reference: &str) -> bool {
        host::store_get(&format!("count:{reference}")).is_some()
    }

    /// The energy of the day of a power read now and then, for what has no counter at all.
    pub fn count(&self, reference: &str, power: f64) -> f64 {
        let (key, day, now) = (format!("count:{reference}"), self.date(), host::now());
        let mut all = self.counted.borrow_mut();
        let c = all.entry(reference.to_string()).or_default();
        let known = kept(&key, &day);
        if c.at == 0 || known.is_none() {
            *c = Counted { at: now, saved: 0, kwh: known.unwrap_or(0.0) };
        }
        let gap = now - c.at;
        if (1..=MAX_GAP_S).contains(&gap) {
            c.kwh += power.max(0.0) * gap as f64 / 3_600_000.0;
        }
        c.at = now;
        if now - c.saved >= SAVE_EVERY_S {
            c.saved = now;
            host::store_set(&key, Some(format!("{day} {}", c.kwh).as_bytes()));
        }
        c.kwh
    }
}

/// The value written for `day`.
fn kept(key: &str, day: &str) -> Option<f64> {
    written(key).filter(|(d, _)| d == day).map(|(_, v)| v)
}

/// A day and its value.
fn written(key: &str) -> Option<(String, f64)> {
    let text = String::from_utf8(host::store_get(key)?).ok()?;
    let (day, value) = text.split_once(' ')?;
    Some((day.to_string(), value.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    fn plant() -> Plant {
        Plant {
            inverters: vec![Inverter {
                key: "inverter".into(),
                name: "Marque X5".into(),
                power: -3.0,
                total: Some(100.0),
                panels: vec![Panel { port: 1, volts: Some(300.0), amps: Some(2.0), ..Panel::default() }],
                ..Inverter::default()
            }],
            meters: vec![Meter { key: "meter".into(), power: -500.04, phases: [Some(-500.0), None, None], ..Meter::default() }],
            batteries: vec![Battery { key: "battery".into(), soc: Some(54.6), power: 800.0, capacity: Some(10.0), ..Battery::default() }],
            choices: vec![Choice { key: "battery/mode".into(), value: "Autre".into(), options: vec!["Auto".into()], ..Choice::default() }],
            readings: vec![Reading { key: "tank".into(), value: 51.24, unit: "°C".into(), ..Reading::default() }],
            ..Plant::default()
        }
    }

    #[test]
    fn devices_and_states() {
        testing::reset();
        testing::set_now(1_766_800_000);
        let p = plant().prefixed("u2.");
        let kinds: Vec<(String, String)> = p.devices().into_iter().map(|d| (d.reference, d.kind)).collect();
        assert_eq!(kinds.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>(), ["u2.inverter", "u2.pv:1", "u2.meter", "u2.battery", "u2.battery/mode", "u2.tank"]);
        assert_eq!(p.devices()[5].traits, ["environment.sensor@1"]);
        let s: BTreeMap<String, State> = p.states(&Days::new(&json!({}))).into_iter().collect();
        assert_eq!((&s["u2.inverter"]["power"], &s["u2.inverter"]["energy_today"], &s["u2.inverter"]["panels"]), (&json!(0.0), &json!(0.0), &json!(1)));
        assert_eq!((&s["u2.pv:1"]["power"], &s["u2.pv:1"]["inverter"]), (&json!(600.0), &json!("u2.inverter")));
        assert_eq!((&s["u2.meter"]["power"], s["u2.meter"].get("energy_in")), (&json!(-500.0), None), "Breezone counts it");
        assert_eq!((&s["u2.battery"]["soc"], &s["u2.battery"]["status"]), (&json!(55), &json!("charging")));
        assert_eq!(s["u2.tank"]["temperature"], 51.2);
        assert_eq!(s["u2.battery/mode"]["options"], json!(["Auto", "Autre"]));
    }

    #[test]
    fn the_day_from_the_lifetime_counter() {
        testing::reset();
        testing::set_now(1_766_800_000);
        let days = Days::new(&json!({"timezone": "Europe/Paris"}));
        assert_eq!(days.today("inverter", None, Some(100.0)), 0.0);
        assert_eq!(days.today("inverter", None, Some(102.5)), 2.5);
        testing::set_now(1_766_800_000 + 86_400);
        assert_eq!(days.today("inverter", None, Some(103.0)), 0.0, "another day");
        assert_eq!(days.today("inverter", Some(7.0), Some(103.0)), 7.0);
        assert_eq!(days.today("inverter", None, None), 0.0);
    }

    #[test]
    fn a_lifetime_counter_that_falls_for_a_moment() {
        testing::reset();
        testing::set_now(1_766_800_000);
        let days = Days::new(&json!({}));
        let read = |total: f64| days.today("inverter", None, Some(total));
        assert_eq!((read(0.0), read(100.0), read(104.0)), (0.0, 0.0, 4.0), "zero is not a start");
        assert_eq!((read(0.0), read(0.0), read(105.0)), (4.0, 4.0, 5.0), "zero, even twice, changes nothing");
        assert_eq!((read(60.0), read(106.0)), (5.0, 6.0));
        // Another inverter behind the same name: its counter is lower and stays so.
        assert_eq!((read(20.0), read(21.0), read(23.0)), (6.0, 1.0, 3.0));
        testing::set_now(1_766_800_000 + 86_400);
        assert_eq!((read(0.0), read(5.0), read(23.0), read(24.5)), (0.0, 0.0, 0.0, 1.5), "nor is it one on another day");
    }

    #[test]
    fn the_day_from_the_power() {
        testing::reset();
        testing::set_now(1_766_800_000);
        let days = Days::new(&json!({}));
        assert_eq!(days.count("inverter", 6000.0), 0.0);
        testing::set_now(1_766_800_600);
        assert_eq!(round(days.count("inverter", 6000.0), 6), 1.0);
        // After a restart, what was counted is found again, and the time it was off is not counted.
        testing::set_now(1_766_800_900);
        let again = Days::new(&json!({}));
        assert_eq!(round(again.count("inverter", 6000.0), 6), 1.0);
        testing::set_now(1_766_810_000);
        assert_eq!(round(again.count("inverter", 6000.0), 6), 1.0, "too long a gap");
        testing::set_now(1_766_900_000);
        assert_eq!(again.count("inverter", 6000.0), 0.0, "another day");
    }

    #[test]
    fn what_an_action_asks() {
        let p = |v: Value| json!({ "value": v }).as_object().cloned().unwrap();
        assert_eq!(wanted_level(&p(json!(20)), 0.0, 100.0).unwrap(), 20.0);
        assert!(wanted_level(&p(json!(120)), 0.0, 100.0).is_err());
        assert_eq!(wanted_choice(&p(json!("B")), &[(1, "A"), (2, "B")]).unwrap(), 2);
        assert!(wanted_choice(&p(json!("C")), &[(1, "A")]).is_err());
        assert_eq!((num(&json!("12.5")), num(&json!(3)), num(&json!("x"))), (Some(12.5), Some(3.0), None));
    }
}
