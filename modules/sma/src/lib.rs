//! SMA inverters on the local network, with what they know of the grid (from a Sunny Home Manager
//! or an energy meter) and of their battery. Two ways, the same values:
//!
//! * with the password of the user, the interface of their own web page ([`web`]), on at first;
//! * without one, Modbus TCP (unit 3, SMA's own registers), which the installer turns on.

#[cfg(test)]
mod tests;
mod web;

use breezone_module_sdk::{device, json, module, Described, Driver, Error, Found, Result, State, Value};
use modbus::{battery_state, round, Kept, Link, Registers};
use web::Web;

const UNIT: u8 = 3;
const TIMEOUT_MS: u32 = 5_000;

/// What an inverter tells; `None`: it does not have it. Watts and Wh.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Values {
    pub serial: Option<String>,
    pub name: Option<String>,
    pub firmware: Option<String>,
    /// To the home or the grid, with what the battery gives.
    pub power: Option<f64>,
    pub today: Option<f64>,
    pub total: Option<f64>,
    pub voltage: Option<f64>,
    pub frequency: Option<f64>,
    pub temperature: Option<f64>,
    /// Inputs of panels that say something.
    pub inputs: usize,
    pub taken: Option<f64>,
    pub given: Option<f64>,
    pub taken_total: Option<f64>,
    pub given_total: Option<f64>,
    pub soc: Option<f64>,
    pub charge: Option<f64>,
    pub discharge: Option<f64>,
}

enum Way {
    Web(Web),
    Modbus(Link),
}

pub struct Sma {
    way: Way,
    device_id: Option<String>,
    /// What this inverter has, found out in `describe`: asleep, it leaves most of it out.
    has: Kept<Has>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Has {
    solar: bool,
    meter: bool,
    battery: bool,
}

/// SMA writes « nothing » as the largest number of each kind.
fn register(link: &Link, address: u16, words: u16) -> Result<Option<u64>> {
    let Ok(b) = link.try_read_of(Registers::Input, UNIT, address, words)? else { return Ok(None) };
    Ok(if words == 4 { b.u64(address).filter(|v| *v != u64::MAX) } else { b.u32(address).filter(|v| *v != u32::MAX).map(u64::from) })
}

fn signed(link: &Link, address: u16) -> Result<Option<f64>> {
    Ok(register(link, address, 2)?.map(|v| v as u32 as i32).filter(|v| *v != i32::MIN).map(f64::from))
}

fn unsigned(link: &Link, address: u16) -> Result<Option<f64>> {
    Ok(register(link, address, 2)?.map(|v| v as f64))
}

/// A lifetime counter: 64 bits, or 32 on older inverters.
fn counter(link: &Link, wide: u16, narrow: u16) -> Result<Option<f64>> {
    match register(link, wide, 4)? {
        Some(v) => Ok(Some(v as f64)),
        None => unsigned(link, narrow),
    }
}

/// The serial number and the kind of device (8001: inverter, 8007: battery, 8009: hybrid).
fn who(link: &Link) -> Result<(String, &'static str)> {
    let kind = register(link, 30051, 2)?;
    let name = match kind {
        Some(8001 | 8002) => "SMA",
        Some(8007) => "SMA Sunny Boy Storage",
        Some(8009) => "SMA hybride",
        _ => return Err(Error::Invalid("not an SMA inverter".into())),
    };
    let serial = register(link, 30057, 2)?.filter(|s| *s > 0).ok_or_else(|| Error::Invalid("not an SMA inverter".into()))?;
    Ok((serial.to_string(), name))
}

fn by_modbus(link: &Link) -> Result<Values> {
    let (serial, name) = who(link)?;
    let solar = name != "SMA Sunny Boy Storage";
    let mut inputs = 0;
    for address in [30773, 30961] {
        inputs += usize::from(signed(link, address)?.is_some());
    }
    Ok(Values {
        serial: Some(serial),
        name: Some(name.into()),
        firmware: None,
        power: signed(link, 30775)?,
        today: if solar { counter(link, 30517, 30535)? } else { None },
        total: if solar { counter(link, 30513, 30529)? } else { None },
        voltage: unsigned(link, 30783)?.map(|v| v / 100.0),
        frequency: unsigned(link, 30803)?.map(|v| v / 100.0),
        temperature: signed(link, 30953)?.map(|v| v / 10.0),
        inputs,
        taken: signed(link, 30865)?,
        given: signed(link, 30867)?,
        taken_total: unsigned(link, 30581)?,
        given_total: unsigned(link, 30583)?,
        soc: unsigned(link, 30845)?,
        charge: unsigned(link, 31393)?,
        discharge: unsigned(link, 31395)?,
    })
}

impl Sma {
    fn values(&self) -> Result<Values> {
        let v = match &self.way {
            Way::Web(w) => w.values()?,
            Way::Modbus(link) => by_modbus(link).map_err(|e| match e {
                Error::Unreachable(_) => Error::Unreachable("no answer by Modbus: give the password of the inverter's web page, or ask the installer to turn on Modbus TCP".into()),
                e => e,
            })?,
        };
        match (&self.device_id, &v.serial) {
            (Some(expected), Some(serial)) if expected != serial => Err(Error::Invalid(format!("another inverter answers at this address ({serial}): scan the network again"))),
            _ => Ok(v),
        }
    }

    fn has(&self, v: &Values) -> Result<Has> {
        self.has.get_or(|| Ok(Has { solar: v.total.is_some(), meter: v.taken.is_some() || v.taken_total.is_some(), battery: v.soc.is_some() }))
    }
}

impl Has {
    fn states(self, v: &Values) -> Vec<(String, State)> {
        let mut out = vec![];
        let stored = v.charge.unwrap_or(0.0) - v.discharge.unwrap_or(0.0);
        let put = |s: &mut State, k: &str, v: Option<f64>, digits: i32| {
            if let Some(v) = v {
                s.insert(k.into(), json!(round(v, digits)));
            }
        };
        if self.solar {
            let mut s = State::new();
            // The panels give what leaves the inverter and what the battery takes.
            let power = v.power.unwrap_or(0.0) + if self.battery { stored } else { 0.0 };
            put(&mut s, "power", Some(power.max(0.0)), 0);
            put(&mut s, "energy_today", Some(v.today.unwrap_or(0.0) / 1000.0), 3);
            put(&mut s, "energy_total", v.total.map(|e| e / 1000.0), 3);
            put(&mut s, "voltage", v.voltage, 1);
            put(&mut s, "frequency", v.frequency, 2);
            put(&mut s, "temperature", v.temperature, 1);
            s.insert("panels".into(), json!(v.inputs));
            out.push(("inverter".to_string(), s));
        }
        if self.meter {
            let mut s = State::new();
            put(&mut s, "power", Some(v.taken.unwrap_or(0.0) - v.given.unwrap_or(0.0)), 0);
            put(&mut s, "energy_in", Some(v.taken_total.unwrap_or(0.0) / 1000.0), 3);
            put(&mut s, "energy_out", v.given_total.map(|e| e / 1000.0), 3);
            out.push(("meter".to_string(), s));
        }
        if self.battery {
            out.push(("battery".to_string(), battery_state(Some(v.soc.unwrap_or(0.0)), stored)));
        }
        out
    }
}

impl Driver for Sma {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = modbus::host_of(&config)?;
        let password = secret.as_ref().and_then(|s| s["password"].as_str()).filter(|p| !p.is_empty());
        Ok(Sma {
            way: match password {
                Some(p) => Way::Web(Web::new(&host_, p)),
                None => Way::Modbus(Link::new(&format!("{host_}:502"), 0, TIMEOUT_MS)),
            },
            device_id: config["device_id"].as_str().map(str::trim).filter(|d| !d.is_empty()).map(str::to_string),
            has: Kept::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let v = self.values()?;
        self.has.forget();
        let has = self.has(&v)?;
        let model = v.name.clone().unwrap_or_else(|| "SMA".into());
        let mut devices = vec![];
        if has.solar {
            devices.push(device("inverter", "solar.inverter", &["energy.power@1", "solar.inverter@1"], model.clone()));
        }
        if has.meter {
            devices.push(device("meter", "energy.meter", &["energy.power@1", "energy.meter@1"], "Compteur du réseau"));
        }
        if has.battery {
            devices.push(device("battery", "energy.battery", &["energy.battery@1", "energy.power@1"], "Batterie"));
        }
        if devices.is_empty() {
            return Err(Error::Unsupported("this SMA device tells neither a production, nor a meter, nor a battery".into()));
        }
        Ok(Described { model, firmware: v.firmware, identity: v.serial, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let v = self.values()?;
        Ok(self.has(&v)?.states(&v))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let h = host_.split(':').next().unwrap_or(host_);
        if let Ok((serial, name)) = who(&Link::new(&format!("{h}:502"), 0, 2_000)) {
            return Some(Found { model: name.into(), device_id: Some(serial), ..Found::default() });
        }
        web::is_there(h).then(|| Found { model: "SMA".into(), note: Some("mot de passe de la page web de l'onduleur".into()), ..Found::default() })
    }

    fn close(&self) {
        match &self.way {
            Way::Web(w) => w.logout(),
            Way::Modbus(link) => link.close(),
        }
    }
}

module!(Sma);
