//! ThermoPro, in clear in the manufacturer data: thermometers (TP35x, TP39x, TP59) and meat
//! probes (TP96x, TP97x). The identifier of the manufacturer is itself part of the data, and the
//! model is in the name only.

use crate::advert::Address;
use crate::reading::{bytes, Reading};

const NAMES: &[&str] = &["TP34", "TP35", "TP39", "TP59", "TP96", "TP97"];

pub fn knows(name: &str) -> bool {
    NAMES.iter().any(|n| name.starts_with(n))
}

/// The battery of a probe, from its voltage (a curve measured by others).
fn battery(voltage: u16) -> f64 {
    (52.317_286 * (f64::from(voltage) / 273.624_277_936 - 8.764_854_393_94).tanh() + 51.069_25).clamp(0.0, 100.0).round()
}

fn celsius(fahrenheit: f64) -> f64 {
    ((fahrenheit - 32.0) * 50.0 / 9.0).round() / 10.0
}

/// `data`: the manufacturer data, its identifier included.
pub fn read(name: &str, data: &[u8], address: Address) -> Option<(Reading, String)> {
    if !knows(name) {
        return None;
    }
    let mut r = Reading::new(address);
    let word = |at| bytes(data, at).map(u16::from_le_bytes);
    let probes = name.starts_with("TP96") || name.starts_with("TP97");
    match data.len() {
        23 if name.starts_with("TP97") => {
            let n = u32::from(data[0]) + 1;
            r.nth("probe_air", n, celsius(f64::from(word(1)?) - 54.0));
            r.nth("battery", n, battery(word(3)?));
            // Three thermometers along the needle.
            for (key, at) in [("probe", 5), ("probe_middle", 9), ("probe_end", 13)] {
                r.nth(key, n, celsius(f64::from(f32::from_le_bytes(bytes(data, at)?)) - 54.0));
            }
        }
        7 | 13 if probes => {
            let n = u32::from(data[0]) + 1;
            r.nth("probe", n, f64::from(word(1)?) - 30.0);
            r.nth("battery", n, battery(word(3)?));
            r.nth("probe_air", n, f64::from(word(5)?) - 30.0);
        }
        6.. if !probes => {
            let level = match data[4] & 3 {
                0 => Some(1.0),
                1 => Some(50.0),
                2 => Some(100.0),
                _ => None,
            };
            if let Some(level) = level {
                r.set("battery", level);
            }
            if data[1..4] != [0xff; 3] {
                r.set("temperature", f64::from(i16::from_le_bytes(bytes(data, 1)?)) / 10.0);
                r.set("humidity", f64::from(data[3]));
            }
        }
        _ => return None,
    }
    let model = name.split(' ').next().unwrap_or(name);
    Some((r.plausible()?, format!("ThermoPro {model}")))
}
