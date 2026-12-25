//! Xiaomi Mijia and those of its app (Qingping, Linptech, Yeelight…): MiBeacon, the service data
//! `FE95`. A control word, the product, the number of the packet, the address when it gives it,
//! then objects (identifier, length, value), in clear or encrypted with a key per sensor. Also the
//! scales and the plant sensor that have a format of their own.
//!
//! The locks, the wristbands and the mesh devices are not read.

use crate::advert::Address;
use crate::reading::{bytes, Heard, Key, Packet, Press, Reading};
use aes::cipher::BlockEncrypt;
use aes::Aes128;
use ccm::aead::generic_array::GenericArray;
use ccm::aead::{AeadInPlace, KeyInit};
use ccm::consts::{U12, U4};
use ccm::Ccm;

pub const SERVICE: u16 = 0xfe95;
pub const PLANT: u16 = 0xfd50;
pub const SCALE: u16 = 0x181d;
pub const BODY_SCALE: u16 = 0x181b;
/// What an encrypted object is bound to.
const BOUND: &[u8] = &[0x11];

struct Model {
    product: u16,
    brand: &'static str,
    name: &'static str,
    /// Of a remote; the sensors with a button have it at its first press.
    buttons: u32,
    sleepy: bool,
}

const fn m(product: u16, brand: &'static str, name: &'static str, buttons: u32, sleepy: bool) -> Model {
    Model { product, brand, name, buttons, sleepy }
}

#[rustfmt::skip]
const MODELS: &[Model] = &[
    // Temperature and humidity, air.
    m(0x01aa, "Xiaomi", "LYWSDCGQ", 0, false), m(0x045b, "Xiaomi", "LYWSD02", 0, false), m(0x16e4, "Xiaomi", "LYWSD02MMC", 0, false),
    m(0x2542, "Xiaomi", "LYWSD02MMC", 0, false), m(0x055b, "Xiaomi", "LYWSD03MMC", 0, false), m(0x2832, "Xiaomi", "MJWSD05MMC", 0, false),
    m(0x4c47, "Xiaomi", "MJWSD05MMC", 0, false), m(0x55b5, "Xiaomi", "MJWSD06MMC", 0, false), m(0x5bea, "Xiaomi", "MJWSD06MMC", 0, false),
    m(0x1203, "Xiaomi", "XMWSDJ04MMC", 0, false), m(0x5db1, "Xiaomi", "MBS17", 0, false), m(0x06d3, "Miaomiaoce", "MHO-C303", 0, false),
    m(0x0387, "Miaomiaoce", "MHO-C401", 0, false), m(0x0c3c, "Qingping", "CGC1", 0, false), m(0x0576, "Qingping", "CGD1", 0, false),
    m(0x066f, "Qingping", "CGDK2", 0, false), m(0x4f59, "Qingping", "CGDK3", 0, false), m(0x0347, "Qingping", "CGG1", 0, false),
    m(0x0b48, "Qingping", "CGG1", 0, false), m(0x02df, "Honeywell", "JQJCY01YM", 0, false), m(0x613d, "RSH", "sensor_ht.002", 0, false),
    m(0x78db, "Yanmi", "ESM787", 0, false), m(0x6c4f, "ProTap", "T1", 0, false), m(0x6bdf, "ZenMeasure", "MHO-H413", 0, true),
    // Plants.
    m(0x0098, "HHCC", "HHCCJCY01", 0, false), m(0x03bc, "HHCC", "GCLS002", 0, false), m(0x015d, "HHCC", "HHCCPOT002", 0, false),
    // Doors, movements, presence, leaks, smoke.
    m(0x098b, "Xiaomi", "MCCGQ02HL", 0, true), m(0x03d6, "Qingping", "CGH1", 0, true), m(0x78d1, "Xiaomi", "MC-COMM", 0, true),
    m(0x1889, "Linptech", "MS1BB", 0, true), m(0x0a8d, "Xiaomi", "RTCGQ02LM", 0, true), m(0x3531, "Xiaomi", "XMPIRO2SXS", 0, true),
    m(0x4c60, "Xiaomi", "XMPIRO2GSXS", 0, true), m(0x0a83, "Qingping", "CGPR1", 0, false), m(0x2aeb, "Linptech", "HS1BB", 0, true),
    m(0x4683, "Xiaomi", "XMOSB01XS", 0, true), m(0x50fb, "Linptech", "ES3", 0, true), m(0x6a0f, "Linptech", "ES5BB", 0, true),
    m(0x3f4c, "Linptech", "PS1BB", 0, true), m(0x0863, "Xiaomi", "SJWS01LM", 0, false), m(0x6375, "Xiaomi", "SJWS02LM", 0, true),
    m(0x3f0f, "Linptech", "RS1BB", 0, true), m(0x7712, "Zhiee", "SJ01", 0, true), m(0x0997, "Honeywell", "JTYJGD03MI", 0, true),
    m(0x07f6, "Xiaomi", "MJYD02YL", 0, false), m(0x03dd, "Philips", "MUE4094RT", 0, true),
    // Buttons.
    m(0x1568, "Linptech", "K9B-1BTN", 1, true), m(0x1569, "Linptech", "K9B-2BTN", 2, true), m(0x0dfd, "Linptech", "K9B-3BTN", 3, true),
    m(0x1c10, "Linptech", "K9BB-1BTN", 1, true), m(0x3a61, "Linptech", "KS1", 4, true), m(0x3e17, "Linptech", "KS1", 4, true),
    m(0x520b, "Linptech", "KS2BB", 1, false), m(0x1949, "Xiaomi", "XMWXKG01YL", 2, true), m(0x2387, "Xiaomi", "XMWXKG01LM", 1, true),
    m(0x5968, "Xiaomi", "XMWS01XS", 2, true), m(0x6e57, "Xiaomi", "XMWS01XS", 2, true), m(0x07bf, "Yeelight", "YLAI003", 1, true),
    m(0x38bb, "PTX", "YK1-QMIMB", 1, true), m(0x78a3, "LineHope", "AFWXKG220000", 1, true), m(0x0153, "Yeelight", "YLYK01YL", 6, true),
    m(0x068e, "Yeelight", "YLYK01YL-FANCL", 6, true), m(0x04e6, "Yeelight", "YLYK01YL-VENFAN", 6, true),
    m(0x03bf, "Yeelight", "YLYB01YL-BHFRC", 9, true), m(0x03b6, "Yeelight", "YLKG07YL", 1, true),
    // Scales, and the rest.
    m(0x30d9, "Xiaomi", "S400", 0, true), m(0x3bd5, "Xiaomi", "S400", 0, true), m(0x48cf, "Xiaomi", "S400", 0, true), m(0x4fc2, "Xiaomi", "S400", 0, true),
    m(0x4b05, "Xiaomi", "S400 Pro", 0, true), m(0x78bd, "Xiaomi", "S400 Pro", 0, true), m(0x8c98, "Xiaomi", "MJTZC05YM", 0, true),
    m(0x45c9, "Xiaomi", "S200", 0, true), m(0x4c04, "Xiaomi", "S200", 0, true), m(0x4d36, "Xiaomi", "S200", 0, true), m(0x4dcb, "Xiaomi", "S200", 0, true),
    m(0x0489, "Xiaomi", "M1S-T500", 0, true), m(0x0806, "Xiaomi", "T700", 0, true), m(0x1790, "Xiaomi", "T700", 0, true),
    m(0x045c, "Viomi", "V-SK152", 0, false), m(0x0083, "Xiaomi", "YM-K1501", 0, false), m(0x0113, "Xiaomi", "YM-K1501", 0, false),
    m(0x040a, "Xiaomi", "WX08ZM", 0, false),
];

fn model(data: &[u8]) -> Option<&'static Model> {
    let product = u16::from_le_bytes(bytes(data, 2)?);
    MODELS.iter().find(|m| m.product == product)
}

/// What the sensor is, from its service data.
pub fn name(data: &[u8]) -> Option<String> {
    let product = u16::from_le_bytes(bytes(data, 2)?);
    Some(model(data).map_or_else(|| format!("Xiaomi {product:04X}"), |m| format!("{} {}", m.brand, m.name)))
}

/// Whether what a sensor says is encrypted, from its service data.
pub fn encrypted(data: &[u8]) -> bool {
    data.first().is_some_and(|control| control & 0x08 != 0)
}

/// Reads the service data `FE95` of a sensor heard with `address`; `key` gives the key of a sensor.
pub fn read(data: &[u8], address: Address, key: impl Fn(&Address) -> Option<Key>) -> Option<Heard> {
    let control = u16::from_le_bytes(bytes(data, 0)?);
    let has = |bit: u16| control & (1 << bit) != 0;
    let version = control >> 12;
    // A mesh device, the first format, or nothing said.
    if has(7) || version < 2 || !has(6) {
        return None;
    }
    let mut body = data.get(5..)?;
    let mut address = address;
    if has(4) {
        address = bytes(body, 0)?;
        address.reverse();
        body = &body[6..];
    }
    // What it can do, then what its pins are.
    if has(5) {
        let more = body.first()? & 0x20 != 0;
        body = body.get(if more { 2 } else { 1 }..)?;
    }
    let known = model(data);
    let key = key(&address);
    let plain = match (has(3), key) {
        (false, Some(_)) => return Some(Heard::Unsafe(address)),
        (false, None) => body.to_vec(),
        // Not one of the sensors: a lamp, a lock…
        (true, None) => return known.map(|_| Heard::Locked(address)),
        (true, Some(key)) => {
            let opened = if version >= 4 { open(data, body, &address, key) } else { open_first(data, body, &address, key) };
            match opened {
                Some(p) => p,
                None => return Some(Heard::WrongKey(address)),
            }
        }
    };
    let mut r = Reading::new(address);
    (r.packet, r.fades) = (Some(Packet::Number(data[4])), true);
    if let Some(m) = known {
        (r.buttons, r.sleepy) = (m.buttons, m.sleepy);
    }
    let name = known.map_or("", |m| m.name);
    for (id, value) in objects(&plain) {
        // One cut short or not known says nothing.
        let _ = object(&mut r, name, id, value);
    }
    Some(Heard::Reading(r))
}

/// Versions 4 and 5: AES-CCM, a counter of three bytes and a check at the end.
fn open(data: &[u8], body: &[u8], address: &Address, key: Key) -> Option<Vec<u8>> {
    let Key::Full(key) = key else { return None };
    let (cipher, tail) = body.split_at_checked(body.len().checked_sub(7)?)?;
    let mut nonce = [0; 12];
    nonce[..6].copy_from_slice(address);
    nonce[..6].reverse();
    nonce[6..9].copy_from_slice(&data[2..5]);
    nonce[9..].copy_from_slice(&tail[..3]);
    let mut plain = cipher.to_vec();
    let opened = <Ccm<Aes128, U4, U12> as KeyInit>::new(&GenericArray::from(key)).decrypt_in_place_detached(
        &GenericArray::from(nonce),
        BOUND,
        &mut plain,
        GenericArray::from_slice(&tail[3..]),
    );
    opened.ok().map(|()| plain)
}

/// Versions 2 and 3: the same cipher without a true check. What comes out must be whole objects.
fn open_first(data: &[u8], body: &[u8], address: &Address, key: Key) -> Option<Vec<u8>> {
    let key = match key {
        Key::Full(k) => k,
        Key::Short(k) => {
            // The middle is the same for all.
            let mut full = [0; 16];
            full[..6].copy_from_slice(&k[..6]);
            full[6..10].copy_from_slice(&[0x8d, 0x3d, 0x3c, 0x97]);
            full[10..].copy_from_slice(&k[6..]);
            full
        }
    };
    let (cipher, tail) = body.split_at_checked(body.len().checked_sub(4)?)?;
    // The first block of the counter mode: flags, the nonce, the number of the block.
    let mut counter = [0; 16];
    counter[0] = 1;
    counter[1..6].copy_from_slice(&data[..5]);
    counter[6..9].copy_from_slice(&tail[..3]);
    for (to, from) in counter[9..14].iter_mut().zip(address.iter().rev()) {
        *to = *from;
    }
    let aes = Aes128::new(&key.into());
    let mut plain = cipher.to_vec();
    for (number, chunk) in (1..=u8::MAX).zip(plain.chunks_mut(16)) {
        counter[15] = number;
        let mut block = GenericArray::from(counter);
        aes.encrypt_block(&mut block);
        chunk.iter_mut().zip(block).for_each(|(b, k)| *b ^= k);
    }
    let whole = objects(&plain).map(|(_, v)| 3 + v.len()).sum::<usize>();
    (whole > 0 && whole == plain.len()).then_some(plain)
}

/// The objects, whole ones only.
fn objects(mut data: &[u8]) -> impl Iterator<Item = (u16, &[u8])> {
    std::iter::from_fn(move || {
        let id = u16::from_le_bytes(bytes(data, 0)?);
        let end = 3 + usize::from(*data.get(2)?);
        let value = data.get(3..end)?;
        data = &data[end..];
        Some((id, value))
    })
}

/// A press of the first buttons: which one, how many times, how.
fn first_press(r: &mut Reading, model: &str, d: &[u8]) -> Option<()> {
    let [button, times, how] = bytes(d, 0)?;
    match model {
        // Several at once.
        "K9B-1BTN" | "K9B-2BTN" | "K9B-3BTN" => {
            let pressed: &[u32] = match (model, button) {
                (_, 0) => &[1],
                ("K9B-2BTN" | "K9B-3BTN", 1) => &[2],
                ("K9B-2BTN", 2) => &[1, 2],
                ("K9B-3BTN", 2) => &[3],
                ("K9B-3BTN", 3) => &[1, 2],
                ("K9B-3BTN", 4) => &[2, 3],
                ("K9B-3BTN", 5) => &[1, 3],
                ("K9B-3BTN", 6) => &[1, 2, 3],
                _ => return None,
            };
            let press = [Press::Single, Press::Long, Press::Double].get(usize::from(how)).copied()?;
            pressed.iter().for_each(|b| r.press(*b, press));
        }
        // A knob: what turns it is not a press.
        "YLKG07YL" => match (how, button, times) {
            (3, 0, 1) => r.press(1, Press::Single),
            (3, 0, 2) => r.press(1, Press::Double),
            (3, 1, _) => r.press(1, Press::Long),
            _ => {}
        },
        // On a product not known, this may be a cube that is turned.
        "" => {}
        _ if button < 9 => r.press(
            u32::from(button) + 1,
            match how {
                0 | 5 => Press::Single,
                1 => Press::Double,
                2 | 6 => Press::Long,
                _ => return None,
            },
        ),
        _ => {}
    }
    Some(())
}

/// A press of the later ones: an object for each way of pressing, the button in it.
fn press(r: &mut Reading, model: &str, id: u16, d: &[u8]) -> Option<()> {
    let how = [Press::Single, Press::Double, Press::Long][usize::from(id & 0xff) - 0x0c];
    let which = d.first().copied();
    match (id >> 8, model) {
        (0x4a, "XMWS01XS") => r.press(u32::from(which.filter(|b| *b < 2)?) + 1, how),
        (0x4a, _) | (0x4e, "XMWXKG01LM") | (0x56, "KS2BB" | "AFWXKG220000") => r.press(1, how),
        (0x4e, "XMWXKG01YL") => (1..=2).filter(|b| which.is_some_and(|w| w <= 3 && w & b != 0)).for_each(|b| r.press(u32::from(b), how)),
        (0x4e, "K9BB-1BTN") if how == Press::Single => r.press(
            1,
            match which? {
                1 => Press::Single,
                8 => Press::Long,
                15 => Press::Double,
                _ => return None,
            },
        ),
        (0x56, "KS1") => r.press(u32::from(which.filter(|b| (1..=4).contains(b))?), how),
        _ => {}
    }
    Some(())
}

/// Seconds without a movement: the app takes the first thirty for one.
fn still(r: &mut Reading, seconds: u32) {
    r.yes("motion", seconds <= 30);
}

fn object(r: &mut Reading, model: &str, id: u16, d: &[u8]) -> Option<()> {
    let first = || d.first().copied();
    let word = |at| bytes(d, at).map(u16::from_le_bytes);
    let tenth = |at| bytes(d, at).map(|b| f64::from(i16::from_le_bytes(b)) / 10.0);
    let float = || bytes(d, 0).map(|b| f64::from(f32::from_le_bytes(b))).filter(|v| v.is_finite());
    let round = |v: f64| (v * 100.0).round() / 100.0;
    // Light: three bytes, a measure for some, « it is light » for the others.
    let light = || bytes(d, 0).map(|[a, b, c]: [u8; 3]| u32::from_le_bytes([a, b, c, 0]));
    match id {
        0x0003 => r.yes("motion", true),
        0x000a => r.set("temperature", f64::from(word(0).filter(|t| *t != 0)? as i16) / 100.0),
        0x000f => {
            let l = light()?;
            r.yes("motion", true);
            match model {
                "MJYD02YL" | "RTCGQ02LM" => r.yes("light", l >= 100),
                "CGPR1" => r.set("illuminance", f64::from(l)),
                _ => {}
            }
        }
        // It runs, then its score.
        0x0010 | 0x3003 => r.yes("brushing", first()? == 0),
        0x1001 => first_press(r, model, d)?,
        0x1004 => r.set("temperature", tenth(0)?),
        // A kettle: the water, not the room.
        0x1005 => {
            r.yes("running", first()? != 0);
            r.set("water_temperature", f64::from(*d.get(1)?));
        }
        0x1006 => {
            let h = f64::from(word(0)?) / 10.0;
            // Their tenths are noise.
            r.set("humidity", if matches!(model, "LYWSD03MMC" | "MHO-C401") { h.trunc() } else { h });
        }
        0x1007 => match model {
            "MJYD02YL" | "MCCGQ02HL" => r.yes("light", light()? == 100),
            _ => r.set("illuminance", f64::from(light()?)),
        },
        0x1008 => r.set("moisture", f64::from(first()?)),
        0x1009 => r.set("conductivity", f64::from(word(0)?)),
        0x100a | 0x4803 | 0x4c03 | 0x5003 => r.set("battery", f64::from(first()?)),
        0x100d => {
            r.set("temperature", tenth(0)?);
            r.set("humidity", f64::from(word(2)?) / 10.0);
        }
        0x1010 => r.set("formaldehyde", f64::from(word(0)?) / 100.0),
        0x1012 => r.yes("running", first()? != 0),
        0x1013 => r.set("consumable", f64::from(first()?)),
        0x1014 | 0x4806 => r.yes("leak", first()? != 0),
        0x1015 => r.yes("smoke", first()? != 0),
        0x1017 => still(r, bytes(d, 0).map(u32::from_le_bytes)?),
        0x4818 => still(r, u32::from(word(0)?)),
        0x101b => r.yes("motion", false),
        0x1018 => r.yes("light", first()? != 0),
        // Open, closed, left open; closed and open the other way round after.
        0x1019 => r.yes("open", first().filter(|o| *o < 3)? != 1),
        0x480c => r.yes("open", first().filter(|o| *o < 2)? == 0),
        0x4804 | 0x4a12 => r.yes("open", first().filter(|o| matches!(o, 1 | 2))? == 1),
        // Torn off, left open.
        0x4a0f | 0x4a1a if first()? == 1 => r.yes("open", true),
        0x4801 | 0x4c01 => r.set("temperature", round(float()?)),
        0x4802 | 0x4c02 => r.set("humidity", f64::from(first()?)),
        0x4808 | 0x4c08 => r.set("humidity", round(float()?)),
        0x4805 => r.set("illuminance", round(float()?)),
        0x4a08 => {
            r.yes("motion", true);
            r.set("illuminance", round(float()?));
        }
        0x483c => r.yes("presence", first()? != 0),
        0x484e if model == "XMOSB01XS" => r.yes("presence", first()? == 1),
        0x484e => r.yes("presence", first()? != 0),
        0x4a01 | 0x4e01 => r.yes("battery_low", first()? != 0),
        // Water under it, then on it.
        0x487b if model == "SJWS02LM" => r.yes("splash", first()? != 0),
        0x4a68 if model == "SJWS02LM" => match first()? {
            w @ (0 | 1) => r.yes("leak", w == 0),
            w @ (2 | 3) => r.yes("splash", w == 2),
            _ => {}
        },
        0x4c1d => r.set("co2", f64::from(word(0)?)),
        0x4a0c..=0x4a0e | 0x4e0c..=0x4e0e | 0x560c..=0x560e => press(r, model, id, d)?,
        0x4a13 if first()? == 1 => r.press(1, Press::Single),
        0x4e16 if d.len() == 9 => {
            let weight = bytes(d, 1).map(u32::from_le_bytes).filter(|w| *w != 0)?;
            r.set("weight", f64::from(weight) / 100.0);
        }
        // With the heart and the impedance, left out.
        0x6e16 if d.len() == 9 => {
            let weight = bytes(d, 1).map(u32::from_le_bytes)? & 0x7ff;
            if !matches!(weight, 0 | 0x7ff) {
                r.set("weight", f64::from(weight) / 10.0);
            }
        }
        _ => {}
    }
    Some(())
}

/// The plant sensor HHCCJCY10.
pub fn plant(data: &[u8], address: Address) -> Option<(Reading, String)> {
    let d: [u8; 9] = data.try_into().ok()?;
    let word = |at: usize| f64::from(u16::from_be_bytes([d[at], d[at + 1]]));
    let mut r = Reading::new(address);
    r.set("moisture", f64::from(d[0]));
    r.set("temperature", word(1) / 10.0);
    r.set("illuminance", f64::from(u32::from_be_bytes([0, d[3], d[4], d[5]])));
    r.set("battery", f64::from(d[6]));
    r.set("conductivity", word(7));
    Some((r.plausible()?, "HHCC HHCCJCY10".into()))
}

/// The scales of before MiBeacon: the weight, once it no longer moves.
pub fn scale(service: u16, data: &[u8], address: Address) -> Option<(Reading, String)> {
    let (pounds, steady, gone, raw, name) = match (service, data.len()) {
        (SCALE, 10) => {
            let c = data[0];
            (c & 1 != 0, c & 0x20 != 0, c & 0x80 != 0, bytes(data, 1)?, "Xiaomi Mi Smart Scale")
        }
        (BODY_SCALE, 13) => {
            let (a, b) = (data[0], data[1]);
            (a & 1 != 0, b & 0x20 != 0, b & 0x80 != 0, bytes(data, 11)?, "Xiaomi Mi Body Composition Scale")
        }
        _ => return None,
    };
    let raw = f64::from(u16::from_le_bytes(raw));
    if !steady || gone || raw == 0.0 {
        return None;
    }
    let mut r = Reading::new(address);
    r.sleepy = true;
    // Hundredths of a pound; else 200 to a kilogram, and hundredths of a catty come to the same.
    let weight = raw * if pounds { 0.004_535_923_7 } else { 0.005 };
    r.set("weight", (weight * 100.0).round() / 100.0);
    Some((r, name.into()))
}
