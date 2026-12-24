//! A device of the Blink account, and what it is for Breezone.

use breezone_module_sdk::{device, json, DeviceInfo, State, Value};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Cameras armed and disarmed together, often with a Sync Module.
    System,
    /// On battery, through a Sync Module.
    Camera,
    /// On the mains, by itself: Mini, Wired Floodlight…
    Mini,
    Doorbell,
    Siren,
}

/// The last thing a camera saw.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub at: i64,
    pub ring: bool,
    /// Until when it still shows.
    pub until: i64,
}

#[derive(Debug, Clone)]
pub struct Unit {
    pub kind: Kind,
    pub id: i64,
    pub network: i64,
    pub name: String,
    /// The Sync Module it goes through is offline.
    cut: bool,
    pub data: Value,
}

/// What Breezone knows by itself of a device.
#[derive(Default)]
pub struct Known<'a> {
    pub last: Option<&'a Event>,
    pub light: bool,
    pub siren: bool,
}

impl Unit {
    /// Every device of the home screen of the app.
    pub fn all(home: &Value) -> Vec<Unit> {
        let list = |key: &str| home[key].as_array().into_iter().flatten();
        let offline = |network: i64| list("sync_modules").any(|m| m["network_id"] == network && m["status"] == "offline");
        let kinds = [
            ("networks", Kind::System),
            ("cameras", Kind::Camera),
            ("owls", Kind::Mini),
            ("doorbells", Kind::Doorbell),
            ("doorbell_buttons", Kind::Doorbell),
            ("sirens", Kind::Siren),
        ];
        let mut out: Vec<Unit> = vec![];
        for (key, kind) in kinds {
            for d in list(key) {
                let Some(id) = d["id"].as_i64() else { continue };
                let Some(network) = d["network_id"].as_i64().or_else(|| (kind == Kind::System).then_some(id)) else { continue };
                if out.iter().any(|u| u.kind == kind && u.id == id) {
                    continue;
                }
                let name = d["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Blink").to_string();
                out.push(Unit { kind, id, network, name, cut: kind == Kind::Camera && offline(network), data: d.clone() });
            }
        }
        // A system without any camera has nothing to arm.
        let networks: Vec<i64> = out.iter().filter(|u| u.films()).map(|u| u.network).collect();
        out.retain(|u| u.kind != Kind::System || networks.contains(&u.id));
        out
    }

    /// The numbers of each family are its own.
    pub fn reference(&self) -> String {
        let family = match self.kind {
            Kind::System => "system",
            Kind::Camera => "camera",
            Kind::Mini => "mini",
            Kind::Doorbell => "doorbell",
            Kind::Siren => "siren",
        };
        format!("{family}-{}", self.id)
    }

    pub fn films(&self) -> bool {
        matches!(self.kind, Kind::Camera | Kind::Mini | Kind::Doorbell)
    }

    pub fn online(&self) -> bool {
        !self.cut && !matches!(self.data["status"].as_str(), None | Some("offline"))
    }

    /// Where its orders are sent.
    pub fn path(&self) -> String {
        let (n, id) = (self.network, self.id);
        match self.kind {
            Kind::Mini => format!("/api/v1/accounts/{{account}}/networks/{n}/owls/{id}"),
            Kind::Doorbell => format!("/api/v1/accounts/{{account}}/networks/{n}/doorbells/{id}"),
            Kind::Siren => format!("/api/v1/accounts/{{account}}/networks/{n}/sirens/{id}"),
            Kind::System => format!("/api/v1/accounts/{{account}}/networks/{n}/state"),
            Kind::Camera => format!("/network/{n}/camera/{id}"),
        }
    }

    /// Where its last picture is, and when it was made.
    pub fn thumbnail(&self) -> Option<(String, i64)> {
        let t = match &self.data["thumbnail"] {
            Value::String(s) => s.trim().to_string(),
            Value::Number(n) => n.to_string(),
            _ => return None,
        };
        if t.is_empty() {
            return None;
        }
        // Sometimes the time alone.
        let path = if t.bytes().all(|b| b.is_ascii_digit()) {
            let kind = self.data["type"].as_str()?;
            format!("/api/v3/media/accounts/{{account}}/networks/{}/{kind}/{}/thumbnail/thumbnail.jpg?ts={t}&ext=", self.network, self.id)
        } else {
            // The access goes to the server of the account only.
            let path = match t.split_once("://") {
                Some((_, rest)) => &rest[rest.find('/')?..],
                None if t.starts_with('/') && !t.starts_with("//") => &t,
                None => return None,
            };
            if path.contains("&ext=") || path.contains(".jpg") {
                path.to_string()
            } else {
                format!("{path}.jpg")
            }
        };
        let told = path.split(['?', '&']).find_map(|p| p.strip_prefix("ts=")?.parse::<i64>().ok());
        let at = told.map(|t| if t > 100_000_000_000 { t / 1000 } else { t }).or_else(|| crate::time(&self.data["updated_at"]))?;
        Some((path, at))
    }

    pub fn has(&self, part: &str) -> bool {
        match part {
            "detection" => self.films() && self.data["enabled"].is_boolean(),
            "photo" => self.films(),
            "light" => self.kind == Kind::Mini && self.data["type"] == "superior",
            "battery" => self.films() && self.data["battery"].is_string(),
            "temperature" => matches!(self.kind, Kind::Camera | Kind::Doorbell) && self.data["signals"]["temp"].is_number(),
            _ => false,
        }
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let (id, name) = (self.reference(), &self.name);
        let mut out = vec![match self.kind {
            Kind::System => device(&id, "generic.switch", &["generic.switch@1"], format!("{name} · armement")),
            Kind::Siren => device(&id, "generic.switch", &["generic.switch@1"], name),
            Kind::Doorbell => device(&id, "doorbell", &["camera@1", "button@1"], name),
            Kind::Camera | Kind::Mini => device(&id, "camera", &["camera@1"], name),
        }];
        for (part, kind, contract, label) in [
            ("detection", "generic.switch", "generic.switch@1", "détection de mouvement"),
            ("photo", "other", "generic.button@1", "prendre une photo"),
            ("light", "light", "light@1", "projecteur"),
            ("battery", "generic.sensor", "generic.sensor@1", "batterie faible"),
            ("temperature", "environment.sensor", "environment.sensor@1", "température"),
        ] {
            if self.has(part) {
                out.push(device(format!("{id}/{part}"), kind, &[contract], format!("{name} · {label}")));
            }
        }
        out
    }

    pub fn states(&self, known: &Known<'_>, now: i64) -> Vec<(String, State)> {
        let state = |v: Value| v.as_object().cloned().unwrap_or_default();
        let (id, d, online) = (self.reference(), &self.data, self.online());
        match self.kind {
            Kind::System => return vec![(id, state(json!({"on": d["armed"] == true})))],
            Kind::Siren if online => return vec![(id, state(json!({"on": known.siren})))],
            Kind::Siren => return vec![],
            _ => {}
        }
        let mut main = state(json!({"online": online, "motion": known.last.is_some_and(|e| !e.ring && now < e.until)}));
        if let Some(e) = known.last {
            main.insert("last_event".into(), json!(if e.ring { "Sonnette" } else { "Mouvement" }));
            main.insert("last_event_at".into(), json!(e.at));
        }
        if let Some((_, at)) = self.thumbnail() {
            main.insert("image_at".into(), json!(at));
        }
        if self.kind == Kind::Doorbell {
            main.insert("buttons".into(), json!(1));
        }
        let mut out = vec![(id.clone(), main)];
        let mut part = |part: &str, v: Value| out.push((format!("{id}/{part}"), state(v)));
        if self.has("detection") {
            part("detection", json!({"on": d["enabled"]}));
        }
        if online && self.has("light") {
            part("light", json!({"on": known.light}));
        }
        if self.has("battery") {
            part("battery", json!({"code": if d["battery"] == "low" { "yes" } else { "no" }}));
        }
        if let (true, true, Some(f)) = (online, self.has("temperature"), d["signals"]["temp"].as_f64()) {
            part("temperature", json!({"temperature": ((f - 32.0) / 1.8 * 10.0).round() / 10.0}));
        }
        out
    }
}
