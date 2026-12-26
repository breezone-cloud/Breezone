//! Any device that speaks Modbus TCP, or one on RS-485 behind a gateway: the registers the user
//! lists, or those of a known meter. One value a line (or between `;`), its parts between commas:
//!
//!   name, address, then in any order: type, factor, unit, `min..max`, `swap`, `write`
//!   Température ballon, 100, int16, 0.1, °C
//!   Consigne, h210, uint16, 0.1, °C, 5..30, write
//!   Pompe, c12, write
//!
//! The address says where: `h` holding register (when nothing is said), `i` input register, `c`
//! coil, `d` discrete input; `h40.3` is a bit of a register.

mod line;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, json, module, Described, DeviceInfo, Driver, Error, Result, State, Value};
use line::{Kind, Line, Place};
use modbus::{round, Block, Link, Registers};

const TIMEOUT_MS: u32 = 4_000;
const PORT: u16 = 502;

/// An Eastron meter: floats in input registers. The power of each phase, when three.
struct Meter {
    name: &'static str,
    power: u16,
    phases: &'static [u16],
}

static METERS: [(&str, Meter); 2] =
    [("sdm120", Meter { name: "Eastron SDM120", power: 0x0c, phases: &[] }), ("sdm630", Meter { name: "Eastron SDM630", power: 0x34, phases: &[0x0c, 0x0e, 0x10] })];

pub struct Modbus {
    link: Link,
    unit: u8,
    meter: Option<&'static Meter>,
    lines: Vec<Line>,
}

fn float(b: &Block, address: u16) -> Option<f64> {
    b.u32(address).map(f32::from_bits).filter(|f| f.is_finite()).map(f64::from)
}

impl Modbus {
    fn registers(&self, kind: Registers, address: u16, count: u16) -> Result<Block> {
        self.link.try_read_of(kind, self.unit, address, count)?.map_err(modbus::exception)
    }

    fn meter_state(&self, m: &Meter) -> Result<State> {
        let mut s = State::new();
        let live = self.registers(Registers::Input, 0, 0x36)?;
        s.insert("power".into(), json!(round(float(&live, m.power).unwrap_or(0.0), 1)));
        for (k, address) in ["power_a", "power_b", "power_c"].iter().zip(m.phases) {
            s.insert((*k).into(), json!(round(float(&live, *address).unwrap_or(0.0), 1)));
        }
        if let Some(v) = float(&live, 0) {
            s.insert("voltage".into(), json!(round(v, 1)));
        }
        let energies = self.registers(Registers::Input, 0x48, 4)?;
        s.insert("energy_in".into(), json!(round(float(&energies, 0x48).unwrap_or(0.0), 3)));
        s.insert("energy_out".into(), json!(round(float(&energies, 0x4a).unwrap_or(0.0), 3)));
        Ok(s)
    }

    /// The value of a line, its factor applied; 0 or 1 for a bit.
    fn value(&self, l: &Line) -> Result<f64> {
        let named = |e: Error| match e {
            Error::Invalid(m) => Error::Invalid(format!("« {} »: {m}", l.name)),
            e => e,
        };
        let raw = match l.place {
            Place::Coil => f64::from(u8::from(self.link.bit(self.unit, false, l.address).map_err(named)?)),
            Place::Discrete => f64::from(u8::from(self.link.bit(self.unit, true, l.address).map_err(named)?)),
            Place::Holding | Place::Input => {
                let kind = if l.place == Place::Input { Registers::Input } else { Registers::Holding };
                l.decode(&self.registers(kind, l.address, l.format.words()).map_err(named)?.regs)
            }
        };
        Ok(round(raw * l.factor, 4))
    }
}

fn info(l: &Line) -> DeviceInfo {
    let (kind, traits): (&str, &[&str]) = match l.kind() {
        Kind::Switch => ("other", &["generic.switch@1"]),
        Kind::Number => ("generic.number", &["generic.number@1"]),
        Kind::Power => ("energy.meter", &["energy.power@1"]),
        Kind::Sensor | Kind::Bit => ("sensor", &["generic.sensor@1"]),
    };
    device(l.reference(), kind, traits, l.name.clone())
}

fn state(l: &Line, v: f64) -> State {
    let mut s = State::new();
    match l.kind() {
        Kind::Switch => {
            s.insert("on".into(), json!(v != 0.0));
        }
        Kind::Bit => {
            s.insert("code".into(), json!(if v != 0.0 { "yes" } else { "no" }));
        }
        Kind::Power => {
            s.insert("power".into(), json!(if l.unit.as_deref() == Some("kW") { round(v * 1000.0, 1) } else { v }));
        }
        Kind::Sensor | Kind::Number => {
            s.insert("value".into(), json!(v));
            if let Some(u) = &l.unit {
                s.insert("unit".into(), json!(u));
            }
            if l.kind() == Kind::Number {
                let (min, max) = l.range();
                s.insert("min".into(), json!(min));
                s.insert("max".into(), json!(max));
                s.insert("step".into(), json!(l.factor.abs()));
            }
        }
    }
    s
}

impl Driver for Modbus {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = modbus::host_of(&config)?;
        let port = modbus::port_of(&config)?.unwrap_or(PORT);
        let meter = METERS.iter().find(|(id, _)| config["model"] == json!(id)).map(|(_, m)| m);
        let lines = line::parse(config["registers"].as_str().unwrap_or_default())?;
        if meter.is_none() && lines.is_empty() {
            return Err(Error::Invalid("list at least one register, or choose a meter".into()));
        }
        Ok(Modbus { link: Link::new(&format!("{host_}:{port}"), 0, TIMEOUT_MS), unit: modbus::units_of(&config)?.first().copied().unwrap_or(1), meter, lines })
    }

    fn describe(&self) -> Result<Described> {
        let mut devices = vec![];
        if let Some(m) = self.meter {
            self.meter_state(m)?;
            devices.push(device("meter", "energy.meter", &["energy.power@1", "energy.meter@1"], m.name));
        }
        // A register the device refuses is told at once, with its name.
        for l in &self.lines {
            self.value(l)?;
            devices.push(info(l));
        }
        Ok(Described { model: self.meter.map_or("Modbus TCP", |m| m.name).into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = vec![];
        if let Some(m) = self.meter {
            out.push(("meter".to_string(), self.meter_state(m)?));
        }
        for l in &self.lines {
            out.push((l.reference(), state(l, self.value(l)?)));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let unsupported = || Error::Unsupported(format!("{reference}: {trait_name}.{action}"));
        let l = self.lines.iter().find(|l| l.write && l.reference() == reference).ok_or_else(unsupported)?;
        let wanted = match (l.kind(), trait_name, action) {
            (Kind::Switch, "generic.switch", "set") => f64::from(u8::from(params.get("on").and_then(Value::as_bool).ok_or_else(unsupported)?)),
            (Kind::Number, "generic.number", "set") => {
                let (min, max) = l.range();
                let v = params.get("value").and_then(Value::as_f64).filter(|v| (min..=max).contains(v)).ok_or_else(|| Error::Invalid(format!("from {min} to {max}")))?;
                v / l.factor
            }
            _ => return Err(unsupported()),
        };
        if l.place == Place::Coil {
            return self.link.write_coil(self.unit, l.address, wanted != 0.0);
        }
        let words = match l.bit {
            // The other bits of the register stay as they are.
            Some(bit) => {
                let now = self.registers(Registers::Holding, l.address, 1)?.regs[0];
                vec![if wanted == 0.0 { now & !(1 << bit) } else { now | 1 << bit }]
            }
            None => l.encode(wanted),
        };
        self.link.write(self.unit, l.address, &words)
    }

    fn diagnostic(&self) -> Result<Value> {
        Ok(json!(self.lines.iter().map(|l| json!({"register": l.reference(), "value": self.value(l).ok()})).collect::<Vec<_>>()))
    }

    fn close(&self) {
        self.link.close();
    }
}

module!(Modbus);
