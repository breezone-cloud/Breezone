//! Huawei SUN2000 inverters over Modbus TCP, with their meter (DTSU666-H, DDSU666-H) and their
//! battery (LUNA2000, LG RESU): through the communication module (SDongleA, port 502) or the
//! Wi-Fi of the inverter itself (port 6607).
//!
//! The registers are those of Huawei's « Solar Inverter Modbus Interface Definitions »: holding
//! ones, 32-bit values high word first. The meter and the battery are read through the inverter,
//! at the same unit.
//!
//! The module accepts one client, and answers only a second or so after the connection: it is
//! kept open. The unit of the inverter depends on the installation (1 most often, 0 by its own
//! Wi-Fi): the usual ones are tried when none is typed.
//!
//! Huawei counts the power of the meter positive when it gives to the grid: turned round here.

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use modbus::{Block, Kept, Link};
use std::rc::Rc;

/// The ports, each with the units usually found there.
const PLACES: [(u16, &[u8]); 2] = [(502, &[1, 0, 100]), (6607, &[0, 1])];
const SETTLE_MS: u32 = 1500;
const TIMEOUT_MS: u32 = 8000;

/// Model (15 registers), then serial number (10).
const IDENTITY: (u16, u16) = (30000, 25);
const STRINGS_COUNT: u16 = 30071;
const MAX_STRINGS: u16 = 24;
/// Voltage and current of each string.
const STRINGS: u16 = 32016;
const VALUES: (u16, u16) = (32064, 26);
const TOTAL: u16 = 32106;
const TODAY: u16 = 32114;
const METER: (u16, u16) = (37100, 26);
const METER_PHASES: (u16, u16) = (37132, 6);
const BATTERY: (u16, u16) = (37758, 10);
const MODE: u16 = 47086;

/// The working modes of the battery that can be chosen, with what is written in the register.
const MODES: [(u16, &str); 3] = [(2, "Autoconsommation"), (5, "Heures creuses"), (4, "Tout au réseau")];

/// The name of a mode read: Breezone does not set the last ones, which want settings of their own.
fn mode_name(code: u16) -> &'static str {
    match code {
        2 => MODES[0].1,
        3 | 5 => MODES[1].1,
        4 => MODES[2].1,
        0 => "Adaptatif",
        1 => "Puissance fixe",
        _ => "Autre",
    }
}

/// A 32-bit value; the largest ones say « nothing ».
fn i32_at(b: &Block, address: u16) -> Option<f64> {
    b.i32(address).filter(|v| !matches!(*v, i32::MAX | i32::MIN | -1)).map(f64::from)
}

fn i16_at(b: &Block, address: u16) -> Option<f64> {
    b.i16(address).filter(|v| !matches!(*v, i16::MAX | i16::MIN)).map(f64::from)
}

fn u16_at(b: &Block, address: u16) -> Option<f64> {
    b.u16(address).filter(|v| *v < 0x7fff).map(f64::from)
}

/// An energy in kWh.
fn energy(b: &Block, address: u16) -> Option<f64> {
    b.u32(address).filter(|v| *v < 0x7fff_ffff).map(|v| f64::from(v) / 100.0)
}

/// One inverter and what hangs on it.
#[derive(Debug, Clone, PartialEq)]
struct Inverter {
    unit: u8,
    model: String,
    serial: String,
    strings: u16,
    meter: bool,
    three_phases: bool,
    battery: bool,
    modes: bool,
}

/// The connection, with the units of the inverters behind it.
type Place = (Rc<Link>, Vec<u8>);

pub struct Huawei {
    host: String,
    port: Option<u16>,
    units: Vec<u8>,
    /// Serial number of the inverter expected at this address (from the scanner).
    device_id: Option<String>,
    place: Kept<Place>,
    inverters: Kept<Vec<Inverter>>,
}

/// The model and the serial number a unit says, when it is an inverter of Huawei.
fn identity_of(regs: &[u16]) -> Option<(String, String)> {
    let b = Block { start: IDENTITY.0, regs: regs.to_vec() };
    let model = b.text(IDENTITY.0, 15).filter(|m| m.to_ascii_uppercase().starts_with("SUN"))?;
    Some((model, b.text(IDENTITY.0 + 15, 10).unwrap_or_default()))
}

/// The first of `units` that is an inverter.
fn unit_among(link: &Link, units: &[u8]) -> Result<Option<(u8, String, String)>> {
    let mut said = None;
    for unit in units {
        match link.probe(*unit, IDENTITY.0, IDENTITY.1) {
            Ok(Ok(regs)) => {
                if let Some((model, serial)) = identity_of(&regs) {
                    return Ok(Some((*unit, model, serial)));
                }
            }
            Ok(Err(_)) => {}
            Err(e) => said = Some(e),
        }
    }
    said.map_or(Ok(None), Err)
}

impl Huawei {
    fn place(&self) -> Result<Place> {
        self.place.get_or(|| {
            let mut said = Error::Unreachable("no answer".into());
            for (port, units) in PLACES {
                if self.port.is_some_and(|p| p != port && PLACES.iter().any(|(known, _)| *known == p)) {
                    continue;
                }
                let link = Link::new(&format!("{}:{}", self.host, self.port.unwrap_or(port)), SETTLE_MS, TIMEOUT_MS);
                if let Err(e) = link.connect() {
                    said = e;
                    if self.port.is_some() {
                        break;
                    }
                    continue;
                }
                if !self.units.is_empty() {
                    return Ok((Rc::new(link), self.units.clone()));
                }
                // The one that answered last time first.
                let mut units = units.to_vec();
                if let Some(known) = host::store_get("unit").and_then(|b| b.first().copied()) {
                    units.retain(|u| *u != known);
                    units.insert(0, known);
                }
                match unit_among(&link, &units) {
                    Ok(Some((unit, _, _))) => {
                        host::store_set("unit", Some(&[unit]));
                        return Ok((Rc::new(link), vec![unit]));
                    }
                    Ok(None) => said = Error::Unsupported("no SUN2000 inverter at the usual units: type its Modbus number".into()),
                    Err(e) => said = e,
                }
                if self.port.is_some() {
                    break;
                }
            }
            Err(match said {
                Error::Unreachable(_) => Error::Unreachable("no answer: Modbus TCP is off, or another program holds its only connection".into()),
                e => e,
            })
        })
    }

    fn inverter(&self, link: &Link, unit: u8) -> Result<Inverter> {
        let (model, serial) = identity_of(&link.read(unit, IDENTITY.0, IDENTITY.1)?.regs).ok_or_else(|| Error::Unsupported(format!("unit {unit} is not a SUN2000 inverter")))?;
        let strings = link.try_read(unit, STRINGS_COUNT, 1)?.ok().and_then(|b| b.u16(STRINGS_COUNT)).filter(|n| *n <= MAX_STRINGS).unwrap_or(0);
        let meter = link.try_read(unit, METER.0, METER.1)?.ok().filter(|b| b.u16(METER.0) == Some(1) || i32_at(b, METER.0 + 1).is_some_and(|v| v > 0.0));
        let battery = link.try_read(unit, BATTERY.0, BATTERY.1)?.ok().is_some_and(|b| b.u32(BATTERY.0).is_some_and(|wh| wh > 0 && wh < 0x7fff_ffff));
        let modes = battery && link.try_read(unit, MODE, 1)?.is_ok();
        let three_phases = meter.as_ref().and_then(|b| b.u16(METER.0 + 25)) == Some(1);
        Ok(Inverter { unit, model, serial, strings, meter: meter.is_some(), three_phases, battery, modes })
    }

    fn inverters(&self) -> Result<Vec<Inverter>> {
        self.inverters.get_or(|| {
            let (link, units) = self.place()?;
            let found: Vec<Inverter> = units.iter().map(|u| self.inverter(&link, *u)).collect::<Result<_>>()?;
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
        let (total, today) = (link.read(inv.unit, TOTAL, 2)?, link.read(inv.unit, TODAY, 2)?);
        let values = link.read(inv.unit, VALUES.0, VALUES.1)?;
        let mut out = vec![(name("inverter"), inverter_state(&values, inv, energy(&total, TOTAL), energy(&today, TODAY)))];

        if inv.strings > 0 {
            let b = link.read(inv.unit, STRINGS, inv.strings * 2)?;
            for port in 1..=inv.strings {
                let at = STRINGS + (port - 1) * 2;
                let (v, a) = (i16_at(&b, at).unwrap_or(0.0) / 10.0, i16_at(&b, at + 1).unwrap_or(0.0) / 100.0);
                let mut s = State::new();
                s.insert("power".into(), json!(modbus::round((v * a).max(0.0), 1)));
                s.insert("voltage".into(), json!(modbus::round(v, 1)));
                s.insert("current".into(), json!(modbus::round(a, 2)));
                // The inverter has no counter for each string.
                s.insert("energy_today".into(), json!(0.0));
                s.insert("inverter".into(), json!(name("inverter")));
                s.insert("port".into(), json!(port));
                out.push((name(&format!("pv:{port}")), s));
            }
        }
        if inv.meter {
            let b = link.read(inv.unit, METER.0, METER.1)?;
            let phases = if inv.three_phases { link.try_read(inv.unit, METER_PHASES.0, METER_PHASES.1)?.ok() } else { None };
            out.push((name("meter"), meter_state(&b, phases.as_ref())));
        }
        if inv.battery {
            let b = link.read(inv.unit, BATTERY.0, BATTERY.1)?;
            let mut s = modbus::battery_state(Some(u16_at(&b, BATTERY.0 + 2).unwrap_or(0.0) / 10.0), i32_at(&b, BATTERY.0 + 7).unwrap_or(0.0));
            if let Some(wh) = b.u32(BATTERY.0).filter(|wh| *wh > 0) {
                s.insert("capacity".into(), json!(modbus::round(f64::from(wh) / 1000.0, 2)));
            }
            out.push((name("battery"), s));
        }
        if inv.modes {
            let now = mode_name(link.read(inv.unit, MODE, 1)?.regs[0]);
            let mut options: Vec<&str> = MODES.iter().map(|(_, n)| *n).collect();
            if !options.contains(&now) {
                options.push(now);
            }
            let mut s = State::new();
            s.insert("value".into(), json!(now));
            s.insert("options".into(), json!(options));
            out.push((name("battery/mode"), s));
        }
        Ok(out)
    }
}

/// The reference of a device: the first inverter's are plain, the others' carry their unit.
fn reference(first: bool, unit: u8, what: &str) -> String {
    if first {
        what.to_string()
    } else {
        format!("u{unit}.{what}")
    }
}

fn inverter_state(b: &Block, inv: &Inverter, total: Option<f64>, today: Option<f64>) -> State {
    let at = VALUES.0;
    // With a battery, the inverter also gives what it stored: the panels are what enters it.
    let power = i32_at(b, if inv.battery { at } else { at + 16 });
    let mut s = State::new();
    s.insert("power".into(), json!(modbus::round(power.unwrap_or(0.0).max(0.0), 1)));
    if let Some(v) = u16_at(b, at + 2).filter(|v| *v > 0.0) {
        s.insert("voltage".into(), json!(modbus::round(v / 10.0, 1)));
    }
    if let Some(f) = u16_at(b, at + 21).filter(|f| *f > 0.0) {
        s.insert("frequency".into(), json!(modbus::round(f / 100.0, 2)));
    }
    if let Some(t) = i16_at(b, at + 23) {
        s.insert("temperature".into(), json!(modbus::round(t / 10.0, 1)));
    }
    s.insert("energy_today".into(), json!(today.unwrap_or(0.0)));
    if let Some(t) = total {
        s.insert("energy_total".into(), json!(t));
    }
    s.insert("panels".into(), json!(inv.strings));
    s
}

fn meter_state(b: &Block, phases: Option<&Block>) -> State {
    let at = METER.0;
    let mut s = State::new();
    s.insert("power".into(), json!(modbus::round(-i32_at(b, at + 13).unwrap_or(0.0), 1)));
    for (k, address) in [("power_a", METER_PHASES.0), ("power_b", METER_PHASES.0 + 2), ("power_c", METER_PHASES.0 + 4)] {
        if let Some(w) = phases.and_then(|p| i32_at(p, address)) {
            s.insert(k.into(), json!(modbus::round(-w, 1)));
        }
    }
    if let Some(v) = i32_at(b, at + 1).filter(|v| *v > 0.0) {
        s.insert("voltage".into(), json!(modbus::round(v / 10.0, 1)));
    }
    // Some meters count what they give below zero.
    let counted = |address: u16| i32_at(b, address).map(|e| modbus::round(e.abs() / 100.0, 2));
    s.insert("energy_in".into(), json!(counted(at + 21).unwrap_or(0.0)));
    if let Some(e) = counted(at + 19) {
        s.insert("energy_out".into(), json!(e));
    }
    s
}

fn devices_of(inv: &Inverter, first: bool) -> Vec<DeviceInfo> {
    let name = |what: &str| reference(first, inv.unit, what);
    let mut out = vec![device(name("inverter"), "solar.inverter", &["energy.power@1", "solar.inverter@1"], format!("Huawei {}", inv.model))];
    for port in 1..=inv.strings {
        out.push(device(name(&format!("pv:{port}")), "solar.panel", &["solar.panel@1"], format!("Entrée {port} ({})", inv.model)));
    }
    if inv.meter {
        out.push(device(name("meter"), "energy.meter", &["energy.power@1", "energy.meter@1"], "Huawei réseau"));
    }
    if inv.battery {
        out.push(device(name("battery"), "energy.battery", &["energy.battery@1", "energy.power@1"], "Huawei batterie"));
    }
    if inv.modes {
        out.push(device(name("battery/mode"), "generic.select", &["generic.select@1"], "Mode de la batterie"));
    }
    out
}

impl Driver for Huawei {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Huawei {
            host: modbus::host_of(&config)?,
            port: modbus::port_of(&config)?,
            units: modbus::units_of(&config)?,
            device_id: config["device_id"].as_str().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string),
            place: Kept::default(),
            inverters: Kept::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        // A battery or a meter may have been added since.
        self.inverters.forget();
        let inverters = self.inverters()?;
        let first = &inverters[0];
        Ok(Described {
            model: format!("Huawei {}", first.model),
            firmware: None,
            devices: inverters.iter().enumerate().flat_map(|(i, inv)| devices_of(inv, i == 0)).collect(),
            identity: Some(first.serial.clone()).filter(|s| !s.is_empty()),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let inverters = self.inverters()?;
        let (link, _) = self.place()?;
        let mut out = vec![];
        for (i, inv) in inverters.iter().enumerate() {
            out.extend(self.states_of(&link, inv, i == 0)?);
        }
        Ok(out)
    }

    fn act(&self, reference_: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let inverters = self.inverters()?;
        let inv = inverters.iter().enumerate().find(|(i, inv)| inv.modes && reference(*i == 0, inv.unit, "battery/mode") == reference_);
        match (inv, trait_name, action) {
            (Some((_, inv)), "generic.select", "set") => {
                let wanted = params.get("value").and_then(Value::as_str).unwrap_or_default();
                let (code, _) = MODES.iter().find(|(_, n)| *n == wanted).ok_or_else(|| Error::Invalid(format!("{wanted}: no such mode")))?;
                self.place()?.0.write(inv.unit, MODE, &[*code])
            }
            _ => Err(Error::Unsupported(format!("{reference_}: {trait_name}.{action}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let inverters = self.inverters()?;
        let (link, _) = self.place()?;
        let hex =
            |unit: u8, (at, count): (u16, u16)| link.try_read(unit, at, count).map_or_else(|e| modbus::message(&e), |r| r.map_or_else(|c| format!("exception {c}"), |b| b.hex()));
        Ok(json!(inverters
            .iter()
            .map(|inv| json!({
                "unit": inv.unit,
                "model": inv.model,
                "strings": inv.strings,
                "values": hex(inv.unit, VALUES),
                "meter": hex(inv.unit, METER),
                "battery": hex(inv.unit, BATTERY),
                "mode": hex(inv.unit, (MODE, 1)),
            }))
            .collect::<Vec<_>>()))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        for (port, units) in PLACES {
            let link = Link::new(&format!("{host_}:{port}"), 1000, 2500);
            if link.connect().is_err() {
                continue;
            }
            if let Ok(Some((_, model, serial))) = unit_among(&link, &units[..2]) {
                return Some(Found { model: format!("Huawei {model}"), device_id: Some(serial).filter(|s| !s.is_empty()), port: Some(port), ..Found::default() });
            }
        }
        None
    }
}

module!(Huawei);

#[cfg(test)]
mod tests;
