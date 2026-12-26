//! A product paired with the KLF 200: what it is, and where it stands.

use breezone_module_sdk::{device, json, DeviceInfo, State};

/// `C800`, 100 %: closed for an opening, off for a light or a switch.
pub const FULL: u16 = 0xc800;
const UNKNOWN: u8 = 50;
const EXECUTING: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// The kind shown, and whether its slats turn.
    Cover(&'static str, bool),
    Dimmer,
    Light,
    Switch,
}

/// The type and the subtype together, as the frames give them.
fn kind(t: u16) -> Option<Kind> {
    Some(match t {
        0x0080 | 0x0600 | 0x0601 | 0x0340 | 0x0740 => Kind::Cover("shutter", false),
        0x0040 | 0x00c0 | 0x0280 | 0x0200 => Kind::Cover("blind", false),
        0x0081 | 0x0082 | 0x0440 | 0x0480 => Kind::Cover("blind", true),
        0x0100 | 0x0101 => Kind::Cover("window", false),
        0x0140 | 0x017a => Kind::Cover("garage", false),
        0x01c0 | 0x01fa => Kind::Cover("gate", false),
        0x0400 | 0x0401 => Kind::Cover("awning", false),
        0x04c0 => Kind::Cover("curtain", false),
        0x0180 | 0x0540 => Kind::Dimmer,
        0x01ba => Kind::Light,
        0x03c0 => Kind::Switch,
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: u8,
    pub name: String,
    pub kind: Kind,
    /// A window which closes by itself under the rain.
    pub rain_sensor: bool,
    state: u8,
    current: u16,
    target: u16,
    pub raining: Option<bool>,
    /// The slats as they were asked: the KLF 200 never says where they are.
    pub slats: Option<u8>,
}

fn word(p: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([p[at], p[at + 1]])
}

/// The 64 bytes of a name.
pub fn name(p: &[u8]) -> String {
    String::from_utf8_lossy(p.split(|b| *b == 0).next().unwrap_or_default()).trim().to_string()
}

/// Of a raw position, from 0 to 100; nothing for « unknown » and the other special values.
fn percent(raw: u16) -> Option<u8> {
    (raw <= FULL).then(|| (f64::from(raw) / 512.0).round() as u8)
}

/// Opened, or lit, as Breezone counts.
pub fn raw(opened: f64) -> u16 {
    ((100.0 - opened.clamp(0.0, 100.0)) * 512.0).round() as u16
}

impl Node {
    /// From a frame of the list; `None`: nothing to drive.
    pub fn read(p: &[u8]) -> Option<Node> {
        if p.len() < 89 {
            return None;
        }
        let (t, id) = (word(p, 69), p[0]);
        let name = Some(name(&p[4..68])).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("VELUX {}", id + 1));
        Some(Node { id, name, kind: kind(t)?, rain_sensor: t == 0x0101, state: p[84], current: word(p, 85), target: word(p, 87), raining: None, slats: None })
    }

    pub fn moved(&mut self, p: &[u8]) {
        if p.len() >= 6 {
            (self.state, self.current, self.target) = (p[1], word(p, 2), word(p, 4));
        }
    }

    pub fn sent(&mut self, target: u16) {
        self.target = target;
    }

    pub fn parts(&self) -> Vec<(DeviceInfo, State)> {
        let id = self.id;
        let mut s = State::new();
        let at = percent(self.current).map(|p| 100 - p);
        let mut out = vec![];
        match self.kind {
            Kind::Cover(kind, slats) => {
                let target = percent(self.target).map(|p| 100 - p);
                // Not told until it first moves: neither open nor closed.
                s.insert("position".into(), json!(at.or(target).unwrap_or(UNKNOWN)));
                if let Some(target) = target {
                    s.insert("target".into(), json!(target));
                }
                let moving = match (self.state == EXECUTING, at, target) {
                    (true, Some(at), Some(to)) if to > at => "opening",
                    (true, Some(at), Some(to)) if to < at => "closing",
                    _ => "stopped",
                };
                s.insert("moving".into(), json!(moving));
                s.insert("stoppable".into(), json!(true));
                out.push((device(format!("node{id}"), kind, &["cover.position@1"], self.name.clone()), s));
                if slats {
                    let s = State::from_iter([
                        ("value".into(), json!(self.slats.unwrap_or(UNKNOWN))),
                        ("min".into(), json!(0)),
                        ("max".into(), json!(100)),
                        ("step".into(), json!(1)),
                        ("unit".into(), json!("%")),
                    ]);
                    out.push((device(format!("node{id}/slats"), "other", &["generic.number@1"], format!("{} – lames", self.name)), s));
                }
            }
            Kind::Dimmer | Kind::Light => {
                s.insert("on".into(), json!(at.is_some_and(|at| at > 0)));
                if let Some(at) = at.filter(|at| *at > 0 && self.kind == Kind::Dimmer) {
                    s.insert("brightness".into(), json!(at));
                }
                out.push((device(format!("node{id}"), "light", &["light@1"], self.name.clone()), s));
            }
            Kind::Switch => {
                s.insert("on".into(), json!(at.is_some_and(|at| at > 0)));
                out.push((device(format!("node{id}"), "switch.relay", &["switch.relay@1"], self.name.clone()), s));
            }
        }
        if let Some(r) = self.raining {
            let s = State::from_iter([("code".into(), json!(if r { "yes" } else { "no" })), ("text".into(), json!(if r { "Oui" } else { "Non" }))]);
            out.push((device(format!("node{id}/rain"), "sensor", &["generic.sensor@1"], format!("{} – pluie", self.name)), s));
        }
        out
    }
}
