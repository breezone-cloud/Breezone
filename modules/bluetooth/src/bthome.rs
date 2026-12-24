//! BTHome v2 (<https://bthome.io/format/>), the service data `FCD2`: an information byte, the
//! address of the sensor when it gives it, then its measures one after the other (object id,
//! little-endian value). Encrypted (AES-CCM, a key per sensor), a counter and a check follow.

use crate::advert::Address;
use crate::reading::{Heard, Key, Packet, Press, Reading};
use aes::Aes128;
use ccm::aead::generic_array::GenericArray;
use ccm::aead::{AeadInPlace, KeyInit};
use ccm::consts::{U13, U4};
use ccm::Ccm;

pub const SERVICE: u16 = 0xfcd2;

/// A measure or an event: its object id and its value, scaled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Object {
    pub id: u8,
    pub value: f64,
}

/// The measures: their objects, their key (`sensors::MEASURES`), what they are multiplied by.
#[rustfmt::skip]
const KEYS: &[(&[u8], &str, f64)] = &[
    (&[0x02, 0x45, 0x57, 0x58], "temperature", 1.0), (&[0x03, 0x2e], "humidity", 1.0), (&[0x04], "pressure", 1.0),
    (&[0x05], "illuminance", 1.0), (&[0x12], "co2", 1.0), (&[0x11, 0x1a, 0x1b, 0x2d], "open", 1.0), (&[0x21], "motion", 1.0),
    (&[0x23, 0x25], "presence", 1.0), (&[0x20], "leak", 1.0), (&[0x29], "smoke", 1.0), (&[0x2c], "vibration", 1.0),
    (&[0x0b, 0x5c], "power", 1.0), (&[0x0a, 0x4d], "energy_in", 1.0), (&[0x14, 0x2f], "moisture", 1.0), (&[0x56], "conductivity", 1.0),
    (&[0x08], "dew_point", 1.0), (&[0x0d], "pm25", 1.0), (&[0x0e], "pm10", 1.0), (&[0x13], "tvoc", 1.0), (&[0x46], "uv", 1.0),
    (&[0x06], "weight", 1.0), (&[0x07], "weight", 0.453_592_37), (&[0x09, 0x3d, 0x3e, 0x59, 0x5a, 0x5b], "count", 1.0),
    (&[0x3f], "rotation", 1.0), (&[0x40], "distance", 0.001), (&[0x41], "distance", 1.0), (&[0x44, 0x62], "speed", 1.0),
    (&[0x5e], "direction", 1.0), (&[0x5f], "precipitation", 1.0), (&[0x47, 0x4e], "volume", 1.0), (&[0x48], "volume", 0.001),
    (&[0x55], "storage", 1.0), (&[0x49], "flow", 1.0), (&[0x4f], "water", 1.0), (&[0x4b, 0x4c], "gas", 1.0), (&[0x17], "co_alarm", 1.0),
    (&[0x1c], "gas_alarm", 1.0), (&[0x2b], "tamper", 1.0), (&[0x26], "problem", 1.0), (&[0x15], "battery_low", 1.0),
    (&[0x0c, 0x4a], "voltage", 1.0), (&[0x43, 0x5d], "current", 1.0), (&[0x01], "battery", 1.0),
];

/// The number of the packet, the same in each repeat of it.
const PACKET: u8 = 0x00;
const BUTTON: u8 = 0x3a;

/// What the objects say of a sensor.
fn reading(address: Address, sleepy: bool, objects: &[Object], counter: Option<u32>) -> Reading {
    let mut r = Reading { sleepy, counter, ..Reading::new(address) };
    r.packet = objects.iter().find(|o| o.id == PACKET).map(|o| Packet::Number(o.value as u8));
    let mut buttons = 0;
    for o in objects {
        if o.id == BUTTON {
            buttons += 1;
            let press = match o.value as u8 {
                0x00 => continue,
                0x01 => Press::Single,
                0x02 => Press::Double,
                0x04 => Press::Long,
                0x80 => Press::Held,
                _ => Press::Other,
            };
            r.press(buttons, press);
        } else if let Some((_, key, factor)) = KEYS.iter().find(|k| k.0.contains(&o.id)) {
            // The second of a kind.
            let rank = r.values.iter().filter(|v| v.0 == *key).count() as u32 + 1;
            r.nth(key, rank, o.value * factor);
        }
    }
    // A button that never says anything (one to pair a thermometer) is not one.
    let nothing_else = objects.iter().all(|o| matches!(o.id, PACKET | 0x01 | BUTTON | 0x60 | 0xf0..));
    if !r.presses.is_empty() || nothing_else {
        r.buttons = buttons;
    }
    r
}

/// The objects: id, length of the value, signed, factor.
#[rustfmt::skip]
const OBJECTS: &[(u8, usize, bool, f64)] = &[
    (0x00, 1, false, 1.0), (0x01, 1, false, 1.0), (0x02, 2, true, 0.01), (0x03, 2, false, 0.01), (0x04, 3, false, 0.01),
    (0x05, 3, false, 0.01), (0x06, 2, false, 0.01), (0x07, 2, false, 0.01), (0x08, 2, true, 0.01), (0x09, 1, false, 1.0),
    (0x0a, 3, false, 0.001), (0x0b, 3, false, 0.01), (0x0c, 2, false, 0.001), (0x0d, 2, false, 1.0), (0x0e, 2, false, 1.0),
    (0x12, 2, false, 1.0), (0x13, 2, false, 1.0), (0x14, 2, false, 0.01), (0x2e, 1, false, 1.0), (0x2f, 1, false, 1.0),
    (0x3a, 1, false, 1.0), (0x3c, 2, false, 1.0), (0x3d, 2, false, 1.0), (0x3e, 4, false, 1.0), (0x3f, 2, true, 0.1),
    (0x40, 2, false, 1.0), (0x41, 2, false, 0.1), (0x42, 3, false, 0.001), (0x43, 2, false, 0.001), (0x44, 2, false, 0.01),
    (0x45, 2, true, 0.1), (0x46, 1, false, 0.1), (0x47, 2, false, 0.1), (0x48, 2, false, 1.0), (0x49, 2, false, 0.001),
    (0x4a, 2, false, 0.1), (0x4b, 3, false, 0.001), (0x4c, 4, false, 0.001), (0x4d, 4, false, 0.001), (0x4e, 4, false, 0.001),
    (0x4f, 4, false, 0.001), (0x50, 4, false, 1.0), (0x51, 2, false, 0.001), (0x52, 2, false, 0.001), (0x55, 4, false, 0.001),
    (0x56, 2, false, 1.0), (0x57, 1, true, 1.0), (0x58, 1, true, 0.35), (0x59, 1, true, 1.0), (0x5a, 2, true, 1.0),
    (0x5b, 4, true, 1.0), (0x5c, 4, true, 0.01), (0x5d, 2, true, 0.001), (0x5e, 2, false, 0.01), (0x5f, 2, false, 0.1),
    (0x60, 1, false, 1.0), (0x61, 2, false, 1.0), (0x62, 4, true, 1e-6), (0x63, 4, true, 1e-6), (0x64, 1, false, 1.0),
    (0x65, 1, false, 1.0), (0x66, 2, false, 0.01), (0x67, 1, false, 1.0), (0xf0, 2, false, 1.0), (0xf1, 4, false, 1.0),
    (0xf2, 3, false, 1.0),
];

/// Reads the measures; an object not known ends the list, its length being unknown.
pub fn objects(mut data: &[u8]) -> Vec<Object> {
    let mut out = vec![];
    while let Some((&id, rest)) = data.split_first() {
        let skipped = match id {
            // A text, raw bytes: their length first.
            0x53 | 0x54 => rest.first().map(|n| 1 + usize::from(*n)),
            // A command: the length of its arguments, the command, its arguments.
            0x3b => rest.first().map(|n| 2 + usize::from(*n & 0x1f)),
            _ => None,
        };
        if let Some(n) = skipped {
            data = rest.get(n..).unwrap_or_default();
            continue;
        }
        let (length, signed, factor) = match OBJECTS.iter().find(|(o, ..)| *o == id) {
            Some((_, length, signed, factor)) => (*length, *signed, *factor),
            // Yes or no.
            None if (0x0f..=0x2d).contains(&id) => (1, false, 1.0),
            None => break,
        };
        let Some(bytes) = rest.get(..length) else { break };
        data = &rest[length..];
        let raw = bytes.iter().rev().fold(0i64, |v, b| (v << 8) | i64::from(*b));
        let raw = if signed && raw >= 1 << (8 * length - 1) { raw - (1 << (8 * length)) } else { raw };
        // The factor of a decimal is not exact: what it adds is rounded off.
        out.push(Object { id, value: (raw as f64 * factor * 1e6).round() / 1e6 });
    }
    out
}

/// Reads the service data of a sensor heard with `address`; `key` gives the key of a sensor.
pub fn read(data: &[u8], address: Address, key: impl Fn(&Address) -> Option<Key>) -> Option<Heard> {
    let (&info, mut body) = data.split_first()?;
    if info >> 5 != 2 {
        return None;
    }
    let mut address = address;
    if info & 0b10 != 0 {
        let own = body.get(..6)?;
        address.copy_from_slice(own);
        address.reverse();
        body = &body[6..];
    }
    let sleepy = info & 0b100 != 0;
    let key = key(&address);
    if info & 1 == 0 {
        if key.is_some() {
            return Some(Heard::Unsafe(address));
        }
        return Some(Heard::Reading(reading(address, sleepy, &objects(body), None)));
    }
    let key = match key {
        None => return Some(Heard::Locked(address)),
        Some(Key::Short(_)) => return Some(Heard::WrongKey(address)),
        Some(Key::Full(k)) => k,
    };
    let (cipher, tail) = body.split_at_checked(body.len().checked_sub(8)?)?;
    let (counter, mic) = tail.split_at(4);
    let mut nonce = [0; 13];
    nonce[..6].copy_from_slice(&address);
    nonce[6..8].copy_from_slice(&SERVICE.to_le_bytes());
    nonce[8] = info;
    nonce[9..].copy_from_slice(counter);
    let mut plain = cipher.to_vec();
    let opened = Ccm::<Aes128, U4, U13>::new(&GenericArray::from(key)).decrypt_in_place_detached(&GenericArray::from(nonce), &[], &mut plain, GenericArray::from_slice(mic));
    if opened.is_err() {
        return Some(Heard::WrongKey(address));
    }
    let counter = counter.iter().rev().fold(0, |v, b| (v << 8) | u32::from(*b));
    Some(Heard::Reading(reading(address, sleepy, &objects(&plain), Some(counter))))
}
