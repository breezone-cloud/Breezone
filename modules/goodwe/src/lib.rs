//! GoodWe inverters, on the local network: Modbus over UDP 8899 (families ET and DT) and the older
//! AA55 protocol (family ES), as the `goodwe` library (Home Assistant) speaks them. Read only.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use std::cell::RefCell;

const PORT: u16 = 8899;
const ANSWER_MS: u32 = 1_500;
const TRIES: usize = 3;
const ET: u8 = 0xF7;
const DT: u8 = 0x7F;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Family {
    /// Hybrids of today (ET, EH, BT, BH…).
    Et,
    /// Grid-tied (DT, MS, D-NS, XS…).
    Dt,
    /// Older hybrids (ES, EM, BP).
    Es,
}

/// Three letters of the serial number tell the family.
const ES_TAGS: [&str; 7] = ["ESU", "EMU", "ESA", "BPS", "BPU", "EMJ", "IJL"];
const DT_TAGS: [&str; 16] = ["DTU", "DTS", "KMT", "MSU", "MST", "MSC", "DSN", "DTN", "DST", "NSU", "SSN", "SST", "SSX", "SSY", "PSB", "PSC"];

#[derive(Clone, Debug)]
struct Unit {
    family: Family,
    serial: String,
    model: String,
    firmware: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct Reading {
    solar: f64,
    today: Option<f64>,
    total: Option<f64>,
    temperature: Option<f64>,
    voltage: Option<f64>,
    frequency: Option<f64>,
    /// Power taken from the grid (negative when given), with the energies when metered.
    grid: Option<(f64, Option<(f64, f64)>)>,
    /// Charge and power given (negative when it charges).
    battery: Option<(Option<i64>, f64)>,
}

pub struct GoodWe {
    host: String,
    serial: Option<String>,
    unit: RefCell<Option<Unit>>,
}

fn crc(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0xFFFF, |crc, b| (0..8).fold(crc ^ u16::from(*b), |c, _| if c & 1 == 1 { (c >> 1) ^ 0xA001 } else { c >> 1 }))
}

fn sum(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0u16, |s, b| s.wrapping_add(u16::from(*b)))
}

/// A block of an answer, read by register (Modbus) or by byte (AA55).
struct Block {
    bytes: Vec<u8>,
    first: usize,
    width: usize,
}

impl Block {
    fn at<const N: usize>(&self, place: usize) -> Option<[u8; N]> {
        let from = place.checked_sub(self.first)? * self.width;
        self.bytes.get(from..from + N)?.try_into().ok()
    }

    fn u8(&self, place: usize) -> Option<u8> {
        self.at::<1>(place).map(|[b]| b)
    }

    /// All ones: not measured.
    fn u16(&self, place: usize) -> Option<f64> {
        self.at(place).map(u16::from_be_bytes).filter(|v| *v != u16::MAX).map(f64::from)
    }

    fn i16(&self, place: usize) -> Option<f64> {
        self.at(place).map(i16::from_be_bytes).map(f64::from)
    }

    fn u32(&self, place: usize) -> Option<f64> {
        self.at(place).map(u32::from_be_bytes).filter(|v| *v != u32::MAX).map(f64::from)
    }

    fn i32(&self, place: usize) -> Option<f64> {
        self.at(place).map(i32::from_be_bytes).map(f64::from)
    }

    fn text(&self, from: usize, to: usize) -> String {
        let slice = self.bytes.get(from..to).unwrap_or_default();
        // UTF-16 on some firmwares.
        let wide = matches!(slice, [0, c, ..] if *c != 0);
        let said: String = if wide {
            slice.as_chunks::<2>().0.iter().filter_map(|c| char::from_u32(u32::from(u16::from_be_bytes(*c)))).collect()
        } else {
            slice.iter().map(|b| char::from(*b)).collect()
        };
        said.chars().filter(|c| !c.is_control() && c.is_ascii()).collect::<String>().trim().to_string()
    }

    /// The power of a string from its voltage and its current (tenths).
    fn string(&self, volts: usize, amps: usize) -> f64 {
        (self.u16(volts).unwrap_or(0.0) / 10.0 * self.u16(amps).unwrap_or(0.0) / 10.0).round()
    }

    fn temperature(&self, place: usize) -> Option<f64> {
        self.i16(place).filter(|t| *t != -1.0 && *t != 32767.0).map(|t| t / 10.0)
    }
}

/// The payload of a Modbus answer to a reading of `count` registers.
fn modbus_payload(data: &[u8], count: u16) -> Option<Result<Vec<u8>>> {
    if data.len() < 7 || data[..2] != [0xAA, 0x55] {
        return None;
    }
    // Modbus exception: this register does not exist here.
    if data[3] & 0x80 != 0 {
        return Some(Err(Error::Unsupported("GoodWe: register refused".into())));
    }
    let len = usize::from(data[4]);
    if data[3] != 3 || len != usize::from(count) * 2 || data.len() < len + 7 {
        return None;
    }
    let told = u16::from_le_bytes([data[len + 5], data[len + 6]]);
    (crc(&data[2..len + 5]) == told).then(|| Ok(data[5..len + 5].to_vec()))
}

/// The payload of an AA55 answer of type `kind`.
fn aa55_payload(data: &[u8], kind: [u8; 2]) -> Option<Vec<u8>> {
    if data.len() < 9 || data[..2] != [0xAA, 0x55] || data[4..6] != kind || data.len() != usize::from(data[6]) + 9 {
        return None;
    }
    let end = data.len() - 2;
    (sum(&data[..end]) == u16::from_be_bytes([data[end], data[end + 1]])).then(|| data[7..end].to_vec())
}

impl GoodWe {
    fn ask<T>(&self, request: &[u8], read: impl Fn(&[u8]) -> Option<T>) -> Result<T> {
        for _ in 0..TRIES {
            let s = host::udp(&format!("udp://{}:{PORT}", self.host))?;
            let answer = host::send(s, request).and_then(|()| host::receive(s, ANSWER_MS));
            host::unsubscribe(s);
            if let Some(v) = answer.ok().as_deref().and_then(&read) {
                return Ok(v);
            }
        }
        Err(Error::Unreachable(format!("GoodWe {}: no answer", self.host)))
    }

    fn registers(&self, address: u8, first: u16, count: u16) -> Result<Block> {
        let mut request = vec![address, 3];
        request.extend(first.to_be_bytes());
        request.extend(count.to_be_bytes());
        request.extend(crc(&request).to_le_bytes());
        let bytes = self.ask(&request, |d| modbus_payload(d, count))??;
        Ok(Block { bytes, first: usize::from(first), width: 2 })
    }

    fn aa55(&self, command: [u8; 3], kind: [u8; 2]) -> Result<Block> {
        let mut request = vec![0xAA, 0x55, 0xC0, 0x7F];
        request.extend(command);
        request.extend(sum(&request).to_be_bytes());
        Ok(Block { bytes: self.ask(&request, |d| aa55_payload(d, kind))?, first: 0, width: 1 })
    }

    fn load(&self) -> Result<Unit> {
        let older = self.aa55([1, 2, 0], [1, 0x82]).ok();
        let told = older.as_ref().map(|b| b.text(31, 47)).unwrap_or_default();
        let has = |tags: &[&str]| tags.iter().any(|t| told.contains(t));
        let modern = |family: Family, b: &Block| Unit { family, serial: b.text(6, 22), model: b.text(22, 32), firmware: None };
        let u = if let Some(b) = older.as_ref().filter(|_| has(&ES_TAGS)) {
            Unit { family: Family::Es, serial: told, model: b.text(5, 15), firmware: Some(b.text(0, 5)) }
        } else {
            let et = if has(&DT_TAGS) { None } else { self.registers(ET, 35000, 0x21).ok().filter(|b| !b.text(6, 22).is_empty()) };
            match et {
                Some(b) => Unit { firmware: Some(b.text(42, 54)), ..modern(Family::Et, &b) },
                None => modern(Family::Dt, &self.registers(DT, 30001, 0x28)?),
            }
        };
        if u.serial.is_empty() {
            return Err(Error::Invalid(format!("{}: not a GoodWe inverter", self.host)));
        }
        if let Some(expected) = self.serial.as_ref().filter(|e| **e != u.serial) {
            return Err(Error::Unreachable(format!("{} is now another inverter ({}, not {expected}): give its new address", self.host, u.serial)));
        }
        *self.unit.borrow_mut() = Some(u.clone());
        Ok(u)
    }

    fn unit(&self) -> Result<Unit> {
        let known = self.unit.borrow().clone();
        known.map_or_else(|| self.load(), Ok)
    }

    fn reading(&self, family: Family) -> Result<Reading> {
        let tenth = |v: Option<f64>| v.map(|v| v / 10.0);
        match family {
            Family::Et => {
                let b = self.registers(ET, 35100, 0x7D)?;
                let battery = b.u16(35184).unwrap_or(0.0) != 0.0;
                let soc = || self.registers(ET, 37000, 0x18).ok()?.u16(37007).map(|s| s as i64);
                Ok(Reading {
                    solar: [35105, 35109, 35113, 35117].iter().filter_map(|r| b.i32(*r)).map(|w| w.max(0.0)).sum(),
                    today: tenth(b.u32(35193)),
                    total: tenth(b.u32(35191)),
                    temperature: b.temperature(35176),
                    voltage: tenth(b.u16(35121)),
                    frequency: b.i16(35123).map(|f| f / 100.0),
                    // Told positive when the house gives.
                    grid: b.i16(35140).map(|w| (-w, tenth(b.u32(35200)).zip(tenth(b.u32(35195))))),
                    battery: battery.then(|| (soc(), b.i32(35182).unwrap_or(0.0))),
                })
            }
            Family::Dt => {
                let b = self.registers(DT, 30100, 0x49)?;
                // Only with a meter.
                let meter = self.registers(DT, 30195, 0x0F).ok().filter(|m| m.u16(30209) == Some(1.0));
                let wh = |v: Option<f64>| v.map(|v| v / 1000.0);
                Ok(Reading {
                    solar: [30103, 30105, 30107, 30109].iter().map(|r| b.string(*r, r + 1)).sum(),
                    today: tenth(b.u16(30144)),
                    total: tenth(b.u32(30145)),
                    temperature: b.temperature(30141),
                    voltage: tenth(b.u16(30118)),
                    frequency: b.i16(30124).map(|f| f / 100.0),
                    grid: meter.and_then(|m| Some((-m.i32(30195)?, wh(m.u32(30199)).zip(wh(m.u32(30197)))))),
                    battery: None,
                })
            }
            Family::Es => {
                let b = self.aa55([1, 6, 0], [1, 0x86])?;
                let mode = b.u8(30).unwrap_or(0);
                let gives = b.string(10, 18);
                let exported = b.i16(38).unwrap_or(0.0).abs() * if b.u8(80) == Some(2) { -1.0 } else { 1.0 };
                Ok(Reading {
                    solar: b.string(0, 2) + b.string(5, 7),
                    today: tenth(b.u16(67)),
                    total: tenth(b.u32(59)),
                    temperature: b.temperature(53),
                    voltage: tenth(b.u16(34)),
                    frequency: b.i16(40).map(|f| f / 100.0),
                    grid: Some((-exported, None)),
                    battery: (mode != 0).then(|| (b.u8(26).map(i64::from), if mode == 3 { -gives } else { gives })),
                })
            }
        }
    }
}

/// The devices of an inverter, with what they read.
fn devices(u: &Unit, r: &Reading) -> Vec<(DeviceInfo, State)> {
    let state = |v: Value| v.as_object().cloned().unwrap_or_default();
    let mut s = state(json!({"power": r.solar, "energy_today": r.today.unwrap_or(0.0), "panels": 0}));
    for (k, v) in [("energy_total", r.total), ("temperature", r.temperature), ("voltage", r.voltage.filter(|v| *v > 0.0)), ("frequency", r.frequency.filter(|f| *f > 0.0))] {
        if let Some(v) = v {
            s.insert(k.into(), json!(v));
        }
    }
    let mut out = vec![(device("inverter", "solar.inverter", &["energy.power@1", "solar.inverter@1"], format!("GoodWe {}", u.model).trim().to_string()), s)];
    if let Some((power, energies)) = r.grid {
        // No « -0 ».
        let mut s = state(json!({"power": power + 0.0}));
        let mut traits = vec!["energy.power@1"];
        if let Some((taken, given)) = energies {
            traits.push("energy.meter@1");
            s.insert("energy_in".into(), json!(taken));
            s.insert("energy_out".into(), json!(given));
        }
        out.push((device("grid", if energies.is_some() { "energy.meter" } else { "energy.power" }, &traits, "GoodWe réseau"), s));
    }
    if let Some((soc, gives)) = r.battery {
        let status = if gives > 10.0 {
            "discharging"
        } else if gives < -10.0 {
            "charging"
        } else {
            "idle"
        };
        let mut s = state(json!({"status": status, "power": -gives + 0.0}));
        let mut traits = vec!["energy.power@1"];
        if let Some(c) = soc {
            traits.insert(0, "energy.battery@1");
            s.insert("soc".into(), json!(c.clamp(0, 100)));
        } else {
            s.remove("status");
        }
        out.push((device("battery", "energy.battery", &traits, "GoodWe batterie"), s));
    }
    out
}

impl Driver for GoodWe {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
            return Err(Error::Invalid("invalid GoodWe address".into()));
        }
        Ok(GoodWe { host: host_.to_string(), serial: config["device_id"].as_str().filter(|s| !s.is_empty()).map(str::to_string), unit: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let u = self.load()?;
        let r = self.reading(u.family)?;
        Ok(Described {
            model: format!("GoodWe {}", u.model).trim().to_string(),
            firmware: u.firmware.clone().filter(|f| !f.is_empty()),
            identity: Some(format!("goodwe-{}", u.serial)),
            devices: devices(&u, &r).into_iter().map(|(d, _)| d).collect(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let u = self.unit()?;
        Ok(devices(&u, &self.reading(u.family)?).into_iter().map(|(d, s)| (d.reference, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        // Its Wi-Fi module answers; the same one is in hardware of other makers: the inverter is asked.
        announced?.get("udp")?;
        let u = GoodWe { host: host_.to_string(), serial: None, unit: RefCell::default() }.load().ok()?;
        Some(Found { model: format!("GoodWe {}", u.model).trim().to_string(), device_id: Some(u.serial), ..Found::default() })
    }
}

module!(GoodWe);
