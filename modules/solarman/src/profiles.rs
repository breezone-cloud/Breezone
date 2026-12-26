//! The registers of the inverters found behind a Solarman logger, as facts: which blocks to read,
//! and where each value is. Addresses from the public documents of the makers, checked against
//! `ha-solarman` (MIT).

use modbus::{Block, Registers};

/// A value: its registers from the lowest word up, and what turns it into watts, kWh…
#[derive(Debug, Clone, Copy)]
pub struct Reg {
    at: [Option<u16>; 2],
    signed: bool,
    offset: f64,
    scale: f64,
}

const fn u16_(at: u16, scale: f64) -> Reg {
    Reg { at: [Some(at), None], signed: false, offset: 0.0, scale }
}

const fn s16(at: u16, scale: f64) -> Reg {
    Reg { at: [Some(at), None], signed: true, offset: 0.0, scale }
}

const fn u32_(low: u16, high: u16, scale: f64) -> Reg {
    Reg { at: [Some(low), Some(high)], signed: false, offset: 0.0, scale }
}

const fn s32(low: u16, high: u16, scale: f64) -> Reg {
    Reg { at: [Some(low), Some(high)], signed: true, offset: 0.0, scale }
}

/// Deye writes its temperatures 100 °C higher, in tenths.
const fn deye_temperature(at: u16) -> Reg {
    Reg { at: [Some(at), None], signed: false, offset: -1000.0, scale: 0.1 }
}

fn word(blocks: &[Block], at: u16) -> Option<u16> {
    blocks.iter().find_map(|b| b.u16(at))
}

impl Reg {
    pub fn of(&self, blocks: &[Block]) -> Option<f64> {
        let low = word(blocks, self.at[0]?)?;
        let raw = match (self.at[1], self.signed) {
            (None, false) => f64::from(low),
            (None, true) => f64::from(low as i16),
            (Some(high), signed) => {
                let v = u32::from(word(blocks, high)?) << 16 | u32::from(low);
                if signed {
                    f64::from(v as i32)
                } else {
                    f64::from(v)
                }
            }
        };
        Some((raw + self.offset) * self.scale)
    }
}

/// An input of the panels.
#[derive(Debug, Clone, Copy)]
pub struct Input {
    pub voltage: Reg,
    pub current: Reg,
    /// `None`: voltage × current.
    pub power: Option<Reg>,
}

impl Input {
    pub fn watts(&self, blocks: &[Block]) -> Option<f64> {
        match self.power {
            Some(p) => p.of(blocks),
            None => Some(self.voltage.of(blocks)? * self.current.of(blocks)?),
        }
    }
}

const fn input(voltage: u16, current: u16, amps: f64, power: Option<Reg>) -> Input {
    Input { voltage: u16_(voltage, 0.1), current: u16_(current, amps), power }
}

/// How the power of the battery is told apart.
#[derive(Debug, Clone, Copy)]
pub enum Flow {
    /// By its sign: positive when it charges, once scaled.
    Signed,
    /// By another register: 0 charges, 1 gives.
    Direction(u16),
}

#[derive(Debug, Clone, Copy)]
pub struct Battery {
    pub soc: Reg,
    pub power: Reg,
    pub flow: Flow,
}

/// The grid: positive when the house takes from it, once scaled.
#[derive(Debug, Clone, Copy)]
pub struct Grid {
    /// Each phase, or the total alone.
    pub power: &'static [Reg],
    pub taken: Reg,
    pub given: Reg,
}

#[derive(Debug)]
pub struct Profile {
    /// Its value in the `model` field of the form.
    pub id: &'static str,
    pub title: &'static str,
    pub registers: Registers,
    pub blocks: &'static [(u16, u16)],
    /// Read as well when the inverter has more than four inputs.
    pub more: Option<(u16, u16)>,
    pub inputs: &'static [Input],
    /// The power of the panels, when it is not the sum of the inputs.
    pub power: Option<Reg>,
    pub today: Reg,
    pub total: Reg,
    pub temperature: Reg,
    pub frequency: Option<Reg>,
    pub battery: Option<Battery>,
    pub grid: Option<Grid>,
}

const DEYE_HYBRID: Profile = Profile {
    id: "deye_hybrid",
    title: "hybride monophasé",
    registers: Registers::Holding,
    blocks: &[(0x4e, 0x27), (0xa9, 0x16)],
    more: None,
    inputs: &[
        input(0x6d, 0x6e, 0.1, Some(u16_(0xba, 1.0))),
        input(0x6f, 0x70, 0.1, Some(u16_(0xbb, 1.0))),
        input(0x71, 0x72, 0.1, Some(u16_(0xbc, 1.0))),
        input(0x73, 0x74, 0.1, Some(u16_(0xbd, 1.0))),
    ],
    power: None,
    today: u16_(0x6c, 0.1),
    total: u32_(0x60, 0x61, 0.1),
    temperature: deye_temperature(0x5b),
    frequency: Some(u16_(0x4f, 0.01)),
    battery: Some(Battery { soc: u16_(0xb8, 1.0), power: s16(0xbe, -1.0), flow: Flow::Signed }),
    // The two words of what is taken are on each side of the frequency.
    grid: Some(Grid { power: &[s16(0xa9, 1.0)], taken: u32_(0x4e, 0x50, 0.1), given: u32_(0x51, 0x52, 0.1) }),
};

const DEYE_GRID_POWER: &[Reg] = &[s32(0x271, 0x2b2, 1.0)];

const fn deye_three_phase(id: &'static str, title: &'static str, inputs: &'static [Input], battery: Reg) -> Profile {
    Profile {
        id,
        title,
        registers: Registers::Holding,
        // The second in one request: the high words of the powers are at its end, and one that
        // crosses 0 W between two requests would read as ±65 kW.
        blocks: &[(0x20a, 0x14), (0x24a, 0x6d)],
        more: Some((0x2cf, 0x0c)),
        inputs,
        power: None,
        today: u16_(0x211, 0.1),
        total: u32_(0x216, 0x217, 0.1),
        temperature: deye_temperature(0x21d),
        frequency: Some(u16_(0x261, 0.01)),
        battery: Some(Battery { soc: u16_(0x24c, 1.0), power: battery, flow: Flow::Signed }),
        grid: Some(Grid { power: DEYE_GRID_POWER, taken: u32_(0x20a, 0x20b, 0.1), given: u32_(0x20c, 0x20d, 0.1) }),
    }
}

/// The inputs of the three-phase ones, whose powers count `$watts` each.
macro_rules! deye_three_phase_inputs {
    ($watts:literal) => {
        &[
            input(0x2a4, 0x2a5, 0.1, Some(u16_(0x2a0, $watts))),
            input(0x2a6, 0x2a7, 0.1, Some(u16_(0x2a1, $watts))),
            input(0x2a8, 0x2a9, 0.1, Some(u16_(0x2a2, $watts))),
            input(0x2aa, 0x2ab, 0.1, Some(u16_(0x2a3, $watts))),
            input(0x2cf, 0x2d3, 0.1, Some(u16_(0x2d7, $watts))),
            input(0x2d0, 0x2d4, 0.1, Some(u16_(0x2d8, $watts))),
            input(0x2d1, 0x2d5, 0.1, Some(u16_(0x2d9, $watts))),
            input(0x2d2, 0x2d6, 0.1, Some(u16_(0x2da, $watts))),
        ]
    };
}

const LOW_VOLTAGE_INPUTS: &[Input] = deye_three_phase_inputs!(1.0);
const HIGH_VOLTAGE_INPUTS: &[Input] = deye_three_phase_inputs!(10.0);

const DEYE_THREE_PHASE: Profile = deye_three_phase("deye_three_phase", "hybride triphasé", LOW_VOLTAGE_INPUTS, s16(0x24e, -1.0));
/// With a high-voltage battery: tens of watts for the panels and the battery.
const DEYE_HIGH_VOLTAGE: Profile = deye_three_phase("deye_high_voltage", "hybride triphasé haute tension", HIGH_VOLTAGE_INPUTS, s16(0x24e, -10.0));

const DEYE_STRING: Profile = Profile {
    id: "deye_string",
    title: "onduleur de chaîne",
    registers: Registers::Holding,
    blocks: &[(0x3b, 0x3a)],
    more: None,
    inputs: &[input(0x6d, 0x6e, 0.1, None), input(0x6f, 0x70, 0.1, None), input(0x71, 0x72, 0.1, None), input(0x73, 0x74, 0.1, None)],
    // What it gives.
    power: Some(u32_(0x56, 0x57, 0.1)),
    today: u16_(0x3c, 0.1),
    total: u32_(0x3f, 0x40, 0.1),
    temperature: deye_temperature(0x5b),
    frequency: Some(u16_(0x4f, 0.01)),
    battery: None,
    grid: None,
};

/// Sofar writes the high word first.
const SOFAR_INPUTS: &[Input] = &[
    input(0x584, 0x585, 0.01, Some(u16_(0x586, 10.0))),
    input(0x587, 0x588, 0.01, Some(u16_(0x589, 10.0))),
    input(0x58a, 0x58b, 0.01, Some(u16_(0x58c, 10.0))),
    input(0x58d, 0x58e, 0.01, Some(u16_(0x58f, 10.0))),
];
const SOFAR_GRID: Option<Grid> = Some(Grid { power: &[s16(0x488, -10.0)], taken: u32_(0x68f, 0x68e, 0.1), given: u32_(0x693, 0x692, 0.1) });

const SOFAR: Profile = Profile {
    id: "sofar",
    title: "G3",
    registers: Registers::Holding,
    blocks: &[(0x41a, 1), (0x484, 5), (0x584, 12), (0x684, 16)],
    more: None,
    inputs: SOFAR_INPUTS,
    power: None,
    today: u32_(0x685, 0x684, 0.01),
    total: u32_(0x687, 0x686, 0.1),
    temperature: s16(0x41a, 1.0),
    frequency: Some(u16_(0x484, 0.01)),
    battery: None,
    grid: SOFAR_GRID,
};

const SOFAR_HYBRID: Profile = Profile {
    id: "sofar_hybrid",
    title: "HYD hybride",
    blocks: &[(0x41a, 1), (0x484, 5), (0x584, 12), (0x604, 6), (0x684, 16)],
    battery: Some(Battery { soc: u16_(0x608, 1.0), power: s16(0x606, 10.0), flow: Flow::Signed }),
    ..SOFAR
};

const SOLIS: Profile = Profile {
    id: "solis",
    title: "onduleur de chaîne",
    registers: Registers::Input,
    blocks: &[(0xbbc, 0x28)],
    more: None,
    inputs: &[input(0xbcd, 0xbce, 0.1, None), input(0xbcf, 0xbd0, 0.1, None), input(0xbd1, 0xbd2, 0.1, None), input(0xbd3, 0xbd4, 0.1, None)],
    power: Some(u32_(0xbbf, 0xbbe, 1.0)),
    today: u16_(0xbc6, 0.1),
    total: u32_(0xbc1, 0xbc0, 1.0),
    temperature: s16(0xbe1, 0.1),
    frequency: Some(u16_(0xbe2, 0.01)),
    battery: None,
    grid: None,
};

const SOLIS_HYBRID: Profile = Profile {
    id: "solis_hybrid",
    title: "hybride",
    registers: Registers::Input,
    blocks: &[(0x8105, 0x42), (0x816d, 0x2a), (0x81e9, 6)],
    more: None,
    inputs: &[input(0x8119, 0x811a, 0.1, None), input(0x811b, 0x811c, 0.1, None), input(0x811d, 0x811e, 0.1, None), input(0x811f, 0x8120, 0.1, None)],
    power: Some(u32_(0x8122, 0x8121, 1.0)),
    today: u16_(0x810b, 0.1),
    total: u32_(0x8106, 0x8105, 1.0),
    temperature: s16(0x8145, 0.1),
    frequency: Some(u16_(0x8146, 0.01)),
    battery: Some(Battery { soc: u16_(0x8173, 1.0), power: s32(0x817e, 0x817d, 1.0), flow: Flow::Direction(0x816f) }),
    // The meter counts what is given positive, each phase apart.
    grid: Some(Grid {
        power: &[s32(0x81ea, 0x81e9, -1.0), s32(0x81ec, 0x81eb, -1.0), s32(0x81ee, 0x81ed, -1.0)],
        taken: u32_(0x8192, 0x8191, 1.0),
        given: u32_(0x8196, 0x8195, 1.0),
    }),
};

pub static PROFILES: [Profile; 8] = [DEYE_HYBRID, DEYE_THREE_PHASE, DEYE_HIGH_VOLTAGE, DEYE_STRING, SOFAR, SOFAR_HYBRID, SOLIS, SOLIS_HYBRID];

pub fn profile(id: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|p| p.id == id)
}

/// The first registers of a Deye inverter, whatever its kind.
pub const DEYE_INFO: (u16, u16) = (0x0000, 0x17);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deye {
    Known(&'static str),
    /// A micro-inverter: another module's.
    Micro,
}

/// The kind of a Deye inverter, from its first register.
pub fn deye_kind(kind: u16) -> Option<Deye> {
    Some(match kind {
        0x0002 | 0x0200 => Deye::Known("deye_string"),
        0x0003 | 0x0300 | 0x0103 | 0x0104 => Deye::Known("deye_hybrid"),
        0x0004 | 0x0400 => Deye::Micro,
        0x0005 | 0x0500 => Deye::Known("deye_three_phase"),
        0x0006 | 0x0007 | 0x0600 | 0x0008 | 0x0601 => Deye::Known("deye_high_voltage"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_value_is_in_a_block_read() {
        for p in &PROFILES {
            let blocks: Vec<Block> = p.blocks.iter().chain(&p.more).map(|(start, count)| Block { start: *start, regs: vec![0; (*count).into()] }).collect();
            assert!(p.blocks.iter().all(|(_, count)| *count <= 120), "{}", p.id);
            let mut regs = vec![p.today, p.total, p.temperature];
            regs.extend(p.power);
            regs.extend(p.frequency);
            regs.extend(p.inputs.iter().flat_map(|i| [Some(i.voltage), Some(i.current), i.power]).flatten());
            regs.extend(p.battery.iter().flat_map(|b| [b.soc, b.power]));
            regs.extend(p.grid.iter().flat_map(|g| g.power.iter().copied().chain([g.taken, g.given])));
            if let Some(Battery { flow: Flow::Direction(at), .. }) = p.battery {
                regs.push(u16_(at, 1.0));
            }
            for r in regs {
                assert!(r.of(&blocks).is_some(), "{}: {r:?}", p.id);
            }
        }
    }
}
