//! Victron installations, through their GX device (Cerbo GX, Ekrano GX, Venus GX, Color Control GX)
//! and its Modbus TCP server, which is turned on in its settings (Services).
//!
//! The registers are those of Victron's « CCGX Modbus TCP register list ». Unit 100 is the whole
//! installation; each device behind (solar chargers, inverters, grid meter) has a unit of its
//! own, which depends on where it is plugged. The GX answers at once that a unit does not exist:
//! all are looked at once, and those found are kept.
//!
//! The devices found give the production one by one. Without any, the production is what the
//! installation says as a whole.

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use modbus::{Block, Link};
use solar::{Battery, Choice, Inverter, Level, Meter, Panel, Plant, Site};
use std::cell::RefCell;

const PORT: u16 = 502;
const TIMEOUT_MS: u32 = 5000;
/// The unit of the installation.
const SYSTEM: u8 = 100;
/// How long the list of the devices found stays good.
const SCAN_EVERY_S: i64 = 6 * 3600;

const SERIAL: (u16, u16) = (800, 6);
/// Panels on the output, on the grid side and on the generator (three phases each), what the
/// house uses, then the grid and the generator.
const AC: (u16, u16) = (808, 18);
const BATTERY: (u16, u16) = (840, 4);
const DC_PV: (u16, u16) = (850, 2);
/// The grid on 32 bits: recent versions only.
const GRID_WIDE: (u16, u16) = (908, 6);
const MIN_SOC: u16 = 2901;
const MODE: u16 = 2902;
/// The least charge that can be asked: at zero, an installation looks like one without the assistant.
const LEAST_SOC: f64 = 5.0;

const CHARGER: (u16, u16) = (771, 20);
const PV_INVERTER: (u16, u16) = (1027, 12);
const PV_INVERTER_TOTALS: (u16, u16) = (1046, 8);
const GRID_METER: (u16, u16) = (2616, 22);

const MODES: [(u16, &str); 3] = [(0, "Optimisé, avec BatteryLife"), (1, "Optimisé, sans BatteryLife"), (2, "Garder les batteries chargées")];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Charger,
    PvInverter,
    GridMeter,
}

impl Part {
    const ALL: [Part; 3] = [Part::Charger, Part::PvInverter, Part::GridMeter];

    /// A register only this kind of device has.
    fn mark(self) -> u16 {
        match self {
            Part::Charger => 776,
            Part::PvInverter => 1027,
            Part::GridMeter => 2616,
        }
    }

    fn letter(self) -> char {
        match self {
            Part::Charger => 'c',
            Part::PvInverter => 'i',
            Part::GridMeter => 'g',
        }
    }
}

fn u(b: &Block, address: u16, by: f64) -> Option<f64> {
    b.u16(address).filter(|v| *v != 0xffff).map(|v| f64::from(v) / by)
}

fn i(b: &Block, address: u16, by: f64) -> Option<f64> {
    b.i16(address).filter(|v| *v != i16::MAX).map(|v| f64::from(v) / by)
}

fn wide(b: &Block, address: u16) -> Option<f64> {
    b.u32(address).filter(|v| *v != u32::MAX).map(|v| f64::from(v) / 100.0)
}

/// The serial of a GX: its network address, twelve digits.
fn serial_of(b: &Block) -> Option<String> {
    b.text(SERIAL.0, SERIAL.1).filter(|s| s.len() == 12 && s.chars().all(|c| c.is_ascii_hexdigit()))
}

/// The devices behind the GX, each with its unit.
type Parts = Vec<(u8, Part)>;

pub struct Victron {
    site: Site,
    /// The devices found, with when they were.
    parts: RefCell<Option<(i64, Parts)>>,
}

fn scan(link: &Link) -> Result<Parts> {
    let mut found = vec![];
    for unit in (0..=247).filter(|u| *u != SYSTEM) {
        for part in Part::ALL {
            match link.probe(unit, part.mark(), 1)? {
                Ok(_) => {
                    found.push((unit, part));
                    break;
                }
                // The unit does not exist: no need to ask for the others.
                Err(10 | 11) => break,
                Err(_) => {}
            }
        }
    }
    Ok(found)
}

fn parts_text(parts: &[(u8, Part)]) -> String {
    parts.iter().map(|(u, p)| format!(" {}{u}", p.letter())).collect()
}

fn parts_read(text: &str) -> Parts {
    let one = |t: &str| {
        let part = Part::ALL.into_iter().find(|p| t.starts_with(p.letter()))?;
        Some((t[1..].parse().ok()?, part))
    };
    text.split(' ').skip(1).filter_map(one).collect()
}

impl Victron {
    fn link(&self) -> std::rc::Rc<Link> {
        self.site.link(PORT, 0, TIMEOUT_MS)
    }

    /// The devices behind the GX: looked for again a few times a day.
    fn parts(&self) -> Result<Parts> {
        let written = || {
            let text = String::from_utf8(host::store_get("parts")?).ok()?;
            Some((text.split(' ').next()?.parse().ok()?, parts_read(&text)))
        };
        let kept = self.parts.borrow().clone().or_else(written);
        match kept.filter(|(at, _)| (0..SCAN_EVERY_S).contains(&(host::now() - at))) {
            Some((at, parts)) => {
                *self.parts.borrow_mut() = Some((at, parts.clone()));
                Ok(parts)
            }
            None => self.look(),
        }
    }

    fn look(&self) -> Result<Parts> {
        let (now, found) = (host::now(), scan(&self.link())?);
        host::store_set("parts", Some(format!("{now}{}", parts_text(&found)).as_bytes()));
        *self.parts.borrow_mut() = Some((now, found.clone()));
        Ok(found)
    }

    fn serial(&self) -> Result<String> {
        let b = self.link().read(SYSTEM, SERIAL.0, SERIAL.1).map_err(solar::no_modbus)?;
        let serial = serial_of(&b).ok_or_else(|| Error::Unsupported("not a Victron GX device".into()))?;
        self.site.expect(&serial)?;
        Ok(serial)
    }

    fn charger(&self, link: &Link, unit: u8) -> Result<Option<Inverter>> {
        let Ok(b) = link.try_read(unit, CHARGER.0, CHARGER.1)? else { return Ok(None) };
        let power = u(&b, 789, 10.0);
        let panel = Panel {
            port: 1,
            volts: u(&b, 776, 100.0),
            amps: i(&b, 777, 10.0),
            watts: power,
            today: u(&b, 784, 10.0),
            total: u(&b, 790, 10.0),
            name: Some(format!("Panneaux du régulateur {unit}")),
        };
        Ok(Some(Inverter {
            key: format!("inverter:{unit}"),
            name: format!("Victron régulateur {unit}"),
            power: power.unwrap_or(0.0),
            today: panel.today,
            total: panel.total,
            panels: vec![panel],
            ..Inverter::default()
        }))
    }

    fn pv_inverter(&self, link: &Link, unit: u8) -> Result<Option<Inverter>> {
        let Ok(b) = link.try_read(unit, PV_INVERTER.0, PV_INVERTER.1)? else { return Ok(None) };
        let totals = link.try_read(unit, PV_INVERTER_TOTALS.0, PV_INVERTER_TOTALS.1)?.ok();
        let phases = [0, 4, 8];
        let sum = |values: Vec<Option<f64>>| values.into_iter().flatten().reduce(|a, b| a + b);
        let power = totals.as_ref().and_then(|t| t.i32(1052)).filter(|w| *w != i32::MAX).map(f64::from);
        let total = totals.as_ref().and_then(|t| sum([1046, 1048, 1050].map(|a| wide(t, a)).to_vec()));
        Ok(Some(Inverter {
            key: format!("inverter:{unit}"),
            name: format!("Victron onduleur solaire {unit}"),
            power: power.or_else(|| sum(phases.map(|p| u(&b, 1029 + p, 1.0)).to_vec())).unwrap_or(0.0),
            voltage: u(&b, 1027, 10.0),
            total: total.or_else(|| sum(phases.map(|p| u(&b, 1030 + p, 100.0)).to_vec())),
            ..Inverter::default()
        }))
    }

    fn plant(&self) -> Result<Plant> {
        let link = self.link();
        let parts = self.parts()?;
        let ac = link.read(SYSTEM, AC.0, AC.1)?;
        let mut plant = Plant::default();
        for (unit, part) in &parts {
            let found = match part {
                Part::Charger => self.charger(&link, *unit)?,
                Part::PvInverter => self.pv_inverter(&link, *unit)?,
                Part::GridMeter => None,
            };
            plant.inverters.extend(found);
        }
        if plant.inverters.is_empty() {
            let dc = link.try_read(SYSTEM, DC_PV.0, DC_PV.1)?.ok().and_then(|b| u(&b, DC_PV.0, 1.0)).unwrap_or(0.0);
            let power = dc + (808..=816).filter_map(|a| u(&ac, a, 1.0)).sum::<f64>();
            let today = self.site.days.count("inverter", power);
            plant.inverters.push(Inverter { key: "inverter".into(), name: "Victron production".into(), power, today: Some(today), ..Inverter::default() });
        }

        let grid = parts.iter().find(|(_, p)| *p == Part::GridMeter);
        let counters = match grid {
            Some((unit, _)) => link.try_read(*unit, GRID_METER.0, GRID_METER.1)?.ok(),
            None => None,
        };
        let phases = match link.try_read(SYSTEM, GRID_WIDE.0, GRID_WIDE.1)? {
            Ok(b) => [908, 910, 912].map(|a| b.i32(a).filter(|w| *w != i32::MAX).map(f64::from)),
            Err(_) => [820, 821, 822].map(|a| i(&ac, a, 1.0)),
        };
        // Without phases two and three, these stay at zero.
        let three = phases[1..].iter().any(|p| p.is_some_and(|w| w != 0.0));
        plant.meters.push(Meter {
            key: "meter".into(),
            name: "Victron réseau".into(),
            power: phases.iter().flatten().sum(),
            phases: if three { phases } else { [None; 3] },
            voltage: counters.as_ref().and_then(|b| u(b, 2616, 10.0)),
            energy_in: counters.as_ref().and_then(|b| wide(b, 2634)),
            energy_out: counters.as_ref().and_then(|b| wide(b, 2636)),
            load: false,
        });

        if let Ok(b) = link.try_read(SYSTEM, BATTERY.0, BATTERY.1)? {
            // No battery: no voltage either.
            if u(&b, 840, 10.0).is_some_and(|v| v > 0.0) {
                let power = i(&b, 842, 1.0).unwrap_or(0.0);
                plant.batteries.push(Battery { key: "battery".into(), name: "Victron batterie".into(), soc: u(&b, 843, 1.0), power, capacity: None });
            }
        }
        // Zero where the storage assistant is not set: nothing to choose.
        if let Ok(b) = link.try_read(SYSTEM, MIN_SOC, 2)? {
            if let (Some(soc), Some(mode)) = (u(&b, MIN_SOC, 10.0).filter(|s| *s > 0.0), b.u16(MODE)) {
                let name = MODES.iter().find(|(c, _)| *c == mode).map_or("Commande externe", |(_, n)| n);
                plant.choices.push(Choice {
                    key: "battery/mode".into(),
                    name: "Mode de la batterie".into(),
                    value: name.into(),
                    options: MODES.iter().map(|(_, n)| (*n).to_string()).collect(),
                });
                plant.levels.push(Level {
                    key: "battery/reserve".into(),
                    name: "Charge minimale de la batterie".into(),
                    value: soc,
                    min: LEAST_SOC,
                    max: 100.0,
                    step: 5.0,
                    unit: "%".into(),
                });
            }
        }
        Ok(plant)
    }
}

impl Driver for Victron {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Victron { site: Site::new(&config)?, parts: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let serial = self.serial()?;
        self.look()?;
        Ok(Described { model: "Victron GX".into(), firmware: None, devices: self.plant()?.devices(), identity: Some(serial) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.plant()?.states(&self.site.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference, trait_name, action) {
            ("battery/mode", "generic.select", "set") => self.link().write(SYSTEM, MODE, &[solar::wanted_choice(params, &MODES)?]),
            ("battery/reserve", "generic.number", "set") => self.link().write(SYSTEM, MIN_SOC, &[(solar::wanted_level(params, LEAST_SOC, 100.0)? * 10.0).round() as u16]),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let link = self.link();
        let hex = |(at, count): (u16, u16)| link.try_read(SYSTEM, at, count).map_or_else(|e| modbus::message(&e), |r| r.map_or_else(|c| format!("exception {c}"), |b| b.hex()));
        Ok(json!({
            "devices": self.parts()?.iter().map(|(u, p)| format!("{p:?} {u}")).collect::<Vec<_>>(),
            "ac": hex(AC),
            "battery": hex(BATTERY),
            "dc": hex(DC_PV),
            "storage": hex((MIN_SOC, 2)),
        }))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let link = Link::new(&format!("{host_}:{PORT}"), 0, 2500);
        let regs = link.probe(SYSTEM, SERIAL.0, SERIAL.1).ok()?.ok()?;
        let serial = serial_of(&Block { start: SERIAL.0, regs })?;
        Some(Found { model: "Victron GX".into(), device_id: Some(serial), ..Found::default() })
    }
}

module!(Victron);

#[cfg(test)]
mod tests;
