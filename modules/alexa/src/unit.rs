//! A device of the Amazon account, and what it is for Breezone.

use breezone_module_sdk::{device, json, DeviceInfo, State, Value};

/// The air quality monitor: heard of by GraphQL only.
const MONITOR: &str = "AEZME1X38KDRA";
/// What a temperature sensor tells before it has measured, whatever its scale.
const NO_READING: f64 = -280.0;
/// What the air quality monitor measures: its range, our reference, its name, its unit.
const AIR: [(&str, &str, &str, &str); 4] = [("5", "voc", "COV", ""), ("6", "pm25", "PM2,5", "µg/m³"), ("7", "pm10", "PM10", "µg/m³"), ("8", "co", "CO", "ppm")];
const HUMIDITY: &str = "4";

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Echo,
    /// A group of speakers of the Alexa app: its members.
    Group(Vec<String>),
    Monitor,
}

#[derive(Debug, Clone)]
pub struct Unit {
    pub kind: Kind,
    pub serial: String,
    pub family: String,
    /// Its type, for Amazon.
    pub model: String,
    pub name: String,
    pub online: bool,
    /// Its number in GraphQL, where its sensors are.
    pub endpoint: Option<String>,
    /// Told by its sensors, which say what they are once read.
    pub features: Value,
}

/// What Breezone reads of a player.
#[derive(Debug, Clone, Default)]
pub struct Player {
    pub volume: Option<i64>,
    pub muted: bool,
    /// The session that plays on it (`nowPlayingData`).
    pub now: Option<Value>,
}

impl Player {
    pub fn playing(&self) -> bool {
        self.now.as_ref().is_some_and(|n| n["playerState"] == "PLAYING")
    }
}

fn text(v: &Value) -> Option<&str> {
    v["value"]["text"].as_str().map(str::trim).filter(|t| !t.is_empty())
}

impl Unit {
    /// The speakers of the account: `api/devices-v2/device`, then the devices GraphQL knows.
    pub fn all(devices: &Value, endpoints: &[Value]) -> Vec<Unit> {
        let endpoint = |serial: &str| endpoints.iter().find(|e| text(&e["serialNumber"]) == Some(serial));
        let mut out: Vec<Unit> = vec![];
        for d in devices["devices"].as_array().into_iter().flatten() {
            let (Some(serial), Some(model)) = (d["serialNumber"].as_str(), d["deviceType"].as_str()) else { continue };
            let family = d["deviceFamily"].as_str().unwrap_or_default();
            let can = |c: &str| d["capabilities"].as_array().is_some_and(|l| l.iter().any(|x| x == c));
            // The phones, computers, headsets and cars that have the Alexa app or go through it.
            let elsewhere = ["VOX", "MOBILE", "REAVER", "MMSDK"].iter().any(|f| family.contains(f));
            if elsewhere || !can("AUDIO_PLAYER") || !can("MICROPHONE") || out.iter().any(|u| u.serial == serial) {
                continue;
            }
            let members = d["clusterMembers"].as_array().into_iter().flatten().filter_map(|m| m.as_str().map(str::to_string)).collect();
            out.push(Unit {
                kind: if family == "WHA" { Kind::Group(members) } else { Kind::Echo },
                serial: serial.into(),
                family: family.into(),
                model: model.into(),
                name: d["accountName"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Echo").into(),
                online: d["online"] != false,
                endpoint: endpoint(serial).and_then(|e| Some(e["endpointId"].as_str()?.to_string())),
                features: Value::Null,
            });
        }
        for e in endpoints {
            let kind = text(&e["legacyIdentifiers"]["dmsIdentifier"]["deviceType"]);
            let (Some(MONITOR), Some(serial), Some(id)) = (kind, text(&e["serialNumber"]), e["endpointId"].as_str()) else { continue };
            out.push(Unit {
                kind: Kind::Monitor,
                serial: serial.into(),
                family: "AIR_QUALITY_MONITOR".into(),
                model: MONITOR.into(),
                name: text(&e["friendlyNameObject"]).unwrap_or("Air").into(),
                online: true,
                endpoint: Some(id.into()),
                features: Value::Null,
            });
        }
        out
    }

    pub fn reference(&self) -> String {
        let family = match self.kind {
            Kind::Echo => "echo",
            Kind::Group(_) => "group",
            Kind::Monitor => "air",
        };
        format!("{family}-{}", self.serial)
    }

    /// The property of a sensor, when it has one that answers.
    fn sensor(&self, feature: &str, instance: Option<&str>) -> Option<&Value> {
        let f = self.features.as_array()?.iter().find(|f| f["name"] == feature && instance.is_none_or(|i| f["instance"] == i))?;
        f["properties"].as_array()?.iter().find(|p| p["error"].is_null())
    }

    fn has(&self, feature: &str) -> bool {
        self.features.as_array().is_some_and(|l| l.iter().any(|f| f["name"] == feature))
    }

    fn range(&self, instance: &str) -> Option<f64> {
        self.sensor("range", Some(instance))?["rangeValue"]["value"].as_f64()
    }

    fn temperature(&self) -> Option<f64> {
        let v = &self.sensor("temperatureSensor", None)?["value"];
        let t = v["value"].as_f64().filter(|t| *t > NO_READING)?;
        let t = match v["scale"].as_str() {
            Some("FAHRENHEIT") => (t - 32.0) / 1.8,
            Some("KELVIN") => t - 273.15,
            _ => t,
        };
        Some((t * 10.0).round() / 10.0)
    }

    pub fn online(&self) -> bool {
        match self.sensor("connectivity", None).and_then(|p| p["reachabilityStatusValue"].as_str()) {
            Some(told) => told == "OK",
            None => self.online,
        }
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        let (id, name) = (self.reference(), &self.name);
        let mut out = match self.kind {
            Kind::Echo => vec![
                device(id.clone(), "speaker", &["media.player@1", "voice.speech@1", "voice.assistant@1"], name.clone()),
                device(format!("{id}/dnd"), "generic.switch", &["generic.switch@1"], format!("{name} · Ne pas déranger")),
            ],
            Kind::Group(_) => vec![device(id.clone(), "speaker", &["media.player@1", "voice.speech@1"], name.clone())],
            Kind::Monitor => {
                let air = AIR.iter().map(|(_, part, label, _)| device(format!("{id}/{part}"), "generic.sensor", &["generic.sensor@1"], format!("{name} · {label}")));
                return std::iter::once(device(id.clone(), "sensor", &["environment.sensor@1"], name.clone())).chain(air).collect();
            }
        };
        if self.has("temperatureSensor") || self.has("lightSensor") {
            out.push(device(format!("{id}/sensor"), "sensor", &["environment.sensor@1"], format!("{name} · Ambiance")));
        }
        if self.has("motionSensor") {
            out.push(device(format!("{id}/motion"), "sensor", &["sensor.motion@1"], format!("{name} · Mouvement")));
        }
        out
    }

    /// Nothing for a device that is offline: Breezone shows it as such.
    pub fn states(&self, player: Option<&Player>, quiet: bool) -> Vec<(String, State)> {
        let id = self.reference();
        let mut out = vec![];
        if !self.online() {
            return out;
        }
        let mut put = |reference: String, v: Value| {
            if let Value::Object(mut s) = v {
                s.retain(|_, v| !v.is_null());
                out.push((reference, s));
            }
        };
        if self.kind == Kind::Monitor {
            put(id.clone(), json!({"temperature": self.temperature(), "humidity": self.range(HUMIDITY)}));
            for (range, part, _, unit) in AIR {
                put(format!("{id}/{part}"), json!({"value": self.range(range), "unit": Some(unit).filter(|u| !u.is_empty())}));
            }
            return out;
        }
        let none = Player::default();
        let p = player.unwrap_or(&none);
        let now = p.now.as_ref().unwrap_or(&Value::Null);
        let told = |v: &Value| v.as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
        put(
            id.clone(),
            json!({
                "playing": p.playing(),
                "volume": p.volume.unwrap_or(0).clamp(0, 100),
                "muted": p.muted,
                "title": told(&now["infoText"]["title"]),
                "artist": told(&now["infoText"]["subText1"]),
                "album": told(&now["infoText"]["subText2"]),
                "art": told(&now["mainArt"]["largeUrl"]).filter(|u| u.starts_with("https://")),
                "station": told(&now["provider"]["providerName"]),
                "shuffle": match now["transport"]["shuffle"].as_str() {
                    Some("SELECTED") => Some(true),
                    Some("ENABLED") => Some(false),
                    _ => None,
                },
            }),
        );
        if self.kind == Kind::Echo {
            put(format!("{id}/dnd"), json!({"on": quiet}));
        }
        if self.has("temperatureSensor") || self.has("lightSensor") {
            let light = self.sensor("lightSensor", None).and_then(|p| p["illuminanceValue"]["value"].as_f64());
            put(format!("{id}/sensor"), json!({"temperature": self.temperature(), "illuminance": light}));
        }
        if self.has("motionSensor") {
            // In error, it tells nothing: « no motion » would switch a light off.
            if let Some(p) = self.sensor("motionSensor", None) {
                put(format!("{id}/motion"), json!({"motion": p["detectionStateValue"] == "DETECTED"}));
            }
        }
        out
    }
}
