//! What a Freebox Delta drives: its tiles (`/home/tileset/all`), several of which may be of one
//! device (`node_id`), each with its endpoints (`data`). An endpoint without `ui` is the box's own.

use breezone_module_sdk::{device, json, DeviceInfo, Map, State, Value};
use std::collections::BTreeMap;

/// The ways to arm, as the box names them, and how they are shown.
const ALARM: [(&str, &str); 3] = [("off", "Désactivée"), ("alarm1", "Alarme principale"), ("alarm2", "Alarme secondaire")];

/// What it shows while it rings: not a way to arm it.
const ALERT: &str = "Alerte";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Contact,
    Motion,
    Shutter,
    Alarm,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub id: i64,
    name: String,
    kind: Kind,
    /// By name: the number of the endpoint and its value.
    data: BTreeMap<String, (i64, Value)>,
}

fn tiles(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

pub fn nodes(v: &Value) -> Vec<Node> {
    let mut all: BTreeMap<i64, Vec<&Value>> = BTreeMap::new();
    for t in tiles(v) {
        if let Some(id) = t["node_id"].as_i64() {
            all.entry(id).or_default().push(t);
        }
    }
    all.into_iter()
        .filter_map(|(id, tiles)| {
            let mut data = BTreeMap::new();
            let mut opening = false;
            for d in tiles.iter().flat_map(|t| t["data"].as_array().into_iter().flatten()).filter(|d| d["ui"].is_object()) {
                if let (Some(name), Some(ep)) = (d["name"].as_str(), d["ep_id"].as_i64()) {
                    opening |= name == "trigger" && d["label"] == "État";
                    data.entry(name.to_string()).or_insert((ep, d["value"].clone()));
                }
            }
            let any = |k: &str, wanted: &[&str]| tiles.iter().any(|t| t[k].as_str().is_some_and(|s| wanted.contains(&s)));
            let kind = if any("type", &["alarm_control"]) {
                Kind::Alarm
            } else if any("type", &["alarm_sensor"]) && data.contains_key("trigger") {
                // A door contact and a motion detector both have a `trigger`.
                if any("action", &["dws", "door"]) || opening {
                    Kind::Contact
                } else {
                    Kind::Motion
                }
            } else if any("action", &["store", "store_slider"]) || any("type", &["basic_shutter", "shutter"]) {
                data.contains_key("position").then_some(Kind::Shutter)?
            } else {
                return None;
            };
            let name = tiles.iter().filter_map(|t| t["label"].as_str()).map(str::trim).find(|l| !l.is_empty()).map_or_else(|| format!("Freebox {id}"), str::to_string);
            Some(Node { id, name, kind, data })
        })
        .collect()
}

/// The kinds of the tiles, for the diagnostic.
pub fn kinds(v: &Value) -> Value {
    json!(tiles(v)
        .map(|t| {
            let ends: Vec<&str> = t["data"].as_array().into_iter().flatten().filter(|d| d["ui"].is_object()).filter_map(|d| d["name"].as_str()).collect();
            json!({"type": t["type"], "action": t["action"], "endpoints": ends})
        })
        .collect::<Vec<_>>())
}

impl Node {
    pub fn reference(&self) -> String {
        format!("node:{}", self.id)
    }

    pub fn device(&self) -> DeviceInfo {
        let (kind, one) = match self.kind {
            Kind::Contact => ("sensor", "sensor.contact@1"),
            Kind::Motion => ("sensor", "sensor.motion@1"),
            Kind::Shutter => ("cover.position", "cover.position@1"),
            Kind::Alarm => ("other", "generic.select@1"),
        };
        device(self.reference(), kind, &[one], self.name.clone())
    }

    fn value(&self, name: &str) -> &Value {
        self.data.get(name).map_or(&Value::Null, |(_, v)| v)
    }

    /// `None` until the box has heard it.
    pub fn state(&self) -> Option<State> {
        let mut s = Map::new();
        match self.kind {
            // `trigger` is false when the door is open, or when something moves.
            Kind::Contact => s.insert("open".into(), json!(!self.value("trigger").as_bool()?)),
            Kind::Motion => s.insert("motion".into(), json!(!self.value("trigger").as_bool()?)),
            // 100 is closed for the box.
            Kind::Shutter => {
                s.insert("stoppable".into(), json!(self.data.contains_key("stop")));
                s.insert("position".into(), json!(100 - self.value("position").as_f64()?.round().clamp(0.0, 100.0) as i64))
            }
            Kind::Alarm => {
                let state = self.value("state").as_str()?;
                let mut options: Vec<&str> = self.ways().map(|(_, n)| *n).collect();
                let value = match ALARM.iter().find(|(k, _)| *k != "off" && state.starts_with(k)) {
                    Some((_, n)) => *n,
                    None if state == "alert" => {
                        options.push(ALERT);
                        ALERT
                    }
                    None => ALARM[0].1,
                };
                s.insert("options".into(), json!(options));
                s.insert("value".into(), json!(value))
            }
        };
        if matches!(self.kind, Kind::Contact | Kind::Motion) {
            if let Some(b) = self.value("battery_warning").as_f64() {
                s.insert("battery".into(), json!(b));
            }
        }
        Some(s)
    }

    fn ways(&self) -> impl Iterator<Item = &'static (&'static str, &'static str)> + '_ {
        ALARM.iter().filter(|(k, _)| self.data.contains_key(*k))
    }

    /// The endpoint a command writes, and its value.
    pub fn command(&self, trait_name: &str, action: &str, params: &State) -> Option<(i64, Value)> {
        let end = |name: &str| self.data.get(name).map(|(e, _)| *e);
        match (self.kind, trait_name, action) {
            (Kind::Shutter, "cover.position", "set") => Some((end("position")?, json!(100 - params.get("position")?.as_i64()?.clamp(0, 100)))),
            (Kind::Shutter, "cover.position", "stop") => Some((end("stop")?, Value::Null)),
            (Kind::Alarm, "generic.select", "set") => {
                let wanted = params.get("value")?.as_str()?;
                let (k, _) = self.ways().find(|(_, n)| *n == wanted)?;
                Some((end(k)?, Value::Null))
            }
            _ => None,
        }
    }
}
