//! ESPSomfy RTS, a controller of Somfy RTS motors, on the local network (HTTP, port 8081):
//!
//!   GET /discovery → {serverId, hostname, version, model, shades: […], groups: […]}
//!   PUT /shadeCommand {shadeId, command | target} · /tiltCommand · /groupCommand
//!
//! RTS motors say nothing back: the positions are those the controller works out by time. Its
//! positions tell how far down a cover is (100: closed), an awning how far out it is.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use std::cell::RefCell;

const PORT: u16 = 8081;
const TIMEOUT_MS: u32 = 8_000;
const AWNING: i64 = 3;
/// Garage doors and gates with one button: each press starts, stops or turns back.
const ONE_BUTTON: [i64; 4] = [5, 14, 15, 16];
const DRY_CONTACT: i64 = 9;
/// A dry contact with an order for on and one for off.
const DRY_CONTACT_TWO: i64 = 10;
const TILT_ONLY: i64 = 3;

#[derive(Clone, Debug, PartialEq)]
struct Shade {
    id: i64,
    name: String,
    kind: i64,
    tilt: i64,
    flip: bool,
    position: f64,
    target: Option<f64>,
    direction: i64,
    tilt_position: f64,
}

impl Shade {
    fn read(v: &Value) -> Option<Shade> {
        let n = |k: &str| v[k].as_f64();
        let i = |k: &str| v[k].as_i64().unwrap_or(0);
        let id = v["shadeId"].as_i64().filter(|id| (1..255).contains(id))?;
        let tilt = i("tiltType");
        Some(Shade {
            id,
            name: name(&v["name"], || format!("Volet {id}")),
            kind: v["shadeType"].as_i64().unwrap_or(0),
            tilt,
            flip: v["flipPosition"] == true,
            position: n("position").unwrap_or(0.0).clamp(0.0, 100.0),
            target: n("target").filter(|t| (0.0..=100.0).contains(t)),
            direction: if tilt == TILT_ONLY { i("tiltDirection") } else { i("direction") },
            tilt_position: n("tiltPosition").unwrap_or(0.0).clamp(0.0, 100.0),
        })
    }

    /// How open, from the position of the controller; and back, the same way.
    fn openness(&self, position: f64) -> i64 {
        let open = if self.flip { position } else { 100.0 - position };
        (if self.kind == AWNING { 100.0 - open } else { open }).round() as i64
    }

    fn slats(&self, position: f64) -> i64 {
        (if self.flip { position } else { 100.0 - position }).round() as i64
    }

    fn contact(&self) -> bool {
        matches!(self.kind, DRY_CONTACT | DRY_CONTACT_TWO)
    }

    /// A motor for the height and slats that turn.
    fn has_slats(&self) -> bool {
        matches!(self.tilt, 1 | 2 | 4)
    }

    fn open(&self) -> i64 {
        if self.tilt == TILT_ONLY {
            self.slats(self.tilt_position)
        } else {
            self.openness(self.position)
        }
    }

    fn moving(&self) -> &'static str {
        // The controller tells up (-1) and down (1): an awning opens going down.
        let opens = if self.kind == AWNING { 1 } else { -1 };
        match self.direction {
            0 => "stopped",
            d if d.signum() == opens => "opening",
            _ => "closing",
        }
    }

    fn cover(&self) -> State {
        let mut s = State::new();
        s.insert("position".into(), json!(self.open()));
        if let Some(t) = self.target.filter(|_| self.tilt != TILT_ONLY) {
            s.insert("target".into(), json!(self.openness(t)));
        }
        s.insert("moving".into(), json!(self.moving()));
        s.insert("stoppable".into(), json!(true));
        s
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Group {
    id: i64,
    name: String,
    shades: Vec<i64>,
}

fn name(v: &Value, or: impl FnOnce() -> String) -> String {
    v.as_str().map(str::trim).filter(|n| !n.is_empty()).map_or_else(or, str::to_string)
}

fn group(v: &Value) -> Option<Group> {
    let id = v["groupId"].as_i64().filter(|id| (1..255).contains(id))?;
    let linked = v["linkedShades"].as_array().or_else(|| v["shades"].as_array());
    let shades = linked.into_iter().flatten().filter_map(|s| s.as_i64().or_else(|| s["shadeId"].as_i64())).collect();
    Some(Group { id, name: name(&v["name"], || format!("Groupe {id}")), shades })
}

pub struct EspSomfy {
    base: String,
    id: Option<String>,
    shades: RefCell<Vec<Shade>>,
    groups: RefCell<Vec<Group>>,
}

/// `http://{host}:8081`, or the port typed.
fn base(typed: &str) -> Option<String> {
    let h = typed.trim().trim_start_matches("http://").trim_end_matches('/');
    let (name, port) = h.split_once(':').map_or((h, Some(PORT)), |(n, p)| (n, p.parse().ok()));
    let good = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    port.filter(|_| good).map(|p| format!("http://{name}:{p}"))
}

fn unknown(reference: &str) -> Error {
    Error::Invalid(format!("{reference}: unknown on this controller"))
}

impl EspSomfy {
    fn discovery(&self) -> Result<Value> {
        let a = host::request("GET", &format!("{}/discovery", self.base), &[], None, TIMEOUT_MS)?;
        let v = a.json().unwrap_or(Value::Null);
        if a.status != 200 || !v["shades"].is_array() {
            return Err(Error::Invalid("cette adresse ne répond pas comme un boîtier ESPSomfy RTS".into()));
        }
        let id = v["serverId"].as_str().unwrap_or_default();
        if let Some(expected) = self.id.as_ref().filter(|e| !id.is_empty() && *e != id) {
            return Err(Error::Unreachable(format!("{} is now another controller ({id}, not {expected}): give its new address", self.base)));
        }
        *self.shades.borrow_mut() = v["shades"].as_array().into_iter().flatten().filter_map(Shade::read).collect();
        *self.groups.borrow_mut() = v["groups"].as_array().into_iter().flatten().filter_map(group).collect();
        Ok(v)
    }

    fn command(&self, path: &str, body: &Value) -> Result<()> {
        let a = host::request("PUT", &format!("{}/{path}", self.base), &[("Content-Type", "application/json")], Some(body.to_string().as_bytes()), TIMEOUT_MS)?;
        let v: Value = serde_json::from_slice(&a.body).unwrap_or(Value::Null);
        if a.status != 200 || v["status"] == "ERROR" {
            let said = v["desc"].as_str().map_or_else(|| format!("HTTP {}", a.status), str::to_string);
            return Err(Error::Invalid(format!("ESPSomfy RTS: {said}")));
        }
        host::changed();
        Ok(())
    }

    fn members(&self, g: &Group) -> Vec<Shade> {
        self.shades.borrow().iter().filter(|s| g.shades.contains(&s.id) && !s.contact()).cloned().collect()
    }

    /// The covers of a group together: their mean opening.
    fn together(&self, g: &Group) -> Option<State> {
        let all = self.members(g);
        let n = i64::try_from(all.len()).ok().filter(|n| *n > 0)?;
        let mut s = State::new();
        s.insert("position".into(), json!(all.iter().map(Shade::open).sum::<i64>() / n));
        let moving = all.iter().map(Shade::moving).find(|m| *m != "stopped").unwrap_or("stopped");
        s.insert("moving".into(), json!(moving));
        s.insert("stoppable".into(), json!(true));
        Some(s)
    }

    fn move_shade(&self, s: &Shade, open: i64) -> Result<()> {
        if ONE_BUTTON.contains(&s.kind) {
            // Pressed only when it is not already there: the button would turn it back.
            let wanted = if open >= 50 { 100 } else { 0 };
            if s.direction == 0 && s.open() == wanted {
                return Ok(());
            }
            return self.command("shadeCommand", &json!({"shadeId": s.id, "command": "toggle"}));
        }
        if s.tilt == TILT_ONLY {
            return self.command("tiltCommand", &json!({"shadeId": s.id, "target": s.slats(open as f64)}));
        }
        let body = match open {
            // To the end stop, whatever position the controller believes in.
            0 | 100 => json!({"shadeId": s.id, "command": if (open == 100) == (s.kind == AWNING) { "down" } else { "up" }}),
            _ => json!({"shadeId": s.id, "target": s.openness(open as f64)}),
        };
        self.command("shadeCommand", &body)
    }

    fn stop_shade(&self, s: &Shade) -> Result<()> {
        // « My » sends a motor at rest to its favourite position.
        if s.direction == 0 {
            return Ok(());
        }
        let command = if ONE_BUTTON.contains(&s.kind) { "toggle" } else { "my" };
        self.command("shadeCommand", &json!({"shadeId": s.id, "command": command}))
    }

    fn act_group(&self, g: &Group, action: &str, open: Option<i64>) -> Result<()> {
        let members = self.members(g);
        match (action, open) {
            ("stop", _) if members.iter().all(|s| s.direction == 0) => Ok(()),
            ("stop", _) => self.command("groupCommand", &json!({"groupId": g.id, "command": "my"})),
            // One order for all: they start together.
            ("set", Some(open @ (0 | 100))) if members.iter().all(|s| s.kind != AWNING && s.tilt != TILT_ONLY && !ONE_BUTTON.contains(&s.kind)) => {
                self.command("groupCommand", &json!({"groupId": g.id, "command": if open == 100 { "up" } else { "down" }}))
            }
            ("set", Some(open)) => members.iter().try_for_each(|s| self.move_shade(s, open)),
            _ => Err(Error::Unsupported(format!("group: {action}"))),
        }
    }
}

impl Driver for EspSomfy {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let base = config["host"].as_str().and_then(base).ok_or_else(|| Error::Invalid("invalid address".into()))?;
        Ok(EspSomfy { base, id: config["device_id"].as_str().filter(|s| !s.is_empty()).map(str::to_string), shades: RefCell::default(), groups: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let v = self.discovery()?;
        let mut devices = vec![];
        for s in self.shades.borrow().iter() {
            let id = format!("shade-{}", s.id);
            if s.contact() {
                devices.push(device(id, "generic.switch", &["generic.switch@1"], s.name.clone()));
                continue;
            }
            devices.push(device(id, "shutter", &["cover.position@1"], s.name.clone()));
            if s.has_slats() {
                devices.push(device(format!("tilt-{}", s.id), "other", &["generic.number@1"], format!("{} – lamelles", s.name)));
            }
        }
        for g in self.groups.borrow().iter().filter(|g| self.together(g).is_some()) {
            devices.push(device(format!("group-{}", g.id), "shutter", &["cover.position@1"], g.name.clone()));
        }
        Ok(Described {
            model: "ESPSomfy RTS".into(),
            firmware: v["version"].as_str().map(str::to_string),
            identity: v["serverId"].as_str().filter(|s| !s.is_empty()).map(|s| format!("espsomfy-{s}")),
            devices,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.discovery()?;
        let one = |k: &str, v: Value| State::from_iter([(k.to_string(), v)]);
        let mut out = vec![];
        for s in self.shades.borrow().iter() {
            if s.contact() {
                out.push((format!("shade-{}", s.id), one("on", json!(s.position > 0.0))));
                continue;
            }
            out.push((format!("shade-{}", s.id), s.cover()));
            if s.has_slats() {
                let mut t = one("value", json!(s.slats(s.tilt_position)));
                for (k, v) in [("min", json!(0)), ("max", json!(100)), ("step", json!(1)), ("unit", json!("%"))] {
                    t.insert(k.into(), v);
                }
                out.push((format!("tilt-{}", s.id), t));
            }
        }
        for g in self.groups.borrow().iter() {
            if let Some(s) = self.together(g) {
                out.push((format!("group-{}", g.id), s));
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        // What it does now: a button pressed at the wrong time closes what was to open.
        self.discovery()?;
        let (what, id) = reference.split_once('-').and_then(|(w, i)| Some((w, i.parse::<i64>().ok()?))).ok_or_else(|| unknown(reference))?;
        let percent = |k: &str| params.get(k).and_then(Value::as_f64).map(|p| p.round().clamp(0.0, 100.0) as i64);
        if what == "group" {
            let g = self.groups.borrow().iter().find(|g| g.id == id).cloned().ok_or_else(|| unknown(reference))?;
            return self.act_group(&g, action, percent("position"));
        }
        let s = self.shades.borrow().iter().find(|s| s.id == id).cloned().ok_or_else(|| unknown(reference))?;
        let nothing = || Error::Invalid("nothing to change".into());
        match (what, trait_name, action) {
            ("shade", "cover.position", "set") => self.move_shade(&s, percent("position").ok_or_else(nothing)?),
            ("shade", "cover.position", "stop") => self.stop_shade(&s),
            ("shade", "generic.switch", "set") => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(nothing)?;
                let command = match s.kind {
                    DRY_CONTACT_TWO if on => "up",
                    DRY_CONTACT_TWO => "down",
                    _ if on == (s.position > 0.0) => return Ok(()),
                    _ => "toggle",
                };
                self.command("shadeCommand", &json!({"shadeId": id, "command": command}))
            }
            ("tilt", "generic.number", "set") => {
                let open = percent("value").ok_or_else(nothing)?;
                self.command("tiltCommand", &json!({"shadeId": id, "target": s.slats(open as f64)}))
            }
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        announced?;
        let me = EspSomfy::open(json!({"host": host_}), None).ok()?;
        let v = me.discovery().ok()?;
        Some(Found {
            model: format!("ESPSomfy RTS · {}", v["hostname"].as_str().unwrap_or(host_)),
            device_id: v["serverId"].as_str().map(str::to_string),
            firmware: v["version"].as_str().map(str::to_string),
            ..Found::default()
        })
    }
}

module!(EspSomfy);
