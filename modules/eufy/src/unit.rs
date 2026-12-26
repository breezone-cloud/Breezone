//! The bases and the devices of an account, from what Eufy's servers say of them.

use breezone_module_sdk::{json, Value};
use cloud_account::{flag, measure, select, shown, text, Shown};
use std::collections::BTreeMap;
use std::net::Ipv4Addr;

/// A motion still shows this long after it is heard of.
pub const MOTION_FOR_S: i64 = 60;

/// The modes of a base, as its servers write them and as the application calls them.
pub const MODES: [(i64, &str); 8] =
    [(0, "Absent"), (1, "Maison"), (63, "Désarmé"), (2, "Programmation"), (47, "Géolocalisation"), (3, "Personnalisé 1"), (4, "Personnalisé 2"), (5, "Personnalisé 3")];

const GUARD_MODE: i64 = 1224;
const BATTERY: i64 = 1101;
const LOCK_BATTERY: i64 = 6001;
const ENTRY_OPEN: i64 = 1550;
const LOCK_STATES: [i64; 2] = [1912, 6000];

// The events of the notifications.
pub const DOOR_SENSOR: i64 = 3;
pub const MODE_SWITCH: i64 = 9;
const SECURITY: i64 = 1;
const PIR: i64 = 14;
const RING: i64 = 3103;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Camera,
    Doorbell,
    Contact,
    Motion,
    Lock,
}

/// What a camera or a detector saw: `Some(true)` a ring, `Some(false)` a motion.
pub fn seen(kind: Kind, event: i64) -> Option<bool> {
    match event {
        RING if kind == Kind::Doorbell => Some(true),
        SECURITY if kind != Kind::Motion => Some(false),
        PIR if kind == Kind::Motion => Some(false),
        // Someone, a face, a pet, a vehicle, a stranger; not a parcel, nor a noise.
        3101 | 3102 | 3106 | 3107 | 3108 | 3111 | 3112 | 3303 | 3305 | 3306 | 3308 => Some(false),
        _ => None,
    }
}

/// Whether an event leaves the lock locked.
pub fn locked_by(event: i64) -> Option<bool> {
    match event {
        257..=261 | 269 => Some(false),
        262..=268 => Some(true),
        _ => None,
    }
}

pub struct Event {
    pub at: i64,
    pub ring: bool,
    pub until: i64,
    pub picture: Option<String>,
}

fn settings(v: &Value) -> BTreeMap<i64, String> {
    let said = |v: &Value| v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string()));
    v["params"].as_array().into_iter().flatten().filter_map(|p| Some((p["param_type"].as_i64()?, said(&p["param_value"])?))).collect()
}

#[derive(Debug, Clone)]
pub struct Station {
    pub sn: String,
    pub name: String,
    pub did: String,
    pub ip: Option<Ipv4Addr>,
    pub admin: String,
    pub nick: String,
    version: String,
    kind: i64,
    pub mode: Option<i64>,
}

impl Station {
    pub fn new(v: &Value) -> Option<Station> {
        Some(Station {
            sn: text(v, "station_sn")?,
            name: text(v, "station_name").unwrap_or_else(|| "eufy".into()),
            did: text(v, "p2p_did").unwrap_or_default(),
            ip: text(v, "ip_addr").and_then(|i| i.parse().ok()),
            admin: text(&v["member"], "admin_user_id").unwrap_or_default(),
            nick: text(&v["member"], "nick_name").unwrap_or_default(),
            version: text(v, "main_sw_version").unwrap_or_default(),
            kind: v["device_type"].as_i64().unwrap_or(-1),
            mode: settings(v).get(&GUARD_MODE).and_then(|m| m.parse().ok()),
        })
    }

    /// The bases of today take their commands as JSON.
    pub fn newer(&self) -> bool {
        const HOMEBASE_3: i64 = 18;
        /// Cameras that are their own base…
        const ALONE: [&str; 20] = [
            "T8420", "T820", "T8410", "T8400", "T8401", "T8411", "T8414", "T8172", "T8214", "T8422", "T8423", "T8424", "T8425", "T8426", "T8440", "T8441", "T8442", "T8130",
            "T8131", "T8171",
        ];
        /// … of which these take JSON.
        const SOLO: [&str; 9] = ["T8130", "T8131", "T8122", "T8123", "T8124", "T8171", "T8173", "T86P2", "T8134"];
        let among = |list: &[&str]| list.iter().any(|p| self.sn.starts_with(p));
        let version: Vec<u32> = self.version.split('.').map(|n| n.parse().unwrap_or(0)).collect();
        self.kind == HOMEBASE_3 || among(&SOLO) || (!among(&ALONE) && version >= vec![2, 0, 7, 9])
    }

    pub fn shown(&self) -> Option<Shown> {
        let mode = self.mode?;
        let word = MODES.iter().find(|(m, _)| *m == mode).map_or("Désarmé", |(_, w)| w);
        Some(select(format!("{}/mode", self.sn), format!("{} – mode", self.name), word, &MODES.map(|(_, w)| w)))
    }

    pub fn diagnostic(&self) -> Value {
        json!({"model": self.sn.get(..5), "type": self.kind, "version": self.version, "mode": self.mode, "address": self.ip.is_some()})
    }
}

#[derive(Debug, Clone)]
pub struct Unit {
    pub sn: String,
    pub name: String,
    pub station: String,
    pub kind: Kind,
    family: i64,
    online: bool,
    battery: Option<f64>,
    pub open: Option<bool>,
    pub locked: Option<bool>,
    pub cover: Option<String>,
}

impl Unit {
    /// `None`: a keypad, a safe, a tracker…
    pub fn new(v: &Value) -> Option<Unit> {
        let family = v["device_type"].as_i64()?;
        let kind = match family {
            2 | 126 => Kind::Contact,
            10 | 127 => Kind::Motion,
            5 | 7 | 16 | 91 | 93..=96 => Kind::Doorbell,
            50..=58 | 180 | 184 | 189 | 201..=203 | 209 => Kind::Lock,
            1 | 3 | 4 | 8 | 9 | 14 | 15 | 19 | 23 | 24 | 26 | 30..=39 | 44..=49 | 60..=64 | 87..=89 | 98 | 100..=105 | 110 | 111 | 131..=133 | 151 | 301 | 10_000..=10_099 => {
                Kind::Camera
            }
            _ => return None,
        };
        let s = settings(v);
        let number = |k: i64| s.get(&k)?.parse::<f64>().ok();
        Some(Unit {
            sn: text(v, "device_sn")?,
            name: text(v, "device_name").unwrap_or_else(|| "eufy".into()),
            station: text(v, "station_sn").unwrap_or_default(),
            kind,
            family,
            online: v["status"].as_i64() != Some(0),
            battery: number(BATTERY).or_else(|| number(LOCK_BATTERY)).filter(|b| (1.0..=100.0).contains(b)),
            open: s.get(&ENTRY_OPEN).map(|o| o == "1"),
            locked: LOCK_STATES.iter().find_map(|k| s.get(k)).map(|l| l == "4"),
            cover: text(v, "cover_path").filter(|c| c.starts_with("https://")),
        })
    }

    pub fn films(&self) -> bool {
        matches!(self.kind, Kind::Camera | Kind::Doorbell)
    }

    pub fn shown(&self, last: Option<&Event>, now: i64) -> Vec<Shown> {
        let moving = last.is_some_and(|l| now < l.until);
        let mut out = vec![];
        let mut battery = self.battery;
        match self.kind {
            Kind::Camera | Kind::Doorbell => {
                let told = last.map(|l| if l.ring { "ring" } else { "motion" });
                let picture = last.filter(|l| l.picture.is_some()).map(|l| l.at);
                let kind = if self.kind == Kind::Doorbell { "doorbell" } else { "camera" };
                out.push(shown(
                    &self.sn,
                    kind,
                    "camera@1",
                    &self.name,
                    json!({"online": self.online, "motion": moving, "last_event": told, "last_event_at": last.map(|l| l.at), "image_at": picture}),
                ));
                if self.kind == Kind::Doorbell {
                    out.push(shown(&self.sn, kind, "button@1", &self.name, json!({"buttons": 1})));
                }
            }
            Kind::Contact => out.extend(self.open.map(|open| shown(&self.sn, "sensor.contact", "sensor.contact@1", &self.name, json!({"open": open, "battery": battery.take()})))),
            Kind::Motion => out.push(shown(&self.sn, "sensor.motion", "sensor.motion@1", &self.name, json!({"motion": moving, "battery": battery.take()}))),
            Kind::Lock => out.extend(self.locked.map(|l| flag(format!("{}/locked", self.sn), format!("{} – verrouillée", self.name), l))),
        }
        out.extend(battery.map(|b| measure(format!("{}/battery", self.sn), format!("{} – batterie", self.name), b, "%")));
        out
    }

    pub fn diagnostic(&self) -> Value {
        json!({"model": self.sn.get(..5), "type": self.family, "kind": format!("{:?}", self.kind), "online": self.online, "battery": self.battery, "open": self.open, "locked": self.locked, "picture": self.cover.is_some()})
    }
}
