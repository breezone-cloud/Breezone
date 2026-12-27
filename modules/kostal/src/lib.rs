//! Kostal inverters (Plenticore, Piko IQ) over Modbus TCP, which is turned on in their web page
//! (Settings, Modbus/SunSpec): port 1502, unit 71.
//!
//! The registers are those of Kostal's « Interface description MODBUS (TCP) & SunSpec »: holding
//! ones, floats with their low word first unless the inverter is set otherwise (register 5).
//! The meter is the Kostal Smart Energy Meter, or the one the battery came with.
//!
//! The energy counters of the meter are only in the SunSpec part, where their word order is not
//! sure: Breezone counts from the power.
//!
//! Kostal counts the power of the battery positive when it gives: turned round here.

use breezone_module_sdk::{json, module, Described, Driver, Error, Found, Result, State, Value};
use modbus::{Block, Link};
use solar::{Battery, Inverter, Meter, Panel, Plant, Site};

const PORT: u16 = 1502;
const UNIT: u8 = 71;
const TIMEOUT_MS: u32 = 5000;

const ORDER: u16 = 5;
const SERIAL: (u16, u16) = (14, 8);
const STRINGS: u16 = 34;
const NAME: (u16, u16) = (768, 32);
const CLASS: (u16, u16) = (800, 32);
const RUNNING: (u16, u16) = (98, 76);
/// The battery, then the meter.
const METERED: (u16, u16) = (200, 54);
/// Amps, watts and volts of the three inputs.
const INPUTS: (u16, u16) = (258, 30);
const YIELD: (u16, u16) = (320, 4);
const BATTERY_POWER: u16 = 582;
const CAPACITY: u16 = 1068;

struct Regs {
    b: Block,
    /// Floats with their high word first.
    straight: bool,
}

impl Regs {
    fn f(&self, address: u16) -> Option<f64> {
        if self.straight {
            self.b.u32(address).map(f32::from_bits).filter(|v| v.is_finite() && v.abs() < 1e30).map(f64::from)
        } else {
            self.b.f32_low(address)
        }
    }
}

struct Reader<'a> {
    link: &'a Link,
    unit: u8,
    straight: bool,
}

impl Reader<'_> {
    fn read(&self, (at, count): (u16, u16)) -> Result<Regs> {
        Ok(Regs { b: self.link.read(self.unit, at, count)?, straight: self.straight })
    }

    fn may(&self, (at, count): (u16, u16)) -> Result<Option<Regs>> {
        Ok(self.link.try_read(self.unit, at, count)?.ok().map(|b| Regs { b, straight: self.straight }))
    }
}

/// The name and the serial number, when it is an inverter of Kostal.
fn identity(link: &Link, unit: u8) -> Result<Option<(String, String)>> {
    let Ok(b) = link.try_read(unit, NAME.0, NAME.1)? else { return Ok(None) };
    let Some(name) = b.text(NAME.0, NAME.1).filter(|n| n.to_ascii_uppercase().contains("PLENTICORE") || n.to_ascii_uppercase().contains("PIKO")) else {
        return Ok(None);
    };
    let class = link.try_read(unit, CLASS.0, CLASS.1)?.ok().and_then(|b| b.text(CLASS.0, CLASS.1)).unwrap_or_default();
    let serial = link.try_read(unit, SERIAL.0, SERIAL.1)?.ok().and_then(|b| b.text(SERIAL.0, SERIAL.1)).unwrap_or_default();
    Ok(Some((format!("{name} {class}").trim().to_string(), serial)))
}

pub struct Kostal {
    site: Site,
    about: modbus::Kept<(String, String)>,
}

impl Kostal {
    fn link(&self) -> std::rc::Rc<Link> {
        self.site.link(PORT, 0, TIMEOUT_MS)
    }

    fn unit(&self) -> u8 {
        self.site.units.first().copied().unwrap_or(UNIT)
    }

    fn about(&self) -> Result<(String, String)> {
        self.about.get_or(|| {
            let found = identity(&self.link(), self.unit()).map_err(solar::no_modbus)?.ok_or_else(|| Error::Unsupported("not a Plenticore or Piko IQ inverter".into()))?;
            self.site.expect(&found.1)?;
            Ok(found)
        })
    }

    fn plant(&self) -> Result<Plant> {
        let (model, _) = self.about()?;
        let link = self.link();
        let mut r = Reader { link: &link, unit: self.unit(), straight: false };
        r.straight = r.may((ORDER, 1))?.and_then(|r| r.b.u16(ORDER)) == Some(1);
        let running = r.read(RUNNING)?;
        let metered = r.read(METERED)?;
        let inputs = r.read(INPUTS)?;
        let counted = r.read(YIELD)?;
        let kwh = |at: u16| counted.f(at).map(|wh| wh / 1000.0);
        let mut plant = Plant::default();

        // The third input takes the battery, on those that have one.
        let strings = r.may((STRINGS, 1))?.and_then(|r| r.b.u16(STRINGS)).filter(|n| (1..=3).contains(n)).unwrap_or(2);
        let panels = (0..strings).map(|n| Panel {
            port: n + 1,
            amps: inputs.f(258 + 10 * n).map(|a| a.max(0.0)),
            watts: inputs.f(260 + 10 * n),
            volts: inputs.f(266 + 10 * n),
            ..Panel::default()
        });
        plant.inverters.push(Inverter {
            key: "inverter".into(),
            name: format!("Kostal {model}"),
            power: running.f(100).unwrap_or(0.0),
            voltage: running.f(158),
            frequency: running.f(152),
            temperature: running.f(98).filter(|t| *t != 0.0),
            today: kwh(322),
            total: kwh(320),
            panels: panels.collect(),
        });

        let volts = metered.f(230).filter(|v| *v > 0.0);
        if volts.is_some() {
            let phases = [224, 234, 244].map(|a| metered.f(a));
            plant.meters.push(Meter { key: "meter".into(), name: "Kostal réseau".into(), power: metered.f(252).unwrap_or(0.0), phases, voltage: volts, ..Meter::default() });
        }

        if metered.f(216).is_some_and(|v| v > 1.0) {
            let given = r.may((BATTERY_POWER, 1))?.and_then(|r| r.b.i16(BATTERY_POWER)).map(f64::from);
            plant.batteries.push(Battery {
                key: "battery".into(),
                name: "Kostal batterie".into(),
                soc: metered.f(210),
                power: -given.or_else(|| Some(metered.f(200)? * metered.f(216)?)).unwrap_or(0.0),
                capacity: r.may((CAPACITY, 2))?.and_then(|r| r.f(CAPACITY)).map(|wh| wh / 1000.0),
            });
        }
        Ok(plant)
    }
}

impl Driver for Kostal {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Kostal { site: Site::new(&config)?, about: modbus::Kept::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.about.forget();
        let (model, serial) = self.about()?;
        Ok(Described { model: format!("Kostal {model}"), firmware: None, devices: self.plant()?.devices(), identity: Some(serial).filter(|s| !s.is_empty()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.plant()?.states(&self.site.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn diagnostic(&self) -> Result<Value> {
        let link = self.link();
        let hex =
            |(at, count): (u16, u16)| link.try_read(self.unit(), at, count).map_or_else(|e| modbus::message(&e), |r| r.map_or_else(|c| format!("exception {c}"), |b| b.hex()));
        Ok(json!({
            "order": hex((ORDER, 1)),
            "running": hex(RUNNING),
            "metered": hex(METERED),
            "inputs": hex(INPUTS),
            "battery": hex((BATTERY_POWER, 1)),
        }))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let link = Link::new(&format!("{host_}:{PORT}"), 0, 2500);
        link.probe(UNIT, NAME.0, 1).ok()?.ok()?;
        let (model, serial) = identity(&link, UNIT).ok()??;
        Some(Found { model: format!("Kostal {model}"), device_id: Some(serial).filter(|s| !s.is_empty()), ..Found::default() })
    }
}

module!(Kostal);

#[cfg(test)]
mod tests;
