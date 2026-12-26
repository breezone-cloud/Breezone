//! The values of KNX, by the type of their address (« 9.001 »): how their bytes read and write.

use crate::frame::Data;

/// The main and sub numbers of a datapoint type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dpt(pub u16, pub u16);

impl Dpt {
    /// `9.001`, or as ETS exports it: `DPST-9-1`, `DPT-9`.
    pub fn parse(s: &str) -> Option<Dpt> {
        let s = s.split(',').next()?.trim();
        let (parts, sep) = match s.strip_prefix("DPST-").or_else(|| s.strip_prefix("DPT-")) {
            Some(rest) => (rest, '-'),
            None => (s, '.'),
        };
        match parts.split_once(sep) {
            Some((a, b)) => Some(Dpt(a.parse().ok()?, b.parse().ok()?)),
            None if sep == '-' => Some(Dpt(parts.parse().ok()?, 0)),
            None => None,
        }
    }
}

/// The value, by its type; when it is not known, by its size and the type `likely`.
pub fn read(data: &Data, dpt: Option<Dpt>, likely: u16) -> Option<f64> {
    let b = match data {
        Data::Small(v) => return Some(f64::from(*v)),
        Data::Bytes(b) => b.as_slice(),
    };
    let v = match (b, dpt.map_or(likely, |d| d.0)) {
        ([v], 6) => f64::from(*v as i8),
        ([v], 5) if dpt.is_none_or(|d| d.1 == 1) => (f64::from(*v) / 2.55).round(),
        ([v], _) => f64::from(*v),
        ([a, b], 7) => f64::from(u16::from_be_bytes([*a, *b])),
        ([a, b], 8) => f64::from(i16::from_be_bytes([*a, *b])),
        ([a, b], _) => {
            // The highest value means that it is out of order.
            if [*a, *b] == [0x7f, 0xff] {
                return None;
            }
            let raw = u16::from_be_bytes([*a, *b]);
            let mantissa = i32::from(raw & 0x7ff) - if raw & 0x8000 != 0 { 2048 } else { 0 };
            f64::from(mantissa * (1 << (raw >> 11 & 15))) / 100.0
        }
        ([a, b, c, d], 12) => f64::from(u32::from_be_bytes([*a, *b, *c, *d])),
        ([a, b, c, d], 13) => f64::from(i32::from_be_bytes([*a, *b, *c, *d])),
        ([a, b, c, d], _) => f64::from(f32::from_be_bytes([*a, *b, *c, *d])),
        _ => return None,
    };
    v.is_finite().then(|| (v * 100.0).round() / 100.0)
}

pub fn percent(v: f64) -> Data {
    Data::Bytes(vec![(v.clamp(0.0, 100.0) * 255.0 / 100.0).round() as u8])
}

/// In two bytes: a mantissa of hundredths, and its power of two.
pub fn float(v: f64) -> Data {
    let mut mantissa = (v * 100.0).round();
    let mut power = 0_u16;
    while !(-2048.0..=2047.0).contains(&mantissa) && power < 15 {
        mantissa = (mantissa / 2.0).round();
        power += 1;
    }
    let raw = (mantissa.clamp(-2048.0, 2047.0) as i16 as u16 & 0x87ff) | power << 11;
    Data::Bytes(raw.to_be_bytes().to_vec())
}
