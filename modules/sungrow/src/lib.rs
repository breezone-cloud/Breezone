//! Sungrow inverters over Modbus TCP, by their LAN port or by a WiNet-S module: the hybrid ones
//! (SH, MG) with their battery, and the string ones (SG).
//!
//! The registers are those of Sungrow's « Communication Protocol of Residential Hybrid Inverter »
//! and « of PV Grid-Connected String Inverters ». The document counts them from 1: [`Reader`]
//! takes its numbers as they are written. 32-bit values have their low word first.
//!
//! A register the inverter does not have is either refused or full of ones.

use breezone_module_sdk::{json, module, Described, Driver, Error, Found, Result, State, Value};
use modbus::{Block, Link, Registers};
use solar::{Battery, Inverter, Level, Meter, Panel, Plant, Site};

const PORT: u16 = 502;
const SETTLE_MS: u32 = 300;
const TIMEOUT_MS: u32 = 6000;

const MIN_SOC: u16 = 13059;

/// The models, by the code in register 5000.
#[rustfmt::skip]
const MODELS: &[(u16, &str)] = &[
    (0x0026, "SG10KTL"), (0x0027, "SG30KTL"), (0x0028, "SG15KTL"), (0x0029, "SG12KTL"), (0x002a, "SG20KTL"), (0x002c, "SG30KU"),
    (0x002d, "SG36KTL"), (0x002e, "SG36KU"), (0x002f, "SG40KTL"), (0x0070, "SG30KTL-M-V31"), (0x0072, "SG34KJ"), (0x0074, "SG36KTL-M"),
    (0x010f, "SG60KTL"), (0x0116, "SG50KTL"), (0x011b, "SG50KTL-M"), (0x0131, "SG60KTL-M"), (0x0132, "SG60KU-M"), (0x0134, "SG33KTL-M"),
    (0x0135, "SG40KTL-M"), (0x0136, "SG60KU"), (0x0137, "SG49K5J"), (0x0138, "SG80KTL"), (0x0139, "SG80KTL-M"), (0x013b, "SG125HV"),
    (0x013c, "SG12KTL-M"), (0x013d, "SG33K3J"), (0x013e, "SG10KTL-M"), (0x013f, "SG8KTL-M"), (0x0141, "SG30KTL-M"), (0x0142, "SG15KTL-M"),
    (0x0143, "SG20KTL-M"), (0x0147, "SG5KTL-MT"), (0x0148, "SG6KTL-MT"), (0x0149, "SG17KTL-M"), (0x014c, "SG111HV"), (0x0d03, "SH5K-V13"),
    (0x0d06, "SH3K6"), (0x0d07, "SH4K6"), (0x0d09, "SH5K-20"), (0x0d0a, "SH3K6-30"), (0x0d0b, "SH4K6-30"), (0x0d0c, "SH5K-30"),
    (0x0d0d, "SH3.6RS"), (0x0d0f, "SH5.0RS"), (0x0d10, "SH6.0RS"), (0x0d17, "SH3.0RS"), (0x0d18, "SH4.0RS"), (0x0d1a, "SH8.0RS"),
    (0x0d1b, "SH10RS"), (0x0d27, "MG5RL"), (0x0d28, "MG6RL"), (0x0d29, "MG8RL"), (0x0d2a, "MG10RL"), (0x0d2b, "SH5RL"),
    (0x0d2c, "SH6RL"), (0x0d2d, "SH8RL"), (0x0d2e, "SH10RL"), (0x0d2f, "MG12RL"), (0x0d31, "MG7.5RL"), (0x0d41, "SH3RL"),
    (0x0d42, "SH3.6RL"), (0x0d43, "SH4RL"), (0x0e00, "SH5.0RT"), (0x0e01, "SH6.0RT"), (0x0e02, "SH8.0RT"), (0x0e03, "SH10RT"),
    (0x0e08, "SH5.0RT-V122"), (0x0e09, "SH6.0RT-V122"), (0x0e0a, "SH8.0RT-V122"), (0x0e0b, "SH10RT-V122"), (0x0e0c, "SH5.0RT-V112"), (0x0e0d, "SH6.0RT-V112"),
    (0x0e0e, "SH8.0RT-V112"), (0x0e0f, "SH10RT-V112"), (0x0e10, "SH5.0RT-20"), (0x0e11, "SH6.0RT-20"), (0x0e12, "SH8.0RT-20"), (0x0e13, "SH10RT-20"),
    (0x0e20, "SH5T"), (0x0e21, "SH6T"), (0x0e22, "SH8T"), (0x0e23, "SH10T"), (0x0e24, "SH12T"), (0x0e25, "SH15T"),
    (0x0e26, "SH20T"), (0x0e28, "SH25T"), (0x0e39, "SH100CX"), (0x0e3a, "SH110CX"), (0x0e3d, "SH125CX"), (0x0e51, "SH50CX"),
    (0x0e52, "SH80CX"), (0x0e53, "MG10TL"), (0x0e54, "MG12TL"), (0x0e55, "MG15TL"), (0x0e56, "MG20TL"), (0x0e57, "MG25TL"),
    (0x2430, "SG5.0RT"), (0x2431, "SG6.0RT"), (0x2432, "SG8.0RT"), (0x2433, "SG10RT"), (0x2434, "SG12RT"), (0x2435, "SG15RT"),
    (0x2436, "SG17RT"), (0x2437, "SG20RT"), (0x2438, "SG22RT"), (0x2439, "SG25RT"), (0x243a, "SG11RT-20"), (0x243b, "SG23RT"),
    (0x243c, "SG7.0RT"), (0x243d, "SG3.0RT"), (0x243e, "SG4.0RT"), (0x2440, "SG5.0RT-P2"), (0x2441, "SG6.0RT-P2"), (0x2442, "SG8.0RT-P2"),
    (0x2443, "SG10RT-P2"), (0x2444, "SG12RT-P2"), (0x2445, "SG15RT-P2"), (0x2446, "SG17RT-P2"), (0x2447, "SG20RT-P2"), (0x2449, "SG25RT-P2"),
    (0x244b, "SG23RT-P2"), (0x244c, "SG7.0RT-P2"), (0x244d, "SG3.0RT-P2"), (0x244e, "SG4.0RT-P2"), (0x2473, "SG10T-CN"), (0x2474, "SG12T-CN"),
    (0x2475, "SG15T-CN"), (0x2476, "SG17T-CN"), (0x2477, "SG20T-CN"), (0x2479, "SG25T-CN"), (0x247b, "SG23T-CN"), (0x247c, "SG30T-CN"),
    (0x247d, "SG5.0RT (AU)"), (0x247e, "SG6.0RT (AU)"), (0x247f, "SG8.0RT (AU)"), (0x2480, "SG10RT (AU)"), (0x2481, "SG12RT (AU)"), (0x2482, "SG15RT (AU)"),
    (0x2483, "SG17RT (AU)"), (0x2484, "SG20RT (AU)"), (0x2485, "SG25RT (AU)"), (0x2486, "SG23RT (AU)"), (0x2487, "SG7.0RT (AU)"), (0x2488, "SG3.0RT (AU)"),
    (0x2489, "SG4.0RT (AU)"), (0x2497, "SG20T-P2-CN"), (0x2498, "SG23T-P2-CN"), (0x2499, "SG25T-P2-CN"), (0x249a, "SG30T-P2-CN"), (0x249b, "SG33T-P2-CN"),
    (0x249c, "SG36CX-P3-CN"), (0x249d, "SG40CX-P3-CN"), (0x249e, "SG50CX-P3-CN"), (0x2600, "SG2.0RS-S"), (0x2601, "SG2.5RS-S"), (0x2602, "SG3.0RS-S"),
    (0x2603, "SG3.0RS"), (0x2604, "SG3.6RS"), (0x2605, "SG4.0RS"), (0x2606, "SG5.0RS"), (0x2607, "SG6.0RS"), (0x2608, "SG8.0RS"),
    (0x2609, "SG10RS"), (0x260d, "SG5.5RS-JP"), (0x260e, "SG9.0RS"), (0x260f, "SG5.0RS-ADA"), (0x2611, "SG8.0RS-L"), (0x2612, "SG3.0RS-L"),
    (0x2613, "SG4.0RS-L"), (0x2614, "SG5.0RS-L"), (0x2615, "SG6.0RS-L"), (0x2616, "SG9.0RS-L"), (0x2617, "SG10RS-L"), (0x2618, "SG3.3RS-L"),
    (0x2619, "SG4.6RS-L"), (0x261a, "SG7.5RS-L"), (0x2622, "SG3.0RS-L2"), (0x2623, "SG4.0RS-L2"), (0x2624, "SG5.0RS-L2"), (0x2625, "SG6.0RS-L2"),
    (0x2626, "SG7.5RS-L2"), (0x2627, "SG8.0RS-L2"), (0x2628, "SG10RS-L2"), (0x2629, "SG3.0RS-L2-IN"), (0x262a, "SG3.3RS-L2-IN"), (0x262c, "SG3.0RS-L2-S"),
    (0x262d, "SG3.3RS-L2-S"), (0x262e, "SG4.0RS-L2-S"), (0x2c00, "SG33CX"), (0x2c01, "SG40CX"), (0x2c02, "SG50CX"), (0x2c03, "SG125HV-20"),
    (0x2c05, "SG100CX"), (0x2c06, "SG110CX"), (0x2c08, "SG136TX"), (0x2c0a, "SG36CX-US"), (0x2c0b, "SG60CX-US"), (0x2c0c, "SG250HX"),
    (0x2c0f, "SG10KTL-MT"), (0x2c10, "SG30CX"), (0x2c11, "SG250HX-US"), (0x2c12, "SG100CX-JP"), (0x2c13, "SG250HX-IN"), (0x2c15, "SG25CX-SA"),
    (0x2c1c, "SG125HX"), (0x2c21, "SG49.5CX-JP"), (0x2c22, "SG75CX"), (0x2c23, "SG30CX-P2-CN"), (0x2c24, "SG40CX-P2-CN"), (0x2c25, "SG125HX-JP"),
    (0x2c26, "SG320HX"), (0x2c27, "SG350HX"), (0x2c2c, "SG110CX-P2-CN"), (0x2c2d, "SG125CX-P2"), (0x2c2f, "SG33CX-P2-CN"), (0x2c30, "SG36CX-P2-CN"),
    (0x2c31, "SG50CX-P2-CN"), (0x2c32, "SG50CX-P2"), (0x2c33, "SG25CX-P2"), (0x2c34, "SG30CX-P2"), (0x2c35, "SG33CX-P2"), (0x2c36, "SG36CX-P2"),
    (0x2c37, "SG40CX-P2"), (0x2c3f, "SG75CX-P2"), (0x2c40, "SG110CX-P2"), (0x2c43, "SG285HX"), (0x2c46, "SG333HX"), (0x2c4a, "SG36CX-P2H-CN"),
    (0x2c4b, "SG40CX-P2H-CN"), (0x2c4c, "SG50CX-P2H-CN"), (0x2c4d, "SG110CX-P2H-CN"), (0x2c4f, "SG350HX-US"), (0x2c50, "SG320HX-20"), (0x2c51, "SG350HX-20"),
    (0x2c53, "SG15CX-P2-LV"), (0x2c54, "SG20CX-P2-LV"), (0x2c55, "SG25CX-P2-LV"), (0x2c56, "SG200HX-US"), (0x2c57, "SG150CX"), (0x2c58, "SG150CX-CN-V12"),
    (0x2c59, "SG150CX-CN-V11"), (0x2c60, "SG50CX-P2-JP"), (0x2c72, "SG40TX"), (0x2c73, "SG50TX"), (0x2c74, "SG60TX"), (0x2c75, "SG75CX-LV"),
    (0x2c7c, "SG125CX-P3"), (0x2c7d, "SG110CX-P3-CN A"), (0x2c7e, "SG110CX-P3-CN"), (0x2c7f, "SG100CX-P2"), (0x2c80, "SG50CX-P2-LV"), (0x2c82, "SG100CX-P2-CN"),
    (0x2c85, "SG100CX-P3-CN A"), (0x2c86, "SG100CX-P3-CN"), (0x2c89, "SG80CX-P3"), (0x2c8a, "SG110CX-P3"),
];

/// The name of a model, and whether it is a hybrid one; `None` when it is not a Sungrow inverter.
fn model_of(code: u16, serial: &str) -> Option<(String, bool)> {
    let hybrid = matches!(code >> 8, 0x0d | 0x0e);
    if let Some((_, name)) = MODELS.iter().find(|(c, _)| *c == code) {
        return Some(((*name).to_string(), hybrid));
    }
    // A model newer than the list: its serial still says it is one of theirs.
    let ours = serial.len() >= 10 && serial.starts_with(|c: char| c.is_ascii_alphabetic()) && serial.chars().all(|c| c.is_ascii_alphanumeric());
    (ours && (hybrid || matches!(code >> 8, 0x00 | 0x01 | 0x24 | 0x26 | 0x2c))).then(|| (format!("0x{code:04X}"), hybrid))
}

/// Registers read, asked by their number in the document.
struct Regs(Block);

impl Regs {
    fn u16(&self, number: u16, by: f64) -> Option<f64> {
        self.0.u16(number - 1).filter(|v| *v != 0xffff).map(|v| f64::from(v) / by)
    }

    fn i16(&self, number: u16, by: f64) -> Option<f64> {
        self.0.i16(number - 1).filter(|v| *v != i16::MAX).map(|v| f64::from(v) / by)
    }

    fn u32(&self, number: u16, by: f64) -> Option<f64> {
        self.0.u32_low(number - 1).filter(|v| *v != u32::MAX && *v != 0x7fff_ffff).map(|v| f64::from(v) / by)
    }

    fn i32(&self, number: u16) -> Option<f64> {
        self.0.u32_low(number - 1).filter(|v| *v != 0x7fff_ffff && *v != u32::MAX).map(|v| f64::from(v as i32))
    }
}

struct Reader<'a> {
    link: &'a Link,
    unit: u8,
}

impl Reader<'_> {
    fn input(&self, number: u16, count: u16) -> Result<Option<Regs>> {
        Ok(self.link.try_read_of(Registers::Input, self.unit, number - 1, count)?.ok().map(Regs))
    }

    fn need(&self, number: u16, count: u16) -> Result<Regs> {
        self.input(number, count)?.ok_or_else(|| Error::Unsupported(format!("the inverter does not give register {number}")))
    }
}

/// The inputs in use; one with neither volts nor amps is not wired.
fn panels(r: &Reader<'_>, first: &Regs) -> Result<Vec<Panel>> {
    let mut out: Vec<Panel> = (0..3).map(|n| Panel { port: n + 1, volts: first.u16(5011 + 2 * n, 10.0), amps: first.u16(5012 + 2 * n, 10.0), ..Panel::default() }).collect();
    if let Some(more) = r.input(5115, 2)? {
        out.push(Panel { port: 4, volts: more.u16(5115, 10.0), amps: more.u16(5116, 10.0), ..Panel::default() });
    }
    out.retain(|p| p.volts.is_some());
    Ok(out)
}

fn hybrid(r: &Reader<'_>, name: String) -> Result<Plant> {
    let common = r.need(5008, 12)?;
    let run = r.need(13000, 12)?;
    let state = r.need(13022, 26)?;
    let mut plant = Plant::default();

    let counted = r.need(5017, 2)?;
    let frequency = r.input(5242, 1)?.and_then(|b| b.u16(5242, 100.0)).or_else(|| r.input(5036, 1).ok()??.u16(5036, 10.0));
    plant.inverters.push(Inverter {
        key: "inverter".into(),
        name,
        power: counted.u32(5017, 1.0).unwrap_or(0.0),
        voltage: common.u16(5019, 10.0),
        frequency,
        temperature: common.i16(5008, 10.0),
        today: run.u16(13002, 10.0),
        total: run.u32(13003, 10.0),
        panels: panels(r, &common)?,
    });

    // The power it gives to the grid: turned round.
    let given = run.i32(13010);
    let imported = state.u32(13037, 10.0);
    if given.is_some() || imported.is_some() {
        plant.meters.push(Meter {
            key: "meter".into(),
            name: "Sungrow réseau".into(),
            power: -given.unwrap_or(0.0),
            energy_in: imported,
            energy_out: state.u32(13046, 10.0),
            ..Meter::default()
        });
    }

    let soc = state.u16(13023, 10.0);
    let volts = r.input(13020, 1)?.and_then(|b| b.u16(13020, 10.0));
    if soc.is_some() && volts.is_some_and(|v| v > 0.0) {
        // The recent firmwares sign the power. The others give it without a sign; its direction is
        // then in the flows (bit 1: it charges, bit 2: it gives).
        let power = match r.input(5214, 2)?.and_then(|b| b.i32(5214)) {
            Some(given) => -given,
            None => {
                let watts = state.i16(13022, 1.0).unwrap_or(0.0).abs();
                if run.0.u16(13000).unwrap_or(0) & 4 != 0 {
                    -watts
                } else {
                    watts
                }
            }
        };
        let capacity = r.input(5639, 1)?.and_then(|b| b.u16(5639, 100.0));
        plant.batteries.push(Battery { key: "battery".into(), name: "Sungrow batterie".into(), soc, power, capacity });
        settings(r, &mut plant)?;
    }
    Ok(plant)
}

/// The charge kept in the battery, on the inverters that let it be read.
fn settings(r: &Reader<'_>, plant: &mut Plant) -> Result<()> {
    if let Ok(b) = r.link.try_read(r.unit, MIN_SOC - 1, 1)? {
        if b.regs[0] <= 1000 {
            plant.levels.push(Level {
                key: "battery/reserve".into(),
                name: "Charge minimale de la batterie".into(),
                value: f64::from(b.regs[0]) / 10.0,
                max: 50.0,
                step: 1.0,
                unit: "%".into(),
                ..Level::default()
            });
        }
    }
    Ok(())
}

fn string(r: &Reader<'_>, name: String) -> Result<Plant> {
    let b = r.need(5003, 34)?;
    let mut plant = Plant::default();
    let precise = r.input(5144, 2)?.and_then(|b| b.u32(5144, 10.0)).filter(|e| *e > 0.0);
    plant.inverters.push(Inverter {
        key: "inverter".into(),
        name,
        power: b.u32(5031, 1.0).unwrap_or(0.0),
        voltage: b.u16(5019, 10.0),
        frequency: b.u16(5036, 10.0),
        temperature: b.i16(5008, 10.0),
        today: b.u16(5003, 10.0),
        total: precise.or_else(|| b.u32(5004, 1.0)),
        panels: panels(r, &b)?,
    });
    if let Some(m) = r.input(5083, 18)? {
        // Without a meter, all is nothing or zero.
        let (power, imported) = (m.i32(5083), m.u32(5099, 10.0));
        if power.is_some_and(|w| w != 0.0) || imported.is_some_and(|e| e > 0.0) {
            let phases = [5085, 5087, 5089].map(|n| m.i32(n));
            plant.meters.push(Meter {
                key: "meter".into(),
                name: "Sungrow réseau".into(),
                power: power.unwrap_or(0.0),
                phases: if phases[1].is_some_and(|w| w != 0.0) { phases } else { [None; 3] },
                energy_in: imported,
                energy_out: m.u32(5095, 10.0),
                ..Meter::default()
            });
        }
    }
    Ok(plant)
}

pub struct Sungrow {
    site: Site,
}

/// The serial number and the model of the inverter at a unit.
fn identity(r: &Reader<'_>) -> Result<Option<(String, String, bool)>> {
    let Some(b) = r.input(4990, 11)? else { return Ok(None) };
    let serial = b.0.text(4989, 10).unwrap_or_default();
    Ok(model_of(b.0.u16(4999).unwrap_or(0), &serial).map(|(model, hybrid)| (serial, model, hybrid)))
}

/// What is before the references of the inverter at a place of the list.
fn prefix(index: usize, unit: u8) -> String {
    if index == 0 {
        String::new()
    } else {
        format!("u{unit}.")
    }
}

impl Sungrow {
    fn link(&self) -> std::rc::Rc<Link> {
        self.site.link(PORT, SETTLE_MS, TIMEOUT_MS)
    }

    fn units(&self) -> &[u8] {
        if self.site.units.is_empty() {
            &[1]
        } else {
            &self.site.units
        }
    }

    /// The serial number and the model of the first inverter, and everything there is.
    fn plant(&self) -> Result<(String, String, Plant)> {
        let link = self.link();
        let mut first = None;
        let mut all = Plant::default();
        for (index, unit) in self.units().iter().enumerate() {
            let r = Reader { link: &link, unit: *unit };
            let (serial, model, is_hybrid) = identity(&r).map_err(solar::no_modbus)?.ok_or_else(|| Error::Unsupported(format!("unit {unit} is not a Sungrow inverter")))?;
            if first.is_none() {
                self.site.expect(&serial)?;
            }
            let name = format!("Sungrow {model}");
            let plant = if is_hybrid { hybrid(&r, name)? } else { string(&r, name)? };
            all.append(plant.prefixed(&prefix(index, *unit)));
            first.get_or_insert((serial, model));
        }
        let (serial, model) = first.unwrap_or_default();
        Ok((serial, model, all))
    }
}

impl Driver for Sungrow {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Sungrow { site: Site::new(&config)? })
    }

    fn describe(&self) -> Result<Described> {
        let (serial, model, plant) = self.plant()?;
        Ok(Described { model: format!("Sungrow {model}"), firmware: None, devices: plant.devices(), identity: Some(serial).filter(|s| !s.is_empty()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let (_, _, plant) = self.plant()?;
        Ok(plant.states(&self.site.days))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let unit = self.units().iter().enumerate().find_map(|(i, u)| Some((*u, reference.strip_prefix(prefix(i, *u).as_str()).filter(|r| r.starts_with("battery"))?)));
        match (unit, trait_name, action) {
            (Some((unit, "battery/reserve")), "generic.number", "set") => self.link().write(unit, MIN_SOC - 1, &[(solar::wanted_level(params, 0.0, 50.0)? * 10.0).round() as u16]),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let link = self.link();
        let hex = |unit: u8, number: u16, count: u16| {
            link.try_read_of(Registers::Input, unit, number - 1, count).map_or_else(|e| modbus::message(&e), |r| r.map_or_else(|c| format!("exception {c}"), |b| b.hex()))
        };
        Ok(json!(self
            .units()
            .iter()
            .map(|u| json!({
                "unit": u,
                "type": hex(*u, 5000, 2),
                "values": hex(*u, 5003, 34),
                "meter": hex(*u, 5083, 18),
                "running": hex(*u, 13000, 12),
                "battery": hex(*u, 13022, 26),
            }))
            .collect::<Vec<_>>()))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let link = Link::new(&format!("{host_}:{PORT}"), SETTLE_MS, 2500);
        link.connect().ok()?;
        // A device that says nothing at this unit is not asked twice.
        let _ = link.probe(1, 4989, 1).ok()?;
        let (serial, model, _) = identity(&Reader { link: &link, unit: 1 }).ok()??;
        Some(Found { model: format!("Sungrow {model}"), device_id: Some(serial).filter(|s| !s.is_empty()), ..Found::default() })
    }
}

module!(Sungrow);

#[cfg(test)]
mod tests;
