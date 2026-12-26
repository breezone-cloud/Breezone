//! What the packets heard say: a measure, a detector, or a remote and its button.

use crate::packet::{LIGHTING1, LIGHTING2, LIGHTING5, LIGHTING6, SECURITY};
use breezone_module_sdk::{json, State, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub reference: String,
    pub kind: &'static str,
    pub traits: &'static [&'static str],
    pub name: String,
    pub state: State,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Measures(Vec<Said>),
    /// A remote, its name, and what is written for its button.
    Press {
        reference: String,
        name: String,
        button: String,
    },
}

const ENVIRONMENT: &[&str] = &["environment.sensor@1"];
const SENSOR: &[&str] = &["generic.sensor@1"];

fn state(pairs: &[(&str, Value)]) -> State {
    pairs.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.to_string(), v.clone())).collect()
}

fn uint(p: &[u8]) -> u64 {
    p.iter().fold(0, |v, b| v << 8 | u64::from(*b))
}

fn tenths(p: &[u8]) -> f64 {
    uint(p) as f64 / 10.0
}

/// In tenths, the high bit for minus.
fn temperature(p: &[u8]) -> f64 {
    let v = f64::from(u16::from_be_bytes([p[0] & 0x7f, p[1]])) / 10.0;
    if p[0] & 0x80 != 0 {
        0.0 - v
    } else {
        v
    }
}

/// From 0 to 9, for those which tell it.
fn battery(b: u8) -> Value {
    match b & 0x0f {
        n @ 0..=9 => json!((n + 1) * 10),
        _ => Value::Null,
    }
}

fn hex(p: &[u8]) -> String {
    p.iter().map(|b| format!("{b:02X}")).collect()
}

fn model(kind: u8, subtype: u8) -> &'static str {
    match (kind, subtype) {
        (0x50, 1..=4) | (0x51, _) | (0x52, 1..=6) | (0x54, _) | (0x55, 1 | 2) | (0x56, 1..=3) | (0x57, 1 | 2) => "Oregon",
        (0x50, 5 | 8) | (0x55, 5 | 6) | (0x56, 6) => "La Crosse",
        (0x50, 9) | (0x52, 10) => "Rubicson",
        (0x50, 10) | (0x52, 7) | (0x55, 3 | 9) | (0x56, 4) | (0x57, 3) => "TFA",
        (0x50, 7) | (0x52, 9) => "Viking",
        (0x52, 13 | 14) | (0x55, 7) | (0x56, 7) => "Alecto",
        (0x59..=0x5b, _) => "OWL",
        _ => "433 MHz",
    }
}

/// Of a remote: its brand, its address, and its button.
fn pressed(p: &[u8]) -> Option<(&'static str, String, String)> {
    let on = |on: bool, unit: String| format!("{unit} {}", if on { "ON" } else { "OFF" });
    Some(match (p[1], p.len()) {
        (LIGHTING1, 8..) => {
            let unit = p[5].to_string();
            let button = match p[6] {
                0 => on(false, unit),
                1 => on(true, unit),
                2 => format!("{unit} −"),
                3 => format!("{unit} +"),
                5 => on(false, "Tout".into()),
                6 => on(true, "Tout".into()),
                7 => "Sonnette".into(),
                _ => return None,
            };
            let brand = match p[2] {
                0 => "X10",
                4 => "Chacon",
                _ => "433 MHz",
            };
            (brand, char::from(p[4]).is_ascii_uppercase().then(|| char::from(p[4]).to_string())?, button)
        }
        (LIGHTING2, 12..) => {
            let unit = p[8].to_string();
            let button = match p[9] {
                0 => on(false, unit),
                1 => on(true, unit),
                2 => format!("{unit} %"),
                3 => on(false, "Tout".into()),
                4 => on(true, "Tout".into()),
                _ => return None,
            };
            (if p[2] == 0 { "DiO" } else { "433 MHz" }, hex(&[p[4] & 3, p[5], p[6], p[7]]), button)
        }
        (LIGHTING5, 11..) => {
            let unit = p[7].to_string();
            let button = match (p[2], p[8]) {
                (_, 0) => on(false, unit),
                (_, 1) => on(true, unit),
                (_, 2) => on(false, "Tout".into()),
                (0, 13) => format!("{unit} ▼"),
                (0, 14) => format!("{unit} ■"),
                (0, 15) => format!("{unit} ▲"),
                (0, _) => return None,
                (_, 3) => on(true, "Tout".into()),
                _ => return None,
            };
            (if p[2] == 0 { "LightwaveRF" } else { "433 MHz" }, hex(&p[4..7]), button)
        }
        (LIGHTING6, 12..) => {
            let group = char::from(p[6]);
            group.is_ascii_uppercase().then_some(())?;
            let button = match p[8] {
                0 => on(true, format!("{group}{}", p[7])),
                1 => on(false, format!("{group}{}", p[7])),
                2 => on(true, format!("Tout {group}")),
                3 => on(false, format!("Tout {group}")),
                _ => return None,
            };
            ("Blyss", hex(&p[4..6]), button)
        }
        _ => return None,
    })
}

fn security(p: &[u8]) -> Option<Heard> {
    let id = match p[2] {
        0..=2 => hex(&[p[4], p[6]]),
        3 | 9 => hex(&p[4..6]),
        _ => hex(&p[4..7]),
    };
    let reference = format!("{SECURITY:02x}{:02x}-{id}", p[2]);
    let (status, battery) = (p[7] & 0x7f, battery(p[8]));
    let (kind, traits, field, name, v): (_, &'static [&'static str], _, _, _) = match p[2] {
        0 | 4 => ("sensor.contact", &["sensor.contact@1"], "open", "Ouverture", matches!(status, 2 | 3)),
        1 | 5 => ("sensor.motion", &["sensor.motion@1"], "motion", "Mouvement", matches!(status, 2..=4)),
        3 | 9 | 10 => ("sensor.smoke", &["sensor.smoke@1"], "smoke", "Fumée", status == 6),
        2 => {
            let button = match status {
                6 => "Panique",
                9 | 10 => "Armer",
                11 | 12 => "Armer (présent)",
                13 => "Désarmer",
                _ => return None,
            };
            return Some(Heard::Press { reference, name: format!("Télécommande d'alarme {id}"), button: button.into() });
        }
        _ => return None,
    };
    Some(Heard::Measures(vec![Said { reference, kind, traits, name: format!("{name} {id}"), state: state(&[(field, json!(v)), ("battery", battery)]) }]))
}

pub fn heard(p: &[u8]) -> Option<Heard> {
    if p.len() < 5 {
        return None;
    }
    if let Some((brand, address, button)) = pressed(p) {
        return Some(Heard::Press { reference: format!("{:02x}{:02x}-{address}", p[1], p[2]), name: format!("Télécommande {brand} {address}"), button });
    }
    let least = match p[1] {
        SECURITY | 0x50 | 0x51 => 9,
        0x52 => 11,
        0x54 | 0x59 => 14,
        0x55 => 12,
        0x56 => 17,
        0x57 => 10,
        0x5a => 18,
        0x5b => 20,
        _ => return None,
    };
    if p.len() < least {
        return None;
    }
    if p[1] == SECURITY {
        return security(p);
    }
    let id = hex(&p[4..6]);
    let (base, name) = (format!("{:02x}{:02x}-{id}", p[1], p[2]), format!("{} {id}", model(p[1], p[2])));
    let charge = battery(p[least - 1]);
    let mut out = vec![];
    let climate = |pairs: &[(&str, Value)]| Said { reference: base.clone(), kind: "sensor", traits: ENVIRONMENT, name: name.clone(), state: state(pairs) };
    let measure = |part: &str, what: &str, v: f64, unit: &str| Said {
        reference: format!("{base}/{part}"),
        kind: "sensor",
        traits: SENSOR,
        name: format!("{name} – {what}"),
        state: state(&[("value", json!((v * 1000.0).round() / 1000.0)), ("unit", json!(unit))]),
    };
    match p[1] {
        0x50 => out.push(climate(&[("temperature", json!(temperature(&p[6..8]))), ("battery", charge)])),
        0x51 => out.push(climate(&[("humidity", json!(p[6])), ("battery", charge)])),
        0x52 => out.push(climate(&[("temperature", json!(temperature(&p[6..8]))), ("humidity", json!(p[8])), ("battery", charge)])),
        0x54 => {
            out.push(climate(&[("temperature", json!(temperature(&p[6..8]))), ("humidity", json!(p[8])), ("pressure", json!(uint(&[p[10] & 0x7f, p[11]]))), ("battery", charge)]))
        }
        0x55 => {
            if let Some(by) = [(1, 1.0), (2, 100.0)].iter().find(|(s, _)| *s == p[2]).map(|(_, by)| by) {
                out.push(measure("rate", "pluie (intensité)", uint(&p[6..8]) as f64 / by, "mm/h"));
            }
            // The others count tips, whose size they do not give.
            if !matches!(p[2], 6 | 8..=10) {
                out.push(measure("total", "pluie (cumul)", tenths(&p[8..11]), "mm"));
            }
        }
        0x56 => {
            if p[2] == 4 {
                out.push(climate(&[("temperature", json!(temperature(&p[12..14]))), ("battery", charge)]));
            }
            if p[2] != 5 {
                out.push(measure("wind", "vent", tenths(&p[8..10]) * 3.6, "km/h"));
            }
            out.push(measure("gust", "rafales", tenths(&p[10..12]) * 3.6, "km/h"));
            if p[2] != 8 {
                out.push(measure("direction", "direction du vent", uint(&p[6..8]) as f64, "°"));
            }
        }
        0x57 => out.push(measure("uv", "indice UV", tenths(&p[6..7]), "")),
        0x59 | 0x5b => {
            for (i, at) in [7, 9, 11].iter().enumerate() {
                out.push(measure(&format!("clamp{}", i + 1), &format!("pince {}", i + 1), tenths(&p[*at..at + 2]), "A"));
            }
        }
        _ => {
            let mut s = state(&[("power", json!(uint(&p[7..11])))]);
            // Its counter, sent now and then by the CM180, is in 1/223.666 Wh.
            let counted = p[2] == 1 || p[6] == 0;
            if counted {
                s.insert("energy_in".into(), json!((uint(&p[11..17]) as f64 / 223.666).round() / 1000.0));
            }
            out.push(Said { reference: base.clone(), kind: "energy.meter", traits: &["energy.power@1", "energy.meter@1"], name: name.clone(), state: s });
        }
    }
    (!out.is_empty()).then_some(Heard::Measures(out))
}
