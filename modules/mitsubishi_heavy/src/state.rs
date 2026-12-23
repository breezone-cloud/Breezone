//! The state a unit gives and takes (`airconStat`): two blocks of 18 bytes, what is asked then
//! what is, each followed by segments of 4 bytes and a CRC, in base64.

use crate::degrees::{OUTSIDE, ROOM};
use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{Error, Result};

const BLOCK: usize = 18;
/// One segment that says nothing.
const NO_SEGMENT: [u8; 5] = [1, 255, 255, 255, 255];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Auto,
    Cool,
    Heat,
    Fan,
    Dry,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub on: bool,
    pub mode: Mode,
    /// In half degrees.
    pub setpoint: u8,
    /// 0 is automatic; 1 to 4, slowest to fastest; `None` when the unit tells another.
    pub fan: Option<u8>,
    /// 0 swings; 1 to 4, up to down, and 1 to 7, left to right.
    pub up_down: u8,
    pub left_right: u8,
    pub spread: bool,
    pub judge: bool,
    pub empty_home: bool,
    pub cleaning: bool,
    pub model: u8,
    pub compressor: bool,
    pub error: u8,
    pub room: Option<f64>,
    pub outside: Option<f64>,
}

const FANS: [u8; 5] = [7, 0, 1, 2, 6];

impl Mode {
    fn bits(self) -> u8 {
        match self {
            Mode::Auto => 0,
            Mode::Cool => 8,
            Mode::Heat => 16,
            Mode::Fan => 12,
            Mode::Dry => 4,
        }
    }
}

/// How a unit keeps its cleaning and its empty home, by the number of its model.
#[derive(PartialEq)]
enum Line {
    Plain,
    Global,
    Cleaning,
}

fn line(model: u8) -> Line {
    match model {
        1 => Line::Global,
        2 | 3 | 4 | 6 => Line::Cleaning,
        _ => Line::Plain,
    }
}

pub fn read(text: &str) -> Option<Unit> {
    let all = STANDARD.decode(text.trim()).ok()?;
    let start = BLOCK + 3 + 4 * usize::from(*all.get(BLOCK)?);
    let c = all.get(start..start + BLOCK)?;
    let segments = all.get(start + BLOCK + 1..all.len().checked_sub(2)?)?;
    let degrees = |kind: u8, table: &[f64; 256]| segments.as_chunks::<4>().0.iter().find(|s| s[0] == 0x80 && s[1] == kind).map(|s| table[usize::from(s[2])]);
    let model = c[0] & 0x7f;
    Some(Unit {
        on: c[2] & 3 == 1,
        mode: match c[2] & 0x3c {
            8 => Mode::Cool,
            16 => Mode::Heat,
            12 => Mode::Fan,
            4 => Mode::Dry,
            _ => Mode::Auto,
        },
        setpoint: c[4],
        fan: FANS.iter().position(|f| *f == c[3] & 0x0f).and_then(|i| u8::try_from(i).ok()),
        up_down: match (c[2] & 0xc0, c[3] >> 4) {
            (0x40, _) => 0,
            (_, v @ 0..=3) => v + 1,
            _ => 0,
        },
        left_right: match (c[12] & 3, c[11] & 0x1f) {
            (1, _) => 0,
            (_, v @ 0..=6) => v + 1,
            _ => 0,
        },
        spread: c[12] & 12 == 4,
        judge: c[8] & 8 == 0,
        empty_home: c[10] & 1 != 0,
        cleaning: line(model) != Line::Plain && c[15] & 1 != 0,
        model,
        compressor: c[9] & 2 != 0,
        error: c[6],
        room: degrees(0x20, &ROOM),
        outside: degrees(0x10, &OUTSIDE),
    })
}

/// CRC-16/CCITT, from 0xffff.
fn crc(data: &[u8]) -> u16 {
    data.iter().fold(0xffff, |crc, b| (0..8).fold(crc ^ (u16::from(*b) << 8), |c, _| if c & 0x8000 == 0 { c << 1 } else { (c << 1) ^ 0x1021 }))
}

fn sealed(block: &[u8; BLOCK]) -> Vec<u8> {
    let mut b = block.to_vec();
    b.extend(NO_SEGMENT);
    let crc = crc(&b);
    b.extend(crc.to_le_bytes());
    b
}

/// The whole state is written: what does not change goes back as it was read.
pub fn write(u: &Unit) -> Result<String> {
    let fan = u.fan.and_then(|f| FANS.get(usize::from(f))).copied().ok_or_else(|| Error::Invalid("Mitsubishi Heavy: the unit tells an unknown fan speed".into()))?;
    if u.setpoint > 0x7f {
        return Err(Error::Invalid("Mitsubishi Heavy: the unit tells an unknown setpoint".into()));
    }
    let line = line(u.model);
    let (mut ask, mut is) = ([0; BLOCK], [0; BLOCK]);
    for b in [&mut ask, &mut is] {
        b[2] = u8::from(u.on) | u.mode.bits();
        b[3] = fan;
        b[4] = u.setpoint;
        // The sensor of the unit, not a temperature given to it.
        b[5] = 0xff;
        b[8] = if u.judge { 0 } else { 8 };
        b[10] = u8::from(line == Line::Global && u.empty_home);
        if line != Line::Plain {
            b[12] = if u.cleaning { 0x90 } else { 0x80 };
        }
    }
    // What is asked carries a bit by field, which says to take it.
    ask[2] |= 0xa2;
    ask[3] |= 0x88;
    ask[4] |= 0x80;
    ask[11] = 0x10;
    ask[12] |= if u.spread { 12 } else { 8 };
    match u.up_down {
        0 => {
            ask[2] |= 0x40;
            is[2] |= 0x40;
        }
        v => {
            ask[3] |= (v - 1) << 4;
            is[3] |= (v - 1) << 4;
        }
    }
    match u.left_right {
        0 => {
            ask[12] |= 3;
            is[12] |= 1;
        }
        v => {
            ask[12] |= 2;
            ask[11] |= v - 1;
            is[11] |= v - 1;
        }
    }
    if u.spread {
        is[12] |= 4;
    }
    is[0] = u.model;
    let mut all = sealed(&ask);
    all.extend(sealed(&is));
    Ok(STANDARD.encode(all))
}
