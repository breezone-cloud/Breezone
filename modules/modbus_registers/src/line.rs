//! A value the user lists.

use breezone_module_sdk::{Error, Result};

const MOST: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Holding,
    Input,
    Coil,
    Discrete,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    U16,
    I16,
    U32,
    I32,
    F32,
    U64,
    I64,
}

impl Format {
    pub fn words(self) -> u16 {
        match self {
            Format::U16 | Format::I16 => 1,
            Format::U32 | Format::I32 | Format::F32 => 2,
            Format::U64 | Format::I64 => 4,
        }
    }

    /// The smallest and the largest number it holds.
    fn limits(self) -> (f64, f64) {
        match self {
            Format::U16 => (0.0, f64::from(u16::MAX)),
            Format::I16 => (f64::from(i16::MIN), f64::from(i16::MAX)),
            Format::U32 => (0.0, f64::from(u32::MAX)),
            Format::I32 => (f64::from(i32::MIN), f64::from(i32::MAX)),
            Format::F32 => (f64::from(f32::MIN), f64::from(f32::MAX)),
            Format::U64 => (0.0, u64::MAX as f64),
            Format::I64 => (i64::MIN as f64, i64::MAX as f64),
        }
    }

    fn named(s: &str) -> Option<Format> {
        Some(match s {
            "uint16" | "u16" => Format::U16,
            "int16" | "s16" | "i16" => Format::I16,
            "uint32" | "u32" => Format::U32,
            "int32" | "s32" | "i32" => Format::I32,
            "float32" | "float" | "f32" => Format::F32,
            "uint64" | "u64" => Format::U64,
            "int64" | "s64" | "i64" => Format::I64,
            _ => return None,
        })
    }
}

/// What a line becomes in Breezone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Switch,
    Number,
    Power,
    Sensor,
    Bit,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub name: String,
    pub place: Place,
    pub address: u16,
    pub bit: Option<u8>,
    pub format: Format,
    pub factor: f64,
    pub unit: Option<String>,
    bounds: Option<(f64, f64)>,
    /// The low word first.
    swap: bool,
    pub write: bool,
}

pub fn parse(text: &str) -> Result<Vec<Line>> {
    let mut out: Vec<Line> = vec![];
    for one in text.split(['\n', ';']).map(str::trim).filter(|l| !l.is_empty()) {
        let l = Line::parse(one).map_err(|why| Error::Invalid(format!("« {one} »: {why}")))?;
        if out.iter().any(|o| o.reference() == l.reference()) {
            return Err(Error::Invalid(format!("« {one} »: this address is listed twice")));
        }
        out.push(l);
    }
    if out.len() > MOST {
        return Err(Error::Invalid("60 registers at most".into()));
    }
    Ok(out)
}

/// `5..30`.
fn bounds(s: &str) -> Option<(f64, f64)> {
    let (a, b) = s.split_once("..")?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?)).filter(|(a, b)| a < b)
}

impl Line {
    fn parse(text: &str) -> std::result::Result<Line, &'static str> {
        let mut parts = text.split(',').map(str::trim);
        let name = parts.next().filter(|n| !n.is_empty()).ok_or("a name is expected first")?;
        let at = parts.next().ok_or("an address is expected after the name")?.to_ascii_lowercase();
        let (place, digits) = match at.split_at_checked(1) {
            Some(("h", d)) => (Place::Holding, d),
            Some(("i", d)) => (Place::Input, d),
            Some(("c", d)) => (Place::Coil, d),
            Some(("d", d)) => (Place::Discrete, d),
            _ => (Place::Holding, at.as_str()),
        };
        let (number, bit) = digits.split_once('.').map_or((digits, None), |(n, b)| (n, Some(b)));
        let address = match number.strip_prefix("0x") {
            Some(hex) => u16::from_str_radix(hex, 16).ok(),
            None => number.parse().ok(),
        };
        let bits = matches!(place, Place::Coil | Place::Discrete);
        let bit = bit.map(|b| b.parse::<u8>().ok().filter(|b| *b < 16 && !bits).ok_or("a bit goes from 0 to 15")).transpose()?;
        let mut l = Line {
            name: name.chars().take(60).collect(),
            place,
            address: address.ok_or("the address goes from 0 to 65535")?,
            bit,
            format: Format::U16,
            factor: 1.0,
            unit: None,
            bounds: None,
            swap: false,
            write: false,
        };
        for p in parts.filter(|p| !p.is_empty()) {
            let low = p.to_lowercase();
            if let Some(f) = Format::named(&low) {
                l.format = f;
            } else if matches!(low.as_str(), "write" | "rw" | "écriture" | "ecriture" | "escritura") {
                l.write = true;
            } else if low == "swap" {
                l.swap = true;
            } else if let Some(b) = bounds(&low) {
                l.bounds = Some(b);
            } else if let Ok(f) = low.trim_start_matches(['x', '×', '*']).trim().parse::<f64>() {
                if f == 0.0 || !f.is_finite() {
                    return Err("the factor cannot be 0");
                }
                l.factor = f;
            } else if l.unit.is_none() && p.chars().count() <= 12 {
                l.unit = Some(p.to_string());
            } else {
                return Err("one of its parts is not understood");
            }
        }
        if l.write && matches!(place, Place::Input | Place::Discrete) {
            return Err("input registers and discrete inputs are read only");
        }
        if l.bit.is_some() && l.format.words() > 1 {
            return Err("a bit is read in one register");
        }
        if l.write && l.is_number() && l.bounds.is_none() {
            return Err("a value to write wants its limits: 5..30");
        }
        if l.address.checked_add(l.format.words() - 1).is_none() {
            return Err("the address goes from 0 to 65535");
        }
        Ok(l)
    }

    fn is_number(&self) -> bool {
        self.bit.is_none() && matches!(self.place, Place::Holding | Place::Input)
    }

    /// The place, not the name: a value renamed stays the same device.
    pub fn reference(&self) -> String {
        let place = match self.place {
            Place::Holding => 'h',
            Place::Input => 'i',
            Place::Coil => 'c',
            Place::Discrete => 'd',
        };
        self.bit.map_or_else(|| format!("{place}{}", self.address), |b| format!("{place}{}.{b}", self.address))
    }

    pub fn kind(&self) -> Kind {
        match (self.is_number(), self.write) {
            (false, true) => Kind::Switch,
            (false, false) => Kind::Bit,
            (true, true) => Kind::Number,
            _ if matches!(self.unit.as_deref(), Some("W" | "kW")) => Kind::Power,
            _ => Kind::Sensor,
        }
    }

    /// The limits the user gave, within what the register holds: beyond, another value would be
    /// written.
    pub fn range(&self) -> (f64, f64) {
        let (min, max) = self.bounds.unwrap_or((0.0, 65535.0));
        let (a, b) = self.format.limits();
        let (a, b) = (a * self.factor, b * self.factor);
        (min.max(a.min(b)), max.min(a.max(b)))
    }

    /// The registers as a number, or the bit; without the factor.
    pub fn decode(&self, regs: &[u16]) -> f64 {
        if let Some(bit) = self.bit {
            return f64::from(regs.first().copied().unwrap_or(0) >> bit & 1);
        }
        let wide = |w: &mut dyn Iterator<Item = &u16>| w.fold(0u64, |v, r| v << 16 | u64::from(*r));
        let v = if self.swap { wide(&mut regs.iter().rev()) } else { wide(&mut regs.iter()) };
        match self.format {
            Format::U16 | Format::U32 | Format::U64 => v as f64,
            Format::I16 => f64::from(v as u16 as i16),
            Format::I32 => f64::from(v as u32 as i32),
            Format::I64 => v as i64 as f64,
            Format::F32 => Some(f32::from_bits(v as u32)).filter(|f| f.is_finite()).map_or(0.0, f64::from),
        }
    }

    pub fn encode(&self, value: f64) -> Vec<u16> {
        let v = match self.format {
            Format::F32 => u64::from((value as f32).to_bits()),
            Format::U16 | Format::U32 | Format::U64 => value.round() as u64,
            Format::I16 | Format::I32 | Format::I64 => value.round() as i64 as u64,
        };
        let mut words: Vec<u16> = (0..self.format.words()).rev().map(|i| (v >> (16 * i)) as u16).collect();
        if self.swap {
            words.reverse();
        }
        words
    }
}
