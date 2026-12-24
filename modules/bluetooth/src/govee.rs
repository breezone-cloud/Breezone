//! Govee, in the manufacturer data: thermometers and meat probes in clear; buttons, doors and
//! movements encrypted with a key they send along. The model is in the name; without it, the
//! identifier of the manufacturer and the length tell some of them.

use crate::advert::{has_service, Address};
use crate::reading::{bytes, Packet, Press, Reading};
use aes::cipher::{BlockDecrypt, KeyInit};
use aes::Aes128;

const GOVEE: u16 = 0xec88;
/// What some glue to the end of their message.
const BEACON: &[u8] = b"INTELLI_ROCKS";
const BEACON_LENGTH: usize = 25;

pub fn knows(name: &str) -> bool {
    model(name).is_some()
}

/// The four digits of the model in a name: `GVH5075_2762`, `Govee_H5074_5FF4`, `GV5121195A`,
/// `B51782BC8`.
fn model(name: &str) -> Option<&str> {
    let rest = ["Govee_", "GV", "B", ""].iter().find_map(|p| name.strip_prefix(p))?;
    let digits = rest.strip_prefix('H').or_else(|| (rest.len() < name.len()).then_some(rest))?.get(..4)?;
    (digits.starts_with('5') && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

/// Temperature and humidity, in three bytes: the first bit is the sign.
fn climate(r: &mut Reading, rank: u32, data: &[u8]) -> Option<()> {
    let [a, b, c] = bytes(data, 0)?;
    let raw = u32::from_be_bytes([0, a, b, c]);
    let v = raw & 0x7f_ffff;
    let t = f64::from(v / 1000) / 10.0;
    r.nth("temperature", rank, if raw & 0x80_0000 != 0 { -t } else { t });
    r.nth("humidity", rank, f64::from(v % 1000) / 10.0);
    Some(())
}

/// The same, then the battery, whose first bit says the sensor fails.
fn climate_battery(r: &mut Reading, rank: u32, data: &[u8]) -> Option<()> {
    let battery = *data.get(3)?;
    if battery & 0x80 == 0 {
        climate(r, rank, data)?;
    }
    r.nth("battery", rank, f64::from(battery & 0x7f));
    Some(())
}

/// The same in hundredths, each in two bytes.
fn hundredths(r: &mut Reading, data: &[u8]) -> Option<()> {
    r.set("temperature", f64::from(i16::from_le_bytes(bytes(data, 0)?)) / 100.0);
    r.set("humidity", f64::from(u16::from_le_bytes(bytes(data, 2)?)) / 100.0);
    r.set("battery", f64::from(*data.get(4)?));
    Some(())
}

/// A meat probe, in hundredths; below zero: not plugged in.
fn probe(r: &mut Reading, key: &'static str, rank: u32, data: &[u8], at: usize) -> Option<()> {
    let t = i16::from_be_bytes(bytes(data, at)?);
    if t >= 0 {
        r.nth(key, rank, f64::from(t) / 100.0);
    }
    Some(())
}

fn checksum(data: &[u8]) -> u16 {
    data.iter().fold(0x1d0f, |crc, b| (0..8).rev().fold(crc, |c, s| if (c >> 15) ^ (u16::from(*b) >> s) & 1 != 0 { (c << 1) ^ 0x1021 } else { c << 1 }))
}

/// The buttons, doors and movements: a stamp, 16 bytes encrypted with it, a check.
fn event(r: &mut Reading, model: Option<&str>, data: &[u8]) -> Option<&'static str> {
    let stamp: [u8; 4] = bytes(data, 2)?;
    let mut block: [u8; 16] = bytes(data, 6)?;
    if checksum(&block) != u16::from_be_bytes(bytes(data, 22)?) {
        return None;
    }
    // Everything is the other way round.
    let mut key = [0; 16];
    key[..4].copy_from_slice(&stamp);
    key.reverse();
    block.reverse();
    Aes128::new(&key.into()).decrypt_block((&mut block).into());
    block.reverse();
    let (kind, battery, what) = (block[2], block[4], block[5]);
    let models = [("5121", 3), ("5122", 8), ("5123", 2), ("5124", 9), ("5125", 10), ("5126", 11), ("5130", 13)];
    let (model, _) = models.into_iter().find(|(m, _)| Some(*m) == model).or_else(|| models.into_iter().find(|(_, k)| *k == kind))?;
    (r.sleepy, r.fades, r.packet) = (true, true, Some(Packet::Stamp(u32::from_be_bytes(stamp))));
    r.set("battery", f64::from(battery));
    match model {
        "5121" => r.yes("motion", what == 1),
        "5123" => r.yes("open", what == 2),
        "5124" => r.yes("vibration", what == 1),
        // Someone sits or lies on it; it has a button too.
        "5130" => {
            r.buttons = 1;
            if what & 0x10 != 0 {
                r.press(1, Press::Single);
            }
            if what != 0x10 {
                r.yes("presence", what & 1 != 0);
            }
        }
        _ => {
            r.buttons = match model {
                "5125" => 6,
                "5126" => 2,
                _ => 1,
            };
            if u32::from(what) < r.buttons {
                r.press(u32::from(what) + 1, Press::Single);
            }
        }
    }
    Some(model)
}

/// `data`: the manufacturer data, its identifier included; `advert` the whole advertisement.
pub fn read(name: &str, data: &[u8], advert: &[u8], address: Address) -> Option<(Reading, String)> {
    let id = u16::from_le_bytes(bytes(data, 0)?);
    let mut data = &data[2..];
    if data.len() > BEACON_LENGTH && data.windows(BEACON.len()).any(|w| w == BEACON) {
        data = &data[..data.len() - BEACON_LENGTH];
    }
    let named = model(name);
    let is = |models: &[&str]| named.is_some_and(|m| models.contains(&m));
    let mut r = Reading::new(address);
    // What it is called when its name does not say it.
    let guess = match data.len() {
        24 if id == 0xef88 || named.is_some() => event(&mut r, named, data)?,
        // Its presence, whose identifier many Govee lights have too.
        6 if (data.starts_with(&[0xec, 0, 1, 1]) || data.starts_with(&[0xec, 0, 2, 1])) && (is(&["5127"]) || matches!(id, 0x8803 | 0x8843)) => {
            r.sleepy = true;
            r.yes("presence", data[4] == 1);
            r.yes("motion", data[5] == 0x11);
            "5127"
        }
        6 if is(&["5106"]) => {
            let raw = u32::from_be_bytes(bytes(data, 2)?);
            let v = raw & 0x7fff_ffff;
            let t = f64::from(v / 1_000_000) / 10.0;
            r.set("temperature", if raw == v { t } else { -t });
            r.set("humidity", f64::from(v % 1_000_000 / 1000) / 10.0);
            r.set("pm25", f64::from(v % 1000));
            "5106"
        }
        6 if is(&["5072", "5075", "5129"]) || id == GOVEE => {
            climate_battery(&mut r, 1, &data[1..])?;
            "5075"
        }
        8 if is(&["5112"]) => {
            // Two thermometers in turn; the second has no humidity.
            match data[7] {
                0x41 => climate_battery(&mut r, 1, &data[2..])?,
                0x82 => {
                    climate_battery(&mut r, 2, &data[2..])?;
                    r.values.retain(|(k, ..)| *k == "temperature");
                }
                _ => return None,
            }
            "5112"
        }
        8 if is(&["5140"]) => {
            if data[7] != 0 {
                return None;
            }
            climate(&mut r, 1, &data[2..])?;
            r.set("co2", f64::from(u16::from_be_bytes(bytes(data, 5)?)));
            "5140"
        }
        6 | 8
            if is(&["5100", "5101", "5102", "5103", "5104", "5105", "5108", "5110", "5174", "5177", "5179"])
                || (id == 1 && data.len() == 8 && named.is_none() && data.starts_with(&[1, 1])) =>
        {
            climate_battery(&mut r, 1, &data[2..])?;
            "5108"
        }
        7 if is(&["5074"]) || id == GOVEE => {
            hundredths(&mut r, &data[1..])?;
            "5074"
        }
        9 if is(&["5051", "5052", "5071"]) || id == GOVEE => {
            hundredths(&mut r, &data[1..])?;
            "5051"
        }
        // The station, and the sensor it hears.
        9 if is(&["5178"]) => {
            let rank = if data[2] < 2 { u32::from(data[2]) + 1 } else { return None };
            climate_battery(&mut r, rank, &data[3..])?;
            "5178"
        }
        9 if is(&["5179"]) || id == 0x8801 => {
            hundredths(&mut r, &data[4..])?;
            "5179"
        }
        14 if is(&["5181", "5183"]) || has_service(advert, 0x8151) || has_service(advert, 0x8351) => {
            probe(&mut r, "probe", 1, data, 8)?;
            "5181"
        }
        17 if is(&["5182"]) || has_service(advert, 0x8251) => {
            probe(&mut r, "probe", 1, data, 8)?;
            probe(&mut r, "probe", 2, data, 13)?;
            "5182"
        }
        17 if is(&["5184"]) || has_service(advert, 0x8451) => {
            let first = first_of_four(data[6])?;
            probe(&mut r, "probe", first, data, 8)?;
            probe(&mut r, "probe", first + 1, data, 13)?;
            "5184"
        }
        20 if is(&["5185"]) || has_service(advert, 0x8551) => {
            probe(&mut r, "probe", 1, data, 8)?;
            probe(&mut r, "probe", 2, data, 14)?;
            "5185"
        }
        20 if is(&["5191"]) || has_service(advert, 0x9151) => {
            probe(&mut r, "probe", 1, data, 8)?;
            probe(&mut r, "probe_air", 1, data, 14)?;
            "5191"
        }
        20 if is(&["5198"]) || has_service(advert, 0x9851) => {
            let first = first_of_four(data[6])?;
            probe(&mut r, "probe", first, data, 8)?;
            probe(&mut r, "probe", first + 1, data, 14)?;
            "5198"
        }
        20 if is(&["5055"]) || has_service(advert, 0x5550) => {
            // Six probes, two at a time; a bit for each one plugged in.
            let first = 2 * u32::from(data[3] >> 6) + 1;
            for (rank, at) in [(first, 5), (first + 1, 12)] {
                if rank <= 6 && data[3] & (1 << (rank - 1)) != 0 {
                    r.nth("probe", rank, f64::from(i16::from_le_bytes(bytes(data, at)?)));
                }
            }
            r.set("battery", f64::from(data[2] & 0x7f));
            "5055"
        }
        _ => return None,
    };
    Some((r.plausible()?, format!("Govee H{}", named.unwrap_or(guess))))
}

/// The first of the two probes a message is about, of four.
fn first_of_four(about: u8) -> Option<u32> {
    match about & 0x3f {
        1 => Some(1),
        2 => Some(3),
        _ => None,
    }
}
