//! A device of the Ring account, and what it is for Breezone.

use breezone_module_sdk::{device, json, DeviceInfo, State, Value};

const LOUDEST: i64 = 11;
/// A motion this recent still shows.
const MOTION_FOR_S: i64 = 60;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Doorbell,
    Camera,
    Chime,
    Intercom,
}

/// The last thing a device saw.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub at: i64,
    pub ring: bool,
    pub label: &'static str,
    /// Its picture, when Ring made one.
    pub picture: Option<String>,
}

impl Event {
    /// `subtype`, `seen`: what Ring says of a motion (`human`, `package_delivery`…).
    pub fn new(at: i64, ring: bool, seen: [&Value; 2], picture: Option<String>) -> Self {
        let label = seen.iter().find_map(|v| match v.as_str()? {
            "human" | "person" => Some("Personne"),
            "vehicle" => Some("Véhicule"),
            "animal" | "pet" => Some("Animal"),
            "package_delivery" | "package" => Some("Colis"),
            _ => None,
        });
        Event { at, ring, label: if ring { "Sonnette" } else { label.unwrap_or("Mouvement") }, picture }
    }
}

#[derive(Debug, Clone)]
pub struct Unit {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    /// Someone else's, shared with this account: its settings are not ours.
    shared: bool,
    pub data: Value,
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
}

impl Unit {
    pub fn all(list: &Value) -> Vec<Unit> {
        let family = |key: &str, kind: Kind, shared: bool| -> Vec<Unit> {
            let ours = |d: &&Value| kind != Kind::Intercom || d["kind"].as_str().is_some_and(|k| k.starts_with("intercom_handset"));
            list[key].as_array().into_iter().flatten().filter(ours).filter_map(|d| Unit::from(d, kind, shared)).collect()
        };
        [
            family("doorbots", Kind::Doorbell, false),
            family("authorized_doorbots", Kind::Doorbell, true),
            family("stickup_cams", Kind::Camera, false),
            family("chimes", Kind::Chime, false),
            family("other", Kind::Intercom, false),
        ]
        .concat()
    }

    fn from(d: &Value, kind: Kind, shared: bool) -> Option<Unit> {
        let id = d["id"].as_i64()?.to_string();
        let name = d["description"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Ring").to_string();
        Some(Unit { id, kind, name, shared, data: d.clone() })
    }

    pub fn films(&self) -> bool {
        matches!(self.kind, Kind::Doorbell | Kind::Camera)
    }

    fn rings(&self) -> bool {
        matches!(self.kind, Kind::Doorbell | Kind::Intercom)
    }

    pub fn online(&self) -> bool {
        self.data["alerts"]["connection"] != "offline"
    }

    /// `None` for what runs on the mains only.
    pub fn battery(&self) -> Option<f64> {
        let health = &self.data["health"];
        let told = |k: &str| !matches!(&health[k], Value::Null | Value::Bool(false)) && number(&health[k]) != Some(0.0);
        if health.is_object() && !["battery_percentage", "battery_present", "second_battery_percentage"].iter().any(|k| told(k)) {
            return None;
        }
        ["battery_life", "battery_life_2"].iter().filter_map(|k| number(&self.data[*k])).reduce(f64::min).map(|b| b.clamp(0.0, 100.0))
    }

    pub fn on_battery(&self) -> bool {
        self.battery().is_some() && self.data["settings"]["power_mode"] != "wired"
    }

    /// Whether it watches for motion; it makes no picture otherwise.
    pub fn watches(&self) -> Option<bool> {
        self.data["settings"]["motion_detection_enabled"].as_bool()
    }

    pub fn has(&self, part: &str) -> bool {
        match part {
            "light" => self.films() && self.data["led_status"].is_string(),
            "siren" => self.films() && self.data["siren_status"].is_object(),
            "detection" => self.films() && !self.shared && self.watches().is_some(),
            "battery" => self.battery().is_some(),
            _ => false,
        }
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let (id, name) = (&self.id, &self.name);
        let main = match self.kind {
            Kind::Doorbell => device(id, "doorbell", &["camera@1", "button@1"], name),
            Kind::Camera => device(id, "camera", &["camera@1"], name),
            Kind::Chime => device(id, "other", &["generic.number@1"], format!("{name} · volume")),
            Kind::Intercom => device(id, "lock", &["lock@1", "button@1"], name),
        };
        let mut out = vec![main];
        for (part, kind, contract, label) in [
            ("light", "light", "light@1", "projecteur"),
            ("siren", "generic.switch", "generic.switch@1", "sirène"),
            ("detection", "generic.switch", "generic.switch@1", "détection de mouvement"),
            ("battery", "generic.sensor", "generic.sensor@1", "batterie"),
        ] {
            // The battery of an intercom is told by its lock.
            if self.has(part) && !(part == "battery" && self.kind == Kind::Intercom) {
                out.push(device(format!("{id}/{part}"), kind, &[contract], format!("{name} · {label}")));
            }
        }
        out
    }

    pub fn states(&self, last: Option<&Event>, read_at: i64, now: i64) -> Vec<(String, State)> {
        let state = |v: Value| v.as_object().cloned().unwrap_or_default();
        let d = &self.data;
        let online = self.online();
        let mut main = match self.kind {
            Kind::Doorbell | Kind::Camera => {
                let mut s = state(json!({"online": online, "live": online, "motion": last.is_some_and(|e| !e.ring && now - e.at < MOTION_FOR_S)}));
                if let Some(e) = last {
                    s.insert("last_event".into(), json!(e.label));
                    s.insert("last_event_at".into(), json!(e.at));
                }
                // A picture asked of a camera on battery wakes it: only that of its last event.
                let pictured = if self.on_battery() { last.map(|e| e.at) } else { (online && self.watches() != Some(false)).then_some(read_at) };
                if let Some(at) = pictured {
                    s.insert("image_at".into(), json!(at));
                }
                s
            }
            Kind::Chime => match number(&d["settings"]["volume"]) {
                Some(v) if online => state(json!({"value": v, "min": 0, "max": LOUDEST, "step": 1})),
                _ => return vec![],
            },
            Kind::Intercom => {
                if !online {
                    return vec![];
                }
                let mut s = state(json!({"locked": true, "status": "locked", "openable": true}));
                if let Some(b) = self.battery() {
                    s.insert("battery".into(), json!(b));
                }
                s
            }
        };
        if self.rings() {
            main.insert("buttons".into(), json!(1));
        }
        let mut out = vec![(self.id.clone(), main)];
        let mut part = |part: &str, v: Value| out.push((format!("{}/{part}", self.id), state(v)));
        if online && self.has("light") {
            part("light", json!({"on": d["led_status"] == "on"}));
        }
        if online && self.has("siren") {
            part("siren", json!({"on": d["siren_status"]["seconds_remaining"].as_f64().is_some_and(|s| s > 0.0)}));
        }
        if self.has("detection") {
            part("detection", json!({"on": self.watches() == Some(true)}));
        }
        if let Some(b) = self.battery().filter(|_| self.kind != Kind::Intercom) {
            part("battery", json!({"value": b, "unit": "%"}));
        }
        out
    }
}
