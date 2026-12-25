//! Telegrams of a P1 port: `/model`, one OBIS code by line, `!` and a CRC.

use aes_gcm::aead::{consts::U12, Aead, KeyInit, Payload};
use aes_gcm::{aes::Aes128, AesGcm, Nonce};
use breezone_module_sdk::{Error, Result};

/// Larger than any telegram: what is kept when none ends.
const MOST: usize = 32 * 1024;
/// The first byte of an encrypted telegram.
const ENCRYPTED: u8 = 0xDB;
const TAG: usize = 12;
/// Authentication key of the Luxembourg meters, the same for all.
const AUTHENTICATION: [u8; 16] = [0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meter {
    pub model: String,
    pub id: Option<String>,
    /// W, negative when given to the grid.
    pub power: f64,
    /// kWh.
    pub taken: f64,
    pub given: f64,
    pub phases: [Option<f64>; 3],
    pub voltage: Option<f64>,
    /// "gas" or "water", in m³.
    pub volumes: Vec<(&'static str, f64)>,
}

pub fn key(typed: &str) -> Result<[u8; 16]> {
    let hex: String = typed.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let bytes: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()).collect();
    bytes.try_into().map_err(|_| Error::Invalid("la clé de déchiffrement a 32 caractères (0 à 9, A à F)".into()))
}

/// The stream of a reader, cut into telegrams.
pub struct Telegrams {
    buffer: Vec<u8>,
    key: Option<[u8; 16]>,
}

impl Telegrams {
    pub fn new(key: Option<[u8; 16]>) -> Self {
        Telegrams { buffer: vec![], key }
    }

    pub fn clear(&mut self) {
        self.buffer.clear();
    }

    /// The last whole telegram of what has come, if any.
    pub fn feed(&mut self, data: &[u8]) -> Result<Option<Meter>> {
        self.buffer.extend_from_slice(data);
        let mut last = None;
        while let Some(telegram) = self.next()? {
            last = parse(&telegram).or(last);
        }
        if self.buffer.len() > MOST {
            self.buffer.clear();
        }
        Ok(last)
    }

    fn next(&mut self) -> Result<Option<String>> {
        let Some(start) = self.buffer.iter().position(|b| *b == ENCRYPTED || *b == b'/') else { return Ok(None) };
        self.buffer.drain(..start);
        if self.buffer[0] == ENCRYPTED {
            return self.decrypted();
        }
        // `!` begins the last line, with its CRC (none before DSMR 4).
        let Some(bang) = self.buffer.windows(2).position(|w| w == b"\n!") else { return Ok(None) };
        let Some(end) = self.buffer[bang + 1..].iter().position(|b| *b == b'\n') else { return Ok(None) };
        let telegram: Vec<u8> = self.buffer.drain(..=bang + 1 + end).collect();
        let written = String::from_utf8_lossy(&telegram[bang + 2..]).trim().to_string();
        let right = written.is_empty() || u16::from_str_radix(&written, 16) == Ok(crc(&telegram[..bang + 2]));
        // A damaged telegram is passed over: an empty one is none.
        Ok(Some(if right { String::from_utf8_lossy(&telegram).into_owned() } else { String::new() }))
    }

    /// `DB`, length and system title, `82` and length, security control, frame counter, text, tag.
    fn decrypted(&mut self) -> Result<Option<String>> {
        let b = &self.buffer;
        let Some(title) = b.get(1).map(|n| usize::from(*n)) else { return Ok(None) };
        let at = 3 + title;
        let Some(len) = b.get(at..at + 2).map(|l| usize::from(u16::from_be_bytes([l[0], l[1]]))) else { return Ok(None) };
        if title != 8 || !(5 + TAG..MOST).contains(&len) {
            // Not a frame: a byte of the middle of one.
            self.buffer.drain(..1);
            return Ok(Some(String::new()));
        }
        if b.len() < at + 2 + len {
            return Ok(None);
        }
        let frame: Vec<u8> = self.buffer.drain(..at + 2 + len).collect();
        let key = self.key.ok_or_else(|| Error::Invalid("les relevés de ce compteur sont chiffrés : donnez la clé de déchiffrement".into()))?;
        let body = &frame[at + 2..];
        let nonce = [&frame[2..2 + title], &body[1..5]].concat();
        let aad = [&body[..1], &AUTHENTICATION[..]].concat();
        let cipher = AesGcm::<Aes128, U12, U12>::new(&key.into());
        let clear = cipher.decrypt(Nonce::from_slice(&nonce), Payload { msg: &body[5..], aad: &aad });
        let clear = clear.map_err(|_| Error::Invalid("la clé de déchiffrement ne correspond pas à ce compteur".into()))?;
        Ok(Some(String::from_utf8_lossy(&clear).into_owned()))
    }
}

pub fn crc(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0, |crc, b| (0..8).fold(crc ^ u16::from(*b), |c, _| if c & 1 == 1 { (c >> 1) ^ 0xA001 } else { c >> 1 }))
}

fn round(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// `01.193*kW` in W, `000123.456*kWh` in kWh, `1234*dm3` in m³.
fn quantity(value: &str) -> Option<f64> {
    let (n, unit) = value.split_once('*').unwrap_or((value, ""));
    let factor = match unit.trim().to_lowercase().as_str() {
        "kw" | "mwh" => 1000.0,
        "wh" | "dm3" | "l" => 0.001,
        _ => 1.0,
    };
    Some(round(n.trim().parse::<f64>().ok()? * factor))
}

/// Names written in hexadecimal.
fn decoded(raw: &str) -> String {
    let bytes: Option<Vec<u8>> = (raw.len() % 2 == 0 && raw.is_ascii())
        .then(|| (0..raw.len() / 2).map(|i| u8::from_str_radix(&raw[i * 2..i * 2 + 2], 16)).collect::<std::result::Result<_, _>>().ok())
        .flatten();
    bytes.and_then(|b| String::from_utf8(b).ok()).filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_graphic())).unwrap_or_else(|| raw.to_string())
}

/// What a telegram measures; `None` without electricity (or empty).
pub fn parse(telegram: &str) -> Option<Meter> {
    let mut lines: Vec<(&str, Vec<&str>)> = vec![];
    let mut model = String::new();
    for line in telegram.lines().map(str::trim) {
        if let Some(m) = line.strip_prefix('/') {
            // `/ISk5\2MT382-1000`: maker, then what it says of itself.
            model = m.rsplit('\\').next().unwrap_or(m).trim().to_string();
            continue;
        }
        let Some(open) = line.find('(') else { continue };
        let values: Vec<&str> = line[open..].split('(').skip(1).map(|v| v.trim_end_matches(')')).collect();
        match lines.last_mut() {
            // The gas of the first versions is on a line of its own.
            Some((_, last)) if open == 0 => last.extend(values),
            _ => lines.push((&line[..open], values)),
        }
    }
    let get = |code: &str| lines.iter().find(|(c, _)| *c == code).map(|(_, v)| v);
    let read = |code: &str| get(code).and_then(|v| quantity(v.last()?));
    // The total, or the sum of the tariffs.
    let energy = |way: u8| {
        let tariffs: Vec<f64> = (1..=4).filter_map(|t| read(&format!("1-0:{way}.8.{t}"))).collect();
        read(&format!("1-0:{way}.8.0")).or_else(|| (!tariffs.is_empty()).then(|| round(tariffs.iter().sum())))
    };
    let (taken, power) = (energy(1)?, read("1-0:1.7.0"));
    let phases = [2, 4, 6].map(|p| {
        let taken = read(&format!("1-0:{p}1.7.0"))?;
        Some(taken - read(&format!("1-0:{p}2.7.0")).unwrap_or(0.0))
    });
    let mut volumes: Vec<(&'static str, f64)> = vec![];
    for n in 1..=4 {
        let kind = match get(&format!("0-{n}:24.1.0")).and_then(|v| v.first()?.trim().parse::<u32>().ok()) {
            Some(3) => "gas",
            Some(6 | 7) => "water",
            _ => continue,
        };
        // Last value: the first one is the time of the reading.
        let read = ["24.2.1", "24.2.3", "24.3.0"].iter().find_map(|c| get(&format!("0-{n}:{c}")).filter(|v| v.len() > 1).and_then(|v| quantity(v.last()?)));
        if let Some(v) = read.filter(|_| !volumes.iter().any(|(k, _)| *k == kind)) {
            volumes.push((kind, v));
        }
    }
    let id = ["0-0:96.1.1", "0-0:96.1.0", "0-0:42.0.0"].iter().find_map(|c| get(c)?.first().map(|v| decoded(v))).filter(|i| !i.is_empty());
    Some(Meter {
        model: if model.is_empty() { "DSMR".into() } else { model },
        id,
        power: power.unwrap_or(0.0) - read("1-0:2.7.0").unwrap_or(0.0),
        taken,
        given: energy(2).unwrap_or(0.0),
        phases,
        voltage: read("1-0:32.7.0").filter(|v| *v > 0.0),
        volumes,
    })
}
