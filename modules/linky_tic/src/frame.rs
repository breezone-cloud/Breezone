//! What the customer output of a Linky says (« Sorties de télé-information client », Enedis).

use modbus::round;
use std::collections::BTreeMap;

const STX: u8 = 2;
const ETX: u8 = 3;
/// The longest frame is under 1.5 kB.
const LONGEST: usize = 4096;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Meter {
    pub id: Option<String>,
    pub standard: bool,
    /// Watts (volt-amperes, all the meter tells), positive when taken from the grid.
    pub power: f64,
    /// By phase, when there are three.
    pub phases: Vec<f64>,
    pub voltage: Option<f64>,
    /// kWh.
    pub taken: f64,
    pub given: Option<f64>,
    pub tariff: Option<String>,
    /// Colors of Tempo.
    pub today: Option<String>,
    pub tomorrow: Option<String>,
    /// kVA.
    pub subscribed: Option<f64>,
}

/// The bytes as they come, up to a whole frame.
#[derive(Debug, Default)]
pub struct Frames {
    buffer: Vec<u8>,
    /// Between STX and ETX.
    inside: bool,
}

impl Frames {
    /// The last whole frame in what came.
    pub fn feed(&mut self, data: &[u8]) -> Option<Meter> {
        let mut out = None;
        for b in data.iter().map(|b| b & 0x7f) {
            match b {
                STX => {
                    self.buffer.clear();
                    self.inside = true;
                }
                ETX if self.inside => {
                    self.inside = false;
                    out = meter(&groups(&self.buffer)).or(out);
                }
                _ if self.inside && self.buffer.len() < LONGEST => self.buffer.push(b),
                _ => {}
            }
        }
        out
    }
}

/// The groups whose checksum is right: a wrong one is left out, the others stay good.
fn groups(frame: &[u8]) -> BTreeMap<String, String> {
    frame.split(|b| *b == b'\n').filter_map(|g| group(g.strip_suffix(b"\r").unwrap_or(g))).collect()
}

fn group(g: &[u8]) -> Option<(String, String)> {
    // The last two bytes: a separator and the checksum.
    let (body, [separator, sum]) = g.split_last_chunk::<2>()?;
    let of = |bytes: &[u8]| (bytes.iter().map(|b| u32::from(*b)).sum::<u32>() & 0x3f) as u8 + 0x20;
    let right = match separator {
        // Standard: the last separator counts.
        b'\t' => of(&g[..g.len() - 1]),
        b' ' => of(body),
        _ => return None,
    };
    if right != *sum {
        return None;
    }
    let text = String::from_utf8_lossy(body);
    let mut parts = text.split(char::from(*separator));
    let label = parts.next()?.to_string();
    // A date may come before the value, in standard mode.
    let value = if *separator == b'\t' { parts.next_back()?.to_string() } else { parts.collect::<Vec<_>>().join(" ") };
    Some((label, value.trim().to_string()))
}

fn color(c: &str) -> Option<String> {
    let name = match c {
        "BLEU" => "Bleu",
        "BLAN" | "BLANC" => "Blanc",
        "ROUG" | "ROUGE" => "Rouge",
        _ => return None,
    };
    Some(name.to_string())
}

/// The period of the historical mode: `HC..`, `HPJB`…
fn period(code: &str) -> String {
    let code = code.trim_end_matches('.');
    let name = match code {
        "TH" => "Base",
        "HC" => "Heures creuses",
        "HP" => "Heures pleines",
        "HN" => "Heures normales",
        "PM" => "Pointe mobile",
        "HCJB" => "Heures creuses, jour bleu",
        "HCJW" => "Heures creuses, jour blanc",
        "HCJR" => "Heures creuses, jour rouge",
        "HPJB" => "Heures pleines, jour bleu",
        "HPJW" => "Heures pleines, jour blanc",
        "HPJR" => "Heures pleines, jour rouge",
        _ => code,
    };
    name.to_string()
}

/// `HEURE  CREUSE`, `HP  BLEU`: as the supplier wrote it, without its capitals and wide spaces.
fn sentence(s: &str) -> Option<String> {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let mut c = s.chars();
    c.next().map(|first| first.to_uppercase().chain(c).collect())
}

fn meter(g: &BTreeMap<String, String>) -> Option<Meter> {
    let text = |k: &str| g.get(k).cloned().filter(|v| !v.is_empty());
    let number = |k: &str| g.get(k).and_then(|v| v.parse::<f64>().ok());
    if let Some(taken) = number("EAST") {
        let given = number("EAIT").filter(|e| *e > 0.0);
        // Bits 24 to 27 of the status: today's color and tomorrow's.
        let status = g.get("STGE").and_then(|s| u32::from_str_radix(s, 16).ok()).unwrap_or(0);
        let tempo = |shift: u32| [None, Some("Bleu"), Some("Blanc"), Some("Rouge")][(status >> shift & 3) as usize].map(str::to_string);
        let phases: Vec<f64> = ["SINSTS1", "SINSTS2", "SINSTS3"].into_iter().filter_map(number).collect();
        return Some(Meter {
            id: text("ADSC"),
            standard: true,
            power: number("SINSTS")? - number("SINSTI").unwrap_or(0.0),
            phases: if phases.len() == 3 { phases } else { vec![] },
            voltage: number("URMS1"),
            taken: round(taken / 1000.0, 3),
            given: given.map(|e| round(e / 1000.0, 3)),
            tariff: g.get("LTARF").and_then(|t| sentence(t)),
            today: tempo(24),
            tomorrow: tempo(26),
            subscribed: number("PREF"),
        });
    }
    let indexes = ["BASE", "HCHC", "HCHP", "EJPHN", "EJPHPM", "BBRHCJB", "BBRHPJB", "BBRHCJW", "BBRHPJW", "BBRHCJR", "BBRHPJR"];
    let taken = indexes.into_iter().filter_map(number).reduce(|a, b| a + b)?;
    let code = text("PTEC");
    let currents: Vec<f64> = ["IINST1", "IINST2", "IINST3"].into_iter().filter_map(number).collect();
    let today = code.as_deref().and_then(|c| match c.as_bytes() {
        [_, _, b'J', b'B', ..] => Some("Bleu".to_string()),
        [_, _, b'J', b'W', ..] => Some("Blanc".to_string()),
        [_, _, b'J', b'R', ..] => Some("Rouge".to_string()),
        _ => None,
    });
    Some(Meter {
        id: text("ADCO"),
        standard: false,
        // Not told by some older meters: from the current.
        power: number("PAPP").or_else(|| Some(currents.iter().copied().reduce(|a, b| a + b).or_else(|| number("IINST"))? * 230.0))?,
        phases: vec![],
        voltage: None,
        taken: round(taken / 1000.0, 3),
        given: None,
        tariff: code.map(|c| period(&c)),
        today,
        tomorrow: g.get("DEMAIN").and_then(|c| color(c)),
        subscribed: number("ISOUSC").map(|a| round(a * 0.2 * if currents.len() == 3 { 3.0 } else { 1.0 }, 0)),
    })
}
