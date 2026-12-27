//! Sigenergy installations (SigenStor and the inverters sold alone) over Modbus TCP, which the
//! installer turns on in the mySigen application.
//!
//! The registers are those of Sigenergy's « Modbus Protocol »: input ones, high word first. Unit
//! 247 is the whole installation, each inverter has its own (1 for the first). Powers are in
//! thousandths of kW, that is in W.

use breezone_module_sdk::{json, module, Described, Driver, Error, Found, Result, State, Value};
use modbus::{Block, Link, Registers};
use solar::{Battery, Inverter, Meter, Panel, Plant, Site};

const PORT: u16 = 502;
const TIMEOUT_MS: u32 = 6000;
const PLANT: u8 = 247;

/// Model (15 registers), serial number (10).
const IDENTITY: (u16, u16) = (30500, 25);
const GRID: (u16, u16) = (30005, 10);
const POWERS: (u16, u16) = (30035, 4);
const PHASES: (u16, u16) = (30052, 6);
const CAPACITY: u16 = 30083;
const PV_TOTAL: u16 = 30088;
const IMPORTED: (u16, u16) = (30216, 8);
const PV_TODAY: u16 = 30272;
const OUTPUT: (u16, u16) = (31002, 15);
const STRINGS: (u16, u16) = (31025, 10);
const MORE_STRINGS: u16 = 31042;
const MAX_STRINGS: u16 = 16;

fn watts(b: &Block, address: u16) -> Option<f64> {
    b.i32(address).filter(|v| !matches!(*v, i32::MAX | -1)).map(f64::from)
}

fn u(b: &Block, address: u16, by: f64) -> Option<f64> {
    b.u16(address).filter(|v| *v != 0xffff).map(|v| f64::from(v) / by)
}

fn u32_of(b: &Block, address: u16) -> Option<f64> {
    b.u32(address).filter(|v| *v != u32::MAX).map(|v| f64::from(v) / 100.0)
}

fn u64_of(b: &Block, address: u16) -> Option<f64> {
    b.u64(address).filter(|v| *v != u64::MAX).map(|v| v as f64 / 100.0)
}

pub struct Sigenergy {
    site: Site,
}

fn identity(link: &Link, unit: u8) -> Result<Option<(String, String)>> {
    let Ok(b) = link.try_read_of(Registers::Input, unit, IDENTITY.0, IDENTITY.1)? else { return Ok(None) };
    let model = b.text(IDENTITY.0, 15).filter(|m| m.to_ascii_lowercase().contains("sig"));
    Ok(model.map(|m| (m, b.text(IDENTITY.0 + 15, 10).unwrap_or_default())))
}

fn branded(model: &str) -> String {
    if model.to_ascii_lowercase().starts_with("sigen") {
        model.to_string()
    } else {
        format!("Sigenergy {model}")
    }
}

impl Sigenergy {
    fn link(&self) -> std::rc::Rc<Link> {
        self.site.link(PORT, 0, TIMEOUT_MS)
    }

    fn units(&self) -> &[u8] {
        if self.site.units.is_empty() {
            &[1]
        } else {
            &self.site.units
        }
    }

    fn identity(&self) -> Result<(String, String)> {
        let unit = self.units()[0];
        let (model, serial) = identity(&self.link(), unit).map_err(solar::no_modbus)?.ok_or_else(|| Error::Unsupported(format!("unit {unit} is not a Sigenergy inverter")))?;
        self.site.expect(&serial)?;
        Ok((model, serial))
    }

    /// The inputs of an inverter that are wired.
    fn panels(link: &Link, unit: u8) -> Result<Vec<Panel>> {
        let Ok(b) = link.try_read_of(Registers::Input, unit, STRINGS.0, STRINGS.1)? else { return Ok(vec![]) };
        let count = b.u16(STRINGS.0).unwrap_or(0).min(MAX_STRINGS);
        // The inputs after the fourth are further, on the models that have them.
        let more = if count > 4 { link.try_read_of(Registers::Input, unit, MORE_STRINGS, 2 * (count - 4))?.ok() } else { None };
        let place = |port: u16| if port <= 4 { Some((&b, STRINGS.0 + 2 * port)) } else { Some((more.as_ref()?, MORE_STRINGS + 2 * (port - 5))) };
        Ok((1..=count)
            .filter_map(|port| {
                let (b, at) = place(port)?;
                Some(Panel { port, volts: b.i16(at).map(|v| f64::from(v) / 10.0), amps: b.i16(at + 1).map(|v| f64::from(v) / 100.0), ..Panel::default() })
            })
            .collect())
    }

    fn plant(&self) -> Result<Plant> {
        let link = self.link();
        let plant_of = |at: u16, count: u16| link.try_read_of(Registers::Input, PLANT, at, count).map(std::result::Result::ok);
        let grid = link.try_read_of(Registers::Input, PLANT, GRID.0, GRID.1)?.map_err(modbus::exception)?;
        let powers = link.try_read_of(Registers::Input, PLANT, POWERS.0, POWERS.1)?.map_err(modbus::exception)?;
        let mut plant = Plant::default();

        for (index, unit) in self.units().iter().enumerate() {
            let own = link.try_read_of(Registers::Input, *unit, OUTPUT.0, OUTPUT.1)?.ok();
            let mut inverter = Inverter {
                key: if index == 0 { "inverter".into() } else { format!("inverter:{unit}") },
                name: identity(&link, *unit)?.map_or_else(|| format!("Sigenergy {unit}"), |(m, _)| branded(&m)),
                frequency: own.as_ref().and_then(|b| u(b, 31002, 100.0)),
                temperature: own.as_ref().and_then(|b| b.i16(31003)).filter(|t| *t != i16::MAX).map(|t| f64::from(t) / 10.0),
                voltage: own.as_ref().and_then(|b| u32_of(b, 31011)),
                panels: Self::panels(&link, *unit)?,
                ..Inverter::default()
            };
            if self.units().len() == 1 {
                // The installation counts what its panels give.
                inverter.power = watts(&powers, POWERS.0).unwrap_or(0.0);
                inverter.today = plant_of(PV_TODAY, 2)?.and_then(|b| u32_of(&b, PV_TODAY));
                inverter.total = plant_of(PV_TOTAL, 4)?.and_then(|b| u64_of(&b, PV_TOTAL));
            } else {
                let power = inverter.panels.iter().filter_map(|p| Some(p.volts? * p.amps?)).sum();
                inverter.power = power;
                inverter.today = Some(self.site.days.count(&inverter.key, power));
            }
            plant.inverters.push(inverter);
        }

        let phases = plant_of(PHASES.0, PHASES.1)?.map_or([None; 3], |b| [30052, 30054, 30056].map(|a| watts(&b, a)));
        let counters = plant_of(IMPORTED.0, IMPORTED.1)?;
        plant.meters.push(Meter {
            key: "meter".into(),
            name: "Sigenergy réseau".into(),
            power: watts(&grid, GRID.0).unwrap_or(0.0),
            phases: if phases[1].is_some_and(|w| w != 0.0) { phases } else { [None; 3] },
            energy_in: counters.as_ref().and_then(|b| u64_of(b, 30216)),
            energy_out: counters.as_ref().and_then(|b| u64_of(b, 30220)),
            ..Meter::default()
        });

        let capacity = plant_of(CAPACITY, 2)?.and_then(|b| u32_of(&b, CAPACITY)).filter(|c| *c > 0.0);
        if capacity.is_some() {
            plant.batteries.push(Battery {
                key: "battery".into(),
                name: "Sigenergy batterie".into(),
                soc: u(&grid, 30014, 10.0),
                power: watts(&powers, POWERS.0 + 2).unwrap_or(0.0),
                capacity,
            });
        }
        Ok(plant)
    }
}

impl Driver for Sigenergy {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Sigenergy { site: Site::new(&config)? })
    }

    fn describe(&self) -> Result<Described> {
        let (model, serial) = self.identity()?;
        Ok(Described { model: branded(&model), firmware: None, devices: self.plant()?.devices(), identity: Some(serial).filter(|s| !s.is_empty()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.plant()?.states(&self.site.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn diagnostic(&self) -> Result<Value> {
        let link = self.link();
        let hex = |unit: u8, (at, count): (u16, u16)| {
            link.try_read_of(Registers::Input, unit, at, count).map_or_else(|e| modbus::message(&e), |r| r.map_or_else(|c| format!("exception {c}"), |b| b.hex()))
        };
        Ok(json!({
            "grid": hex(PLANT, GRID),
            "powers": hex(PLANT, POWERS),
            "capacity": hex(PLANT, (CAPACITY, 2)),
            "output": hex(self.units()[0], OUTPUT),
            "strings": hex(self.units()[0], STRINGS),
        }))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let link = Link::new(&format!("{host_}:{PORT}"), 0, 2500);
        link.connect().ok()?;
        let _ = link.probe(1, IDENTITY.0, 1).ok()?;
        let (model, serial) = identity(&link, 1).ok()??;
        Some(Found { model: branded(&model), device_id: Some(serial).filter(|s| !s.is_empty()), ..Found::default() })
    }
}

module!(Sigenergy);

#[cfg(test)]
mod tests;
