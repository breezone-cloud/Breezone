//! SolarEdge inverters over Modbus TCP (port 1502 set by SetApp, 502 on those with a screen), with
//! the meters and the batteries behind them.
//!
//! The registers are the holding ones of « SunSpec Implementation Technical Note »: the inverter
//! at 40000, then its inputs (model 160, on some), then its meters, each of a fixed size. What
//! SunSpec does not have here is SolarEdge's own: the batteries (0xE100, 0xE200, 0xE400) and the
//! storage control (0xE000), floats with their low word first.
//!
//! The inverter accepts one Modbus client at a time: the connection is kept open. Inverters
//! chained on one (leader and followers) answer through it, each under its unit.
//!
//! * SolarEdge counts the power of a meter positive when it gives to the grid: turned round here.
//! * With a battery, the panels give what enters the inverter plus what the battery takes. The
//!   energies stay those the inverter gave (what it stores counts when it comes out).
//! * No counter of the day: today's energy is the lifetime one minus what it was at the start of
//!   the day (in the server's time zone), or at the first read of the day.

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use modbus::{Block, Kept, Link};

const PORTS: [u16; 2] = [1502, 502];
const TIMEOUT_MS: u32 = 5000;

const COMMON: (u16, u16) = (40000, 69);
/// The inverter's model (101 to 103), its length, then its values.
const INVERTER: (u16, u16) = (40069, 40);
/// Where the model of the inputs (160) is, or else the first meter.
const AFTER_INVERTER: u16 = 40121;
const MAX_INPUTS: u16 = 8;
/// A meter: its common block (67 registers), its model (201 to 204) and length, its values (105).
const METER_STEP: u16 = 174;
const METER_MODEL: u16 = 67;
const METER_VALUES: (u16, u16) = (69, 53);
const BATTERIES: [u16; 3] = [0xe100, 0xe200, 0xe400];
const BATTERY_INFO: u16 = 0x4c;
const BATTERY_VALUES: (u16, u16) = (0x6c, 28);
const STORAGE: (u16, u16) = (0xe000, 10);
const RESERVE: u16 = 0xe008;

// ---------------------------------------------------------------------------------------
// SunSpec values
// ---------------------------------------------------------------------------------------

fn factor(b: &Block, address: u16) -> Option<f64> {
    b.i16(address).filter(|s| (-10..=10).contains(s)).map(|s| 10f64.powi(s.into()))
}

fn signed(b: &Block, address: u16, sf: u16) -> Option<f64> {
    Some(f64::from(b.i16(address).filter(|v| *v != i16::MIN)?) * factor(b, sf)?)
}

fn unsigned(b: &Block, address: u16, sf: u16) -> Option<f64> {
    Some(f64::from(b.u16(address).filter(|v| *v != 0xffff)?) * factor(b, sf)?)
}

/// A lifetime energy, in kWh; 0 is « not counted yet ».
fn energy(b: &Block, address: u16, sf: u16) -> Option<f64> {
    Some(f64::from(b.u32(address).filter(|v| *v != 0 && *v != u32::MAX)?) * factor(b, sf)? / 1000.0)
}

/// Lifetime energy at the start of the day, kept in the store: "2026-12-11 12345.678".
fn today(reference: &str, tz: chrono_tz::Tz, total: f64) -> f64 {
    let Some(day) = chrono::DateTime::from_timestamp(host::now(), 0).map(|t| t.with_timezone(&tz).date_naive().to_string()) else { return 0.0 };
    let key = format!("day:{reference}");
    let kept = host::store_get(&key).and_then(|b| String::from_utf8(b).ok());
    let start = kept.as_deref().and_then(|k| k.split_once(' ')).filter(|(d, _)| *d == day).and_then(|(_, v)| v.parse::<f64>().ok()).filter(|v| *v <= total);
    let start = start.unwrap_or_else(|| {
        host::store_set(&key, Some(format!("{day} {total}").as_bytes()));
        total
    });
    modbus::round(total - start, 3)
}

// ---------------------------------------------------------------------------------------
// What is behind an address
// ---------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct Meter {
    /// Its number (from 1), which is its place.
    index: u16,
    at: u16,
    /// 201 to 204: one phase, two, three.
    model: u16,
    /// What it measures, as set in the inverter ("Export+Import", "Consumption"…).
    option: String,
}

#[derive(Debug, Clone, PartialEq)]
struct Battery {
    index: u16,
    at: u16,
    name: String,
    capacity: f64,
}

/// One inverter and what hangs on it.
#[derive(Debug, Clone, PartialEq)]
struct Inverter {
    unit: u8,
    model: String,
    version: Option<String>,
    serial: String,
    inputs: u16,
    meters: Vec<Meter>,
    batteries: Vec<Battery>,
    reserve: bool,
}

/// The reference of a device: the first inverter's are plain, the others' carry their unit.
fn reference(first: bool, unit: u8, what: &str) -> String {
    if first {
        what.to_string()
    } else {
        format!("u{unit}.{what}")
    }
}

fn numbered(what: &str, index: u16) -> String {
    if index == 1 {
        what.to_string()
    } else {
        format!("{what}:{index}")
    }
}

pub struct SolarEdge {
    host: String,
    port: Option<u16>,
    units: Vec<u8>,
    /// Serial number of the inverter expected at this address (from the scanner).
    device_id: Option<String>,
    tz: chrono_tz::Tz,
    link: Kept<std::rc::Rc<Link>>,
    inverters: Kept<Vec<Inverter>>,
}

impl SolarEdge {
    /// The connection: on the port typed, or on the first of SolarEdge's that answers.
    fn link(&self) -> Result<std::rc::Rc<Link>> {
        self.link.get_or(|| {
            let ports: Vec<u16> = self.port.map_or_else(|| PORTS.to_vec(), |p| vec![p]);
            let mut said = Error::Unreachable("no answer".into());
            for port in ports {
                let link = Link::new(&format!("{}:{port}", self.host), 0, TIMEOUT_MS);
                match link.probe(self.units[0], COMMON.0, 2) {
                    Ok(_) => return Ok(std::rc::Rc::new(link)),
                    Err(e) => said = e,
                }
            }
            Err(match said {
                Error::Unreachable(_) => Error::Unreachable("no answer: Modbus TCP is off, or another program holds its only connection".into()),
                e => e,
            })
        })
    }

    fn inputs(&self, link: &Link, unit: u8) -> Result<u16> {
        let head = link.try_read(unit, AFTER_INVERTER, 10)?.ok();
        Ok(head.filter(|b| b.u16(AFTER_INVERTER) == Some(160)).and_then(|b| b.u16(AFTER_INVERTER + 8)).filter(|n| (1..=MAX_INPUTS).contains(n)).unwrap_or(0))
    }

    fn inverter(&self, link: &Link, unit: u8) -> Result<Inverter> {
        let c = link.read(unit, COMMON.0, COMMON.1)?;
        if (c.u16(40000), c.u16(40001)) != (Some(0x5375), Some(0x6e53)) || !c.text(40004, 16).is_some_and(|m| m.to_ascii_lowercase().contains("solaredge")) {
            return Err(Error::Unsupported("not a SolarEdge inverter".into()));
        }
        let mut found = Inverter {
            unit,
            model: c.text(40020, 16).unwrap_or_else(|| "SolarEdge".into()),
            version: c.text(40044, 8),
            serial: c.text(40052, 16).unwrap_or_else(|| format!("unit{unit}")),
            inputs: self.inputs(link, unit)?,
            meters: vec![],
            batteries: vec![],
            reserve: false,
        };
        // The inputs, when there, push the meters further.
        let first = AFTER_INVERTER + if found.inputs > 0 { 10 + 20 * found.inputs } else { 0 };
        for index in 1..=3 {
            let at = first + METER_STEP * (index - 1);
            let Ok(b) = link.try_read(unit, at, METER_MODEL + 1)? else { break };
            let model = b.u16(at + METER_MODEL).unwrap_or(0);
            if b.u16(at) != Some(1) || !(201..=204).contains(&model) {
                break;
            }
            found.meters.push(Meter { index, at, model, option: b.text(at + 34, 8).unwrap_or_default() });
        }
        for (index, at) in (1..).zip(BATTERIES) {
            // Some firmwares say nothing at all of a battery they do not have.
            let Ok(Ok(b)) = link.try_read(unit, at, BATTERY_INFO) else { break };
            if let (Some(maker), Some(rated)) = (b.text(at, 16), b.f32_low(at + 0x42).filter(|e| *e > 0.0)) {
                let model = b.text(at + 0x10, 16).unwrap_or_default();
                let name = if model.starts_with(&maker) { model } else { format!("{maker} {model}").trim().to_string() };
                found.batteries.push(Battery { index, at, name, capacity: rated / 1000.0 });
            }
        }
        found.reserve = !found.batteries.is_empty() && self.reserve(link, unit)?.is_some();
        Ok(found)
    }

    /// The part of the battery kept for a power cut, in percent.
    fn reserve(&self, link: &Link, unit: u8) -> Result<Option<f64>> {
        Ok(link.try_read(unit, STORAGE.0, STORAGE.1)?.ok().and_then(|b| b.f32_low(RESERVE)).filter(|p| (0.0..=100.0).contains(p)))
    }

    fn inverters(&self) -> Result<Vec<Inverter>> {
        self.inverters.get_or(|| {
            let link = self.link()?;
            let found: Vec<Inverter> = self.units.iter().map(|u| self.inverter(&link, *u)).collect::<Result<_>>()?;
            match &self.device_id {
                Some(expected) if *expected != found[0].serial => {
                    Err(Error::Invalid(format!("another inverter answers at this address ({}): scan the network again", found[0].serial)))
                }
                _ => Ok(found),
            }
        })
    }

    fn states_of(&self, link: &Link, inv: &Inverter, first: bool) -> Result<Vec<(String, State)>> {
        let name = |what: &str| reference(first, inv.unit, what);
        let mut out = vec![];

        let mut stored = None;
        for battery in &inv.batteries {
            let (offset, count) = BATTERY_VALUES;
            let at = battery.at + offset;
            let b = link.read(inv.unit, at, count)?;
            // Outside of these states the inverter leaves any value in the power.
            let runs = matches!(b.u32_low(at + 26), Some(3 | 4 | 6 | 7));
            let power = b.f32_low(at + 8).filter(|_| runs).unwrap_or(0.0);
            *stored.get_or_insert(0.0) += power;
            let mut s = modbus::battery_state(Some(b.f32_low(at + 24).unwrap_or(0.0)), power);
            s.insert("capacity".into(), json!(modbus::round(battery.capacity, 2)));
            out.push((name(&numbered("battery", battery.index)), s));
        }

        if inv.inputs > 0 {
            let b = link.read(inv.unit, AFTER_INVERTER, 10 + 20 * inv.inputs)?;
            let (amps, volts, watts, hours) = (AFTER_INVERTER + 2, AFTER_INVERTER + 3, AFTER_INVERTER + 4, AFTER_INVERTER + 5);
            for port in 1..=inv.inputs {
                let at = AFTER_INVERTER + 10 + 20 * (port - 1);
                let panel = name(&format!("pv:{port}"));
                let (v, a) = (unsigned(&b, at + 10, volts), unsigned(&b, at + 9, amps));
                let power = unsigned(&b, at + 11, watts).or_else(|| Some(v? * a?)).unwrap_or(0.0);
                let mut s = State::new();
                s.insert("power".into(), json!(modbus::round(power, 1)));
                if let Some(v) = v {
                    s.insert("voltage".into(), json!(modbus::round(v, 1)));
                }
                if let Some(a) = a {
                    s.insert("current".into(), json!(modbus::round(a, 2)));
                }
                let total = energy(&b, at + 12, hours);
                s.insert("energy_today".into(), json!(total.map_or(0.0, |t| today(&panel, self.tz, t))));
                if let Some(t) = total {
                    s.insert("energy_total".into(), json!(modbus::round(t, 3)));
                }
                s.insert("inverter".into(), json!(name("inverter")));
                s.insert("port".into(), json!(port));
                out.push((panel, s));
            }
        }

        out.push((name("inverter"), self.inverter_state(&link.read(inv.unit, INVERTER.0, INVERTER.1)?, inv, &name("inverter"), stored)));

        for meter in &inv.meters {
            let b = link.read(inv.unit, meter.at + METER_VALUES.0, METER_VALUES.1)?;
            out.push((name(&numbered("meter", meter.index)), meter_state(&b, meter)));
        }

        if inv.reserve {
            let mut s = State::new();
            s.insert("value".into(), json!(self.reserve(link, inv.unit)?.map_or(0.0, |p| modbus::round(p, 0))));
            for (k, v) in [("min", json!(0)), ("max", json!(100)), ("step", json!(1)), ("unit", json!("%"))] {
                s.insert(k.into(), v);
            }
            out.push((name("battery/reserve"), s));
        }
        Ok(out)
    }

    /// `stored`: what the batteries take (negative when they give), `None` without any.
    fn inverter_state(&self, b: &Block, inv: &Inverter, reference: &str, stored: Option<f64>) -> State {
        let at = INVERTER.0;
        let gives = signed(b, at + 14, at + 15).unwrap_or(0.0);
        let power = match stored {
            Some(stored) => signed(b, at + 31, at + 32).map_or(gives, |enters| enters + stored),
            None => gives,
        };
        let mut s = State::new();
        s.insert("power".into(), json!(modbus::round(power.max(0.0), 1)));
        // One phase: between the wires. Three: each with the neutral.
        let volts = if b.u16(at) == Some(101) { at + 7 } else { at + 10 };
        if let Some(v) = unsigned(b, volts, at + 13).filter(|v| *v > 0.0) {
            s.insert("voltage".into(), json!(modbus::round(v, 1)));
        }
        if let Some(a) = unsigned(b, at + 2, at + 6) {
            s.insert("current".into(), json!(modbus::round(a, 2)));
        }
        if let Some(f) = unsigned(b, at + 16, at + 17).filter(|f| *f > 0.0) {
            s.insert("frequency".into(), json!(modbus::round(f, 2)));
        }
        if let Some(t) = signed(b, at + 34, at + 37).filter(|t| *t != 0.0) {
            s.insert("temperature".into(), json!(modbus::round(t, 1)));
        }
        let total = energy(b, at + 24, at + 26);
        s.insert("energy_today".into(), json!(total.map_or(0.0, |t| today(reference, self.tz, t))));
        if let Some(t) = total {
            s.insert("energy_total".into(), json!(modbus::round(t, 3)));
        }
        s.insert("panels".into(), json!(inv.inputs));
        s
    }

    fn set_reserve(&self, inv: &Inverter, percent: f64) -> Result<()> {
        if !(0.0..=100.0).contains(&percent) {
            return Err(Error::Invalid(format!("reserve out of 0–100 %: {percent}")));
        }
        let bits = (percent.round() as f32).to_bits();
        self.link()?.write(inv.unit, RESERVE, &[bits as u16, (bits >> 16) as u16])
    }
}

fn meter_state(b: &Block, meter: &Meter) -> State {
    let at = meter.at + METER_VALUES.0;
    let mut s = State::new();
    let taken = |address: u16| signed(b, address, at + 20).map(|w| modbus::round(-w, 1));
    s.insert("power".into(), json!(taken(at + 16).unwrap_or(0.0)));
    if meter.model >= 203 {
        for (k, address) in [("power_a", at + 17), ("power_b", at + 18), ("power_c", at + 19)] {
            if let Some(w) = taken(address) {
                s.insert(k.into(), json!(w));
            }
        }
    }
    if let Some(v) = signed(b, at + 5, at + 13).filter(|v| *v > 0.0) {
        s.insert("voltage".into(), json!(modbus::round(v, 1)));
    }
    s.insert("energy_in".into(), json!(energy(b, at + 44, at + 52).map_or(0.0, |e| modbus::round(e, 3))));
    if let Some(e) = energy(b, at + 36, at + 52) {
        s.insert("energy_out".into(), json!(modbus::round(e, 3)));
    }
    s
}

/// What a meter measures, from its option.
fn meter_name(meter: &Meter) -> &'static str {
    let option = meter.option.to_ascii_lowercase();
    if option.contains("consumption") && !option.contains("export") {
        "consommation"
    } else if option.contains("production") {
        "production"
    } else {
        "réseau"
    }
}

fn devices_of(inv: &Inverter, first: bool) -> Vec<DeviceInfo> {
    let name = |what: &str| reference(first, inv.unit, what);
    let title = format!("SolarEdge {}", inv.model.trim_start_matches("SolarEdge ").trim());
    let mut out = vec![device(name("inverter"), "solar.inverter", &["energy.power@1", "solar.inverter@1"], title.clone())];
    for port in 1..=inv.inputs {
        out.push(device(name(&format!("pv:{port}")), "solar.panel", &["solar.panel@1"], format!("Entrée {port} ({title})")));
    }
    for m in &inv.meters {
        out.push(device(name(&numbered("meter", m.index)), "energy.meter", &["energy.power@1", "energy.meter@1"], format!("SolarEdge {}", meter_name(m))));
    }
    for b in &inv.batteries {
        out.push(device(name(&numbered("battery", b.index)), "energy.battery", &["energy.battery@1", "energy.power@1"], b.name.clone()));
    }
    if inv.reserve {
        out.push(device(name("battery/reserve"), "generic.number", &["generic.number@1"], "Réserve de la batterie"));
    }
    out
}

impl Driver for SolarEdge {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let mut units = modbus::units_of(&config)?;
        if units.is_empty() {
            units.push(1);
        }
        Ok(SolarEdge {
            host: modbus::host_of(&config)?,
            port: modbus::port_of(&config)?,
            units,
            device_id: config["device_id"].as_str().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string),
            tz: config["timezone"].as_str().and_then(|t| t.parse().ok()).unwrap_or(chrono_tz::Europe::Paris),
            link: Kept::default(),
            inverters: Kept::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        // A battery or a meter may have been added since.
        self.inverters.forget();
        let inverters = self.inverters()?;
        let first = &inverters[0];
        Ok(Described {
            model: format!("SolarEdge {}", first.model),
            firmware: first.version.clone(),
            devices: inverters.iter().enumerate().flat_map(|(i, inv)| devices_of(inv, i == 0)).collect(),
            identity: Some(first.serial.clone()),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let inverters = self.inverters()?;
        let link = self.link()?;
        let mut out = vec![];
        for (i, inv) in inverters.iter().enumerate() {
            out.extend(self.states_of(&link, inv, i == 0)?);
        }
        Ok(out)
    }

    fn act(&self, reference_: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let inverters = self.inverters()?;
        let inv = inverters.iter().enumerate().find(|(i, inv)| inv.reserve && reference(*i == 0, inv.unit, "battery/reserve") == reference_);
        match (inv, trait_name, action) {
            (Some((_, inv)), "generic.number", "set") => self.set_reserve(inv, params.get("value").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("value expected".into()))?),
            _ => Err(Error::Unsupported(format!("{reference_}: {trait_name}.{action}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let link = self.link()?;
        let inverters = self.inverters()?;
        let hex =
            |unit: u8, (at, count): (u16, u16)| link.try_read(unit, at, count).map_or_else(|e| modbus::message(&e), |r| r.map_or_else(|c| format!("exception {c}"), |b| b.hex()));
        Ok(json!(inverters
            .iter()
            .map(|inv| json!({
                "unit": inv.unit,
                "model": inv.model,
                "version": inv.version,
                "inputs": inv.inputs,
                "meters": inv.meters.iter().map(|m| json!({"at": m.at, "model": m.model, "option": m.option, "values": hex(inv.unit, (m.at + METER_VALUES.0, METER_VALUES.1))})).collect::<Vec<_>>(),
                "batteries": inv.batteries.iter().map(|b| json!({"at": b.at, "name": b.name, "capacity": b.capacity, "values": hex(inv.unit, (b.at + BATTERY_VALUES.0, BATTERY_VALUES.1))})).collect::<Vec<_>>(),
                "inverter": hex(inv.unit, INVERTER),
                "storage": hex(inv.unit, STORAGE),
            }))
            .collect::<Vec<_>>()))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        for port in PORTS {
            let link = Link::new(&format!("{host_}:{port}"), 0, 2000);
            let Ok(Ok(c)) = link.try_read(1, COMMON.0, COMMON.1) else { continue };
            if c.text(40004, 16).is_some_and(|m| m.to_ascii_lowercase().contains("solaredge")) {
                let model = format!("SolarEdge {}", c.text(40020, 16).unwrap_or_default()).trim().to_string();
                return Some(Found { model, device_id: c.text(40052, 16), firmware: c.text(40044, 8), port: Some(port), ..Found::default() });
            }
        }
        None
    }
}

module!(SolarEdge);

#[cfg(test)]
mod tests;
