//! What an advertisement says, whatever its format.

use crate::advert::Address;

/// The key of an encrypted sensor. The first Xiaomi ones have a shorter one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    Full([u8; 16]),
    Short([u8; 12]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Single,
    Double,
    Long,
    /// Held down: told again until it is let go.
    Held,
    /// One Breezone has no word for (three presses).
    Other,
}

/// What tells a new packet from the repeat of one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Packet {
    /// Goes up by one, and round after 255.
    Number(u8),
    /// Changes with each event.
    Stamp(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The sensor: the address it gives itself, else the one it was heard with.
    pub address: Address,
    /// It speaks only when something happens: its silence says nothing.
    pub sleepy: bool,
    /// Its measures (`sensors::MEASURES`): the key, which one of its kind (from 1), the value.
    pub values: Vec<(&'static str, u32, f64)>,
    /// How many buttons it is known to have.
    pub buttons: u32,
    /// The buttons pressed, from 1.
    pub presses: Vec<(u32, Press)>,
    pub packet: Option<Packet>,
    /// Counts the advertisements of an encrypted sensor: an older one is a replay.
    pub counter: Option<u32>,
    /// It tells a movement, not always its end.
    pub fades: bool,
}

impl Reading {
    pub fn new(address: Address) -> Self {
        Self { address, sleepy: false, values: vec![], buttons: 0, presses: vec![], packet: None, counter: None, fades: false }
    }

    pub fn set(&mut self, key: &'static str, value: f64) {
        self.nth(key, 1, value);
    }

    pub fn nth(&mut self, key: &'static str, rank: u32, value: f64) {
        self.values.push((key, rank, value));
    }

    pub fn yes(&mut self, key: &'static str, yes: bool) {
        self.set(key, if yes { 1.0 } else { 0.0 });
    }

    pub fn press(&mut self, button: u32, press: Press) {
        self.buttons = self.buttons.max(button);
        self.presses.push((button, press));
    }

    /// Whether the values can be: the formats without a check are sometimes garbled.
    pub fn plausible(self) -> Option<Self> {
        let good = |(key, _, v): &(&str, u32, f64)| match *key {
            "battery" | "humidity" => (0.0..=100.0).contains(v),
            "temperature" => (-60.0..=150.0).contains(v),
            _ => true,
        };
        self.values.iter().all(good).then_some(self)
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

/// `N` bytes of `data`, from `at`.
pub fn bytes<const N: usize>(data: &[u8], at: usize) -> Option<[u8; N]> {
    data.get(at..at + N)?.try_into().ok()
}
