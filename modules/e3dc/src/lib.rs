//! E3/DC home power stations (S10, S20) over Modbus TCP, in their « E3/DC » mode, turned on on
//! the screen of the station.
//!
//! The registers are those of E3/DC's « Modbus/TCP interface », simple mode: holding ones,
//! numbered from 40001 in the document, 32-bit values low word first. The first one always
//! holds 0xE3DC. There is no counter of energy: the day's production is counted here from the
//! power, and Breezone does the same for the grid.

use breezone_module_sdk::{json, module, Described, Driver, Error, Found, Result, State, Value};
use modbus::{Block, Link};
use solar::{Battery, Inverter, Meter, Panel, Plant, Site};

const PORT: u16 = 502;
const TIMEOUT_MS: u32 = 5000;
const MAGIC: u16 = 0xe3dc;
/// From 40001: the magic number, then the maker, the model, the serial number, the firmware.
const ABOUT: (u16, u16) = (0, 67);
/// From 40068.
const VALUES: (u16, u16) = (67, 37);

/// The place of a register the document numbers from 40001.
const fn at(number: u16) -> u16 {
    number - 40001
}

fn watts(b: &Block, number: u16) -> f64 {
    b.u32_low(at(number)).map_or(0.0, |v| f64::from(v as i32))
}

struct About {
    model: String,
    serial: String,
    firmware: Option<String>,
}

fn about_of(b: &Block) -> Option<About> {
    b.u16(at(40001)).filter(|v| *v == MAGIC)?;
    Some(About { model: b.text(at(40020), 16).unwrap_or_else(|| "E3/DC".into()), serial: b.text(at(40036), 16).unwrap_or_default(), firmware: b.text(at(40052), 16) })
}

pub struct E3dc {
    site: Site,
}

impl E3dc {
    fn link(&self) -> std::rc::Rc<Link> {
        self.site.link(PORT, 0, TIMEOUT_MS)
    }

    fn unit(&self) -> u8 {
        self.site.units.first().copied().unwrap_or(1)
    }

    fn plant(&self) -> Result<Plant> {
        let b = self.link().read(self.unit(), VALUES.0, VALUES.1).map_err(solar::no_modbus)?;
        let power = watts(&b, 40068);
        let mut plant = Plant::default();
        let panels = (0..3u16)
            .map(|n| Panel {
                port: n + 1,
                volts: b.u16(at(40096) + n).map(f64::from),
                amps: b.u16(at(40099) + n).map(|a| f64::from(a) / 100.0),
                watts: b.u16(at(40102) + n).map(f64::from),
                ..Panel::default()
            })
            .collect();
        let today = self.site.days.count("inverter", power);
        plant.inverters.push(Inverter { key: "inverter".into(), name: "E3/DC production".into(), power, today: Some(today), panels, ..Inverter::default() });
        // Another inverter in the house, measured by a meter of the station; negative when it gives.
        let other = watts(&b, 40076).abs();
        if other > 0.0 || self.site.days.known("inverter:2") {
            let today = self.site.days.count("inverter:2", other);
            plant.inverters.push(Inverter { key: "inverter:2".into(), name: "E3/DC production externe".into(), power: other, today: Some(today), ..Inverter::default() });
        }
        plant.meters.push(Meter { key: "meter".into(), name: "E3/DC réseau".into(), power: watts(&b, 40074), ..Meter::default() });
        plant.batteries.push(Battery { key: "battery".into(), name: "E3/DC batterie".into(), soc: b.u16(at(40083)).map(f64::from), power: watts(&b, 40070), capacity: None });
        Ok(plant)
    }
}

impl Driver for E3dc {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(E3dc { site: Site::new(&config)? })
    }

    fn describe(&self) -> Result<Described> {
        let b = self.link().read(self.unit(), ABOUT.0, ABOUT.1).map_err(solar::no_modbus)?;
        let about = about_of(&b).ok_or_else(|| Error::Unsupported("not an E3/DC station, or its Modbus is in the SunSpec mode: choose the E3/DC protocol on its screen".into()))?;
        self.site.expect(&about.serial)?;
        let model = if about.model.starts_with("E3") { about.model } else { format!("E3/DC {}", about.model) };
        Ok(Described { model, firmware: about.firmware, devices: self.plant()?.devices(), identity: Some(about.serial).filter(|s| !s.is_empty()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.plant()?.states(&self.site.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn diagnostic(&self) -> Result<Value> {
        let b = self.link().try_read(self.unit(), VALUES.0, VALUES.1)?;
        Ok(json!({ "values": b.map_or_else(|c| format!("exception {c}"), |b| b.hex()) }))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let link = Link::new(&format!("{host_}:{PORT}"), 0, 2500);
        let regs = link.probe(1, ABOUT.0, ABOUT.1).ok()?.ok()?;
        let about = about_of(&Block { start: ABOUT.0, regs })?;
        Some(Found { model: format!("E3/DC {}", about.model), device_id: Some(about.serial).filter(|s| !s.is_empty()), ..Found::default() })
    }
}

module!(E3dc);

#[cfg(test)]
mod tests;
