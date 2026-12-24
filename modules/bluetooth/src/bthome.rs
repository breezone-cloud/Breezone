//! BTHome v2 (<https://bthome.io/format/>), the service data `FCD2`: an information byte, the
//! address of the sensor when it gives it, then its measures one after the other (object id,
//! little-endian value). Encrypted (AES-CCM, a key per sensor), a counter and a check follow.

use crate::advert::Address;
use aes::Aes128;
use ccm::aead::generic_array::GenericArray;
use ccm::aead::{AeadInPlace, KeyInit};
use ccm::consts::{U13, U4};
use ccm::Ccm;

pub const SERVICE: u16 = 0xfcd2;
pub type Key = [u8; 16];

/// A measure or an event: its object id and its value, scaled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Object {
    pub id: u8,
    pub value: f64,
}

/// What an advertisement says.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The sensor: the address it gives itself, else the one it was heard with.
    pub address: Address,
    /// It speaks only when something happens: its silence says nothing.
    pub sleepy: bool,
    pub objects: Vec<Object>,
    /// Counts the advertisements of an encrypted sensor: an older one is a replay.
    pub counter: Option<u32>,
}

impl Reading {
    /// The number of the packet, the same in each repeat of it.
    pub fn packet(&self) -> Option<u8> {
        self.objects.iter().find(|o| o.id == 0).map(|o| o.value as u8)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Reading(Reading),
    /// Encrypted, and its key is not known.
    Locked(Address),
    /// Encrypted, and the key given does not open it.
    WrongKey(Address),
    /// In clear while its key is known: anyone could have sent it.
    Unsafe(Address),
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
fn objects(mut data: &[u8]) -> Vec<Object> {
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
        return Some(Heard::Reading(Reading { address, sleepy, objects: objects(body), counter: None }));
    }
    let Some(key) = key else { return Some(Heard::Locked(address)) };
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
    Some(Heard::Reading(Reading { address, sleepy, objects: objects(&plain), counter: Some(counter) }))
}
