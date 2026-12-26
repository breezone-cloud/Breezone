//! What a telegram means, by the profile of its emitter (« EEP »: `A5-04-01`…).

use crate::esp3::{Telegram, FOUR_BYTES, ONE_BYTE, RPS, VARIABLE};
use breezone_module_sdk::{json, State, Value};

pub type Profile = (u8, u8, u8);

/// A part of what an emitter measures: its suffix, its kind, its trait, its label, its state.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub part: &'static str,
    pub kind: &'static str,
    pub of: &'static str,
    pub label: &'static str,
    pub state: State,
}

pub const HANDLE: Profile = (RPS, 0x10, 0);
pub const ROCKER: Profile = (RPS, 2, 1);
pub const CONTACT: Profile = (ONE_BYTE, 0, 1);

pub fn parse(text: &str) -> Option<Profile> {
    let mut n = text.trim().split('-').map(|p| u8::from_str_radix(p, 16).ok());
    let p = (n.next()??, n.next()??, n.next()??);
    n.next().is_none().then_some(p)
}

pub fn text(p: Profile) -> String {
    format!("{:02X}-{:02X}-{:02X}", p.0, p.1, p.2)
}

/// The profile an emitter tells when its learning button is pressed.
pub fn taught(t: &Telegram) -> Option<Profile> {
    let [a, b, _, d] = t.payload[..] else { return None };
    (t.rorg == FOUR_BYTES && d & 0x08 == 0 && d & 0x80 != 0).then_some((FOUR_BYTES, a >> 2, (a & 3) << 5 | b >> 3))
}

/// Whether the telegram only teaches: it has no measure.
pub fn teaches(t: &Telegram) -> bool {
    match (t.rorg, &t.payload[..]) {
        (FOUR_BYTES, [.., d]) | (ONE_BYTE, [d]) => d & 0x08 == 0,
        _ => false,
    }
}

pub fn name(p: Profile) -> &'static str {
    match p {
        (RPS, 0x10, _) => "Poignée de fenêtre",
        (RPS, 5, 1) | (FOUR_BYTES, 0x30, _) => "Détecteur d'eau",
        (RPS, 5, _) => "Détecteur de fumée",
        (RPS, ..) => "Interrupteur",
        (ONE_BYTE, ..) | (FOUR_BYTES, 0x14, _) => "Contact",
        (FOUR_BYTES, 6, _) => "Capteur de lumière",
        (FOUR_BYTES, 7 | 8, _) => "Détecteur de mouvement",
        (FOUR_BYTES, 9, _) => "Capteur de CO2",
        (FOUR_BYTES, 0x12, _) => "Compteur",
        (FOUR_BYTES, 0x13, _) => "Station météo",
        (VARIABLE, 1, _) => "Module",
        (VARIABLE, 5, _) => "Volet",
        (VARIABLE, 0x14, _) => "Capteur",
        _ => "Sonde de température",
    }
}

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    (v * f).round() / f
}

/// The bits from `at` over `size`, the first one being the highest of the first byte.
fn bits(p: &[u8], at: usize, size: usize) -> Option<u32> {
    (at + size <= p.len() * 8).then(|| (at..at + size).fold(0, |v, i| v << 1 | u32::from(p[i / 8] >> (7 - i % 8) & 1)))
}

/// The range of the temperature sensors `A5-02`.
fn range(kind: u8) -> Option<(f64, f64)> {
    let k = f64::from(kind);
    match kind {
        0x01..=0x0b => Some((k * 10.0 - 50.0, k * 10.0 - 10.0)),
        0x10..=0x1b => Some(((k - 16.0) * 10.0 - 60.0, (k - 16.0) * 10.0 + 20.0)),
        0x20 => Some((-10.0, 41.2)),
        0x30 => Some((-40.0, 62.3)),
        _ => None,
    }
}

fn environment(pairs: Vec<(&str, f64)>) -> Said {
    let state = pairs.into_iter().map(|(k, v)| (k.to_string(), json!(round(v, 1)))).collect();
    Said { part: "", kind: "sensor", of: "environment.sensor@1", label: "", state }
}

fn detector(kind: &'static str, field: &str, on: bool) -> Said {
    let of = match kind {
        "sensor.contact" => "sensor.contact@1",
        "sensor.motion" => "sensor.motion@1",
        "sensor.smoke" => "sensor.smoke@1",
        _ => "sensor.leak@1",
    };
    Said { part: "", kind, of, label: "", state: State::from_iter([(field.to_string(), json!(on))]) }
}

fn at(said: Said, part: &'static str, label: &'static str) -> Said {
    Said { part, label, ..said }
}

fn measure(part: &'static str, label: &'static str, value: Value, unit: &str) -> Said {
    let key = if value.is_number() { "value" } else { "text" };
    let mut state = State::from_iter([(key.to_string(), value)]);
    if !unit.is_empty() {
        state.insert("unit".into(), json!(unit));
    }
    Said { part, kind: "sensor", of: "generic.sensor@1", label, state }
}

pub fn read(profile: Profile, t: &Telegram) -> Vec<Said> {
    if t.rorg != profile.0 || teaches(t) {
        return vec![];
    }
    let p = &t.payload[..];
    let byte = |i: usize| p.get(i).copied().map_or(0.0, f64::from);
    // From 0 to 250, over the range given.
    let scaled = |i: usize, most: f64| byte(i).min(250.0) * most / 250.0;
    match (profile, p) {
        (HANDLE, [d]) => match d >> 4 {
            0xf => vec![detector("sensor.contact", "open", false), measure("position", "position", json!("fermée"), "")],
            0xc | 0xe => vec![detector("sensor.contact", "open", true), measure("position", "position", json!("ouverte"), "")],
            0xd => vec![detector("sensor.contact", "open", true), measure("position", "position", json!("basculée"), "")],
            _ => vec![],
        },
        ((RPS, 5, 1), [d]) => vec![detector("sensor.leak", "leak", *d == 0x11)],
        ((RPS, 5, _), [d]) => vec![detector("sensor.smoke", "smoke", *d == 0x10)],
        ((ONE_BYTE, ..), [d]) => vec![detector("sensor.contact", "open", d & 1 == 0)],
        ((FOUR_BYTES, 2, kind), [_, b, c, _]) => {
            let Some((low, high)) = range(kind) else { return vec![] };
            let (v, most) = if kind >= 0x20 { (f64::from(u16::from_be_bytes([b & 3, *c])), 1023.0) } else { (byte(2), 255.0) };
            vec![environment(vec![("temperature", high - v * (high - low) / most)])]
        }
        ((FOUR_BYTES, 4, kind), [a, b, c, d]) => vec![match kind {
            1 | 2 => {
                let t = if kind == 1 { scaled(2, 40.0) } else { scaled(2, 80.0) - 20.0 };
                let mut pairs = vec![("humidity", scaled(1, 100.0))];
                if kind == 2 || d & 2 != 0 {
                    pairs.push(("temperature", t));
                }
                environment(pairs)
            }
            _ => environment(vec![("humidity", f64::from(*a) * 100.0 / 255.0), ("temperature", f64::from(u16::from_be_bytes([b & 3, *c])) * 80.0 / 1023.0 - 20.0)]),
        }],
        ((FOUR_BYTES, 6, kind @ (1 | 2)), [_, _, _, d]) => {
            // Two ranges; a bit tells which one is measured.
            let near = d & 1 != 0;
            let lux = match (kind, near) {
                (1, true) => 300.0 + byte(1) * 29_700.0 / 255.0,
                (1, false) => 600.0 + byte(2) * 59_400.0 / 255.0,
                (_, true) => byte(1) * 2.0,
                (_, false) => byte(2) * 4.0,
            };
            vec![environment(vec![("illuminance", lux)])]
        }
        ((FOUR_BYTES, 7, kind), [_, b, c, d]) => {
            // 1: a number above 127; the others: a bit.
            let on = if kind == 1 { *c >= 128 } else { *d & 0x80 != 0 };
            let mut out = vec![detector("sensor.motion", "motion", on)];
            if kind == 3 {
                out.push(at(environment(vec![("illuminance", f64::from(u16::from_be_bytes([*b, *c]) >> 6))]), "light", "luminosité"));
            }
            out
        }
        ((FOUR_BYTES, 8, kind @ 1..=3), [_, _, _, d]) => {
            let (lux, low, high) = [(2.0, 0.0, 51.0), (4.0, 0.0, 51.0), (6.0, -30.0, 50.0)][usize::from(kind) - 1];
            vec![
                detector("sensor.motion", "motion", d & 2 == 0),
                at(environment(vec![("illuminance", byte(1) * lux), ("temperature", low + byte(2) * (high - low) / 255.0)]), "climate", "ambiance"),
            ]
        }
        ((FOUR_BYTES, 9, 4), [a, _, _, d]) => {
            let mut pairs = vec![("co2", byte(1) * 10.0)];
            if d & 4 != 0 {
                pairs.push(("humidity", f64::from(*a) / 2.0));
            }
            if d & 2 != 0 {
                pairs.push(("temperature", byte(2) * 51.0 / 255.0));
            }
            vec![environment(pairs)]
        }
        // The room panels: some have a humidity.
        ((FOUR_BYTES, 0x10, kind), [..]) if p.len() == 4 => vec![if (0x10..=0x14).contains(&kind) {
            environment(vec![("humidity", scaled(1, 100.0)), ("temperature", scaled(2, 40.0))])
        } else {
            environment(vec![("temperature", 40.0 - byte(2) * 40.0 / 255.0)])
        }],
        ((FOUR_BYTES, 0x12, 1), [a, b, c, d]) => {
            let v = f64::from(u32::from_be_bytes([0, *a, *b, *c])) / 10f64.powi(i32::from(d & 3));
            vec![if d & 4 != 0 {
                Said { part: "power", kind: "energy.meter", of: "energy.power@1", label: "puissance", state: State::from_iter([("power".to_string(), json!(round(v, 0)))]) }
            } else {
                Said { part: "", kind: "energy.meter", of: "energy.meter@1", label: "", state: State::from_iter([("energy_in".to_string(), json!(round(v, 3)))]) }
            }]
        }
        ((FOUR_BYTES, 0x13, 1), [_, _, _, d]) if d >> 4 == 1 => vec![
            environment(vec![("temperature", byte(1) * 120.0 / 255.0 - 40.0), ("illuminance", byte(0) * 999.0 / 255.0)]),
            measure("wind", "vent", json!(round(byte(2) * 70.0 / 255.0 * 3.6, 0)), "km/h"),
            Said { state: State::from_iter([("code".to_string(), json!(if d & 2 != 0 { "yes" } else { "no" }))]), ..measure("rain", "pluie", json!(0), "") },
        ],
        // Closed, tilted, open.
        ((FOUR_BYTES, 0x14, 9 | 10), [.., d]) => vec![detector("sensor.contact", "open", d & 6 != 0)],
        ((FOUR_BYTES, 0x14, _), [.., d]) => vec![detector("sensor.contact", "open", d & 1 != 0)],
        ((FOUR_BYTES, 0x30, 1), [.., c, _]) => vec![detector("sensor.leak", "leak", *c < 196)],
        ((FOUR_BYTES, 0x30, 3), [_, _, c, _]) => vec![detector("sensor.leak", "leak", c & 0x0f != 0x0f)],
        ((VARIABLE, 0x14, 0x40 | 0x41), _) => {
            let (Some(temperature), Some(humidity), Some(lux)) = (bits(p, 0, 10), bits(p, 10, 8), bits(p, 18, 17)) else { return vec![] };
            let mut out = vec![environment(vec![("temperature", f64::from(temperature) / 10.0 - 40.0), ("humidity", f64::from(humidity) / 2.0), ("illuminance", f64::from(lux))])];
            if let (0x41, Some(open)) = (profile.2, bits(p, 67, 1)) {
                out.push(at(detector("sensor.contact", "open", open == 0), "contact", "contact"));
            }
            out
        }
        _ => vec![],
    }
}

/// Which of the four buttons of a rocker switch is pressed, `None` when they are released.
pub fn pressed(t: &Telegram) -> Option<Vec<usize>> {
    let [d] = t.payload[..] else { return None };
    if t.status & 0x10 == 0 || d & 0x10 == 0 {
        return None;
    }
    let mut out = vec![usize::from(d >> 5)];
    if d & 1 != 0 {
        out.push(usize::from(d >> 1 & 7));
    }
    out.retain(|b| *b < 4);
    Some(out)
}

pub const BUTTONS: [&str; 4] = ["A bas", "A haut", "B bas", "B haut"];
