//! Devialet speakers (Phantom, Dialog, Arch), on the local network: their « IP control » API
//! (`http://<ip>/ipcontrol/v1`), as the `devialet` library (Home Assistant) uses it. The volume
//! belongs to the system (one speaker or a stereo pair), what plays to its group.
//!
//! Its sources are its favourites. A speaker in standby no longer answers all of this: it is shown
//! stopped, and wakes up when it is played to.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use std::cell::{Cell, RefCell};

const TIMEOUT_MS: u32 = 4_000;
const GROUP: &str = "groups/current/sources";
const VOLUME: &str = "systems/current/sources/current/soundControl/volume";

#[derive(Clone, Debug)]
struct Unit {
    serial: String,
    device_id: String,
    /// "FrontLeft" or "FrontRight" in a stereo pair.
    role: String,
    name: String,
    model: String,
    firmware: Option<String>,
}

pub struct Devialet {
    host: String,
    unit: RefCell<Option<Unit>>,
    /// The last volume read, while the speaker sleeps.
    volume: Cell<i64>,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().map(str::trim).unwrap_or_default()
}

/// A source as shown; the optical inputs of a stereo pair tell their side.
fn source_name(source: &Value, u: &Unit) -> Option<String> {
    let kind = text(source, "type");
    let name = match kind {
        "airplay2" => "AirPlay",
        "bluetooth" => "Bluetooth",
        "digital_left" => "Digital left",
        "digital_right" => "Digital right",
        "line" => "Line",
        "upnp" => "UPnP",
        "optical" => "Optical",
        "opticaljack" => "Optical jack",
        "phono" => "Phono",
        "raat" => "Roon Ready",
        "spotifyconnect" => "Spotify Connect",
        _ => return None,
    };
    let left = match u.role.as_str() {
        "FrontLeft" => true,
        "FrontRight" => false,
        _ => return Some(name.into()),
    };
    if !kind.starts_with("optical") {
        return Some(name.into());
    }
    let mine = text(source, "deviceId") == u.device_id;
    Some(format!("{name} {}", if left == mine { "left" } else { "right" }))
}

impl Devialet {
    fn call(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value> {
        let body = (method == "POST").then(|| body.unwrap_or_else(|| json!({})).to_string());
        let a =
            host::request(method, &format!("http://{}/ipcontrol/v1/{path}", self.host), &[("Content-Type", "application/json")], body.as_ref().map(|b| b.as_bytes()), TIMEOUT_MS)?;
        let v = if a.body.is_empty() { json!({}) } else { a.json().unwrap_or(Value::Null) };
        if v["error"].is_object() {
            return Err(Error::Invalid(format!("Devialet: {}", text(&v["error"], "code"))));
        }
        if !(200..300).contains(&a.status) || v.is_null() {
            return Err(Error::Unreachable(format!("Devialet {}: HTTP {}", self.host, a.status)));
        }
        Ok(v)
    }

    fn get(&self, path: &str) -> Result<Value> {
        self.call("GET", path, None)
    }

    fn post(&self, path: &str, body: Option<Value>) -> Result<()> {
        self.call("POST", path, body).map(drop)
    }

    fn load(&self) -> Result<Unit> {
        let v = self.get("devices/current")?;
        let serial = text(&v, "serial").to_string();
        if serial.is_empty() {
            return Err(Error::Invalid(format!("{}: not a Devialet speaker", self.host)));
        }
        let system = self.get("systems/current").ok();
        let name =
            [system.as_ref().map(|s| text(s, "systemName")).unwrap_or_default(), text(&v, "deviceName")].into_iter().find(|n| !n.is_empty()).unwrap_or("Devialet").to_string();
        let u = Unit {
            serial,
            device_id: text(&v, "deviceId").to_string(),
            role: text(&v, "role").to_string(),
            name,
            model: text(&v, "model").to_string(),
            firmware: Some(text(&v["release"], "version").to_string()).filter(|f| !f.is_empty()),
        };
        *self.unit.borrow_mut() = Some(u.clone());
        Ok(u)
    }

    fn unit(&self) -> Result<Unit> {
        let known = self.unit.borrow().clone();
        known.map_or_else(|| self.load(), Ok)
    }

    /// The sources: name shown, id, device.
    fn sources(&self, u: &Unit) -> Result<Vec<(String, String, String)>> {
        let v = self.get(GROUP)?;
        let mut out: Vec<(String, String, String)> = vec![];
        for s in v["sources"].as_array().into_iter().flatten() {
            let id = text(s, "sourceId");
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '-')) {
                continue;
            }
            if let Some(name) = source_name(s, u).filter(|n| !out.iter().any(|(o, ..)| o == n)) {
                out.push((name, id.to_string(), text(s, "deviceId").to_string()));
            }
        }
        Ok(out)
    }

    fn state(&self, u: &Unit) -> Result<State> {
        let mut s = State::new();
        match self.get(VOLUME) {
            Ok(v) => self.volume.set(v["volume"].as_f64().map_or(self.volume.get(), |v| v.round().clamp(0.0, 100.0) as i64)),
            Err(Error::Invalid(_)) => {}
            Err(e) => return Err(e),
        }
        s.insert("volume".into(), json!(self.volume.get()));
        s.insert("playing".into(), json!(false));
        let sources = self.sources(u).unwrap_or_default();
        // Without a source chosen, the speaker answers an error: nothing plays.
        if let Ok(v) = self.get(&format!("{GROUP}/current")) {
            s.insert("playing".into(), json!(v["playingState"] == "playing"));
            s.insert("muted".into(), json!(v["muteState"] == "muted"));
            for key in ["title", "artist", "album"] {
                let t = text(&v["metadata"], key);
                if !t.is_empty() {
                    s.insert(key.into(), json!(t));
                }
            }
            let art = text(&v["metadata"], "coverArtUrl");
            if art.starts_with("http") {
                s.insert("art".into(), json!(art));
            }
            let now = &v["source"];
            if let Some((name, ..)) = sources.iter().find(|(_, id, dev)| id == text(now, "sourceId") && dev == text(now, "deviceId")) {
                s.insert("favorite".into(), json!(name));
                let wire = ["Optical", "Digital", "Line", "Phono"].iter().any(|w| name.starts_with(w));
                s.insert("source".into(), json!(if wire { "line_in" } else { "music" }));
            }
        }
        if !sources.is_empty() {
            s.insert("favorites".into(), json!(sources.iter().map(|(n, ..)| n).collect::<Vec<_>>()));
        }
        Ok(s)
    }
}

impl Driver for Devialet {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid Devialet address".into()));
        }
        Ok(Devialet { host: host_.to_string(), unit: RefCell::default(), volume: Cell::new(0) })
    }

    fn describe(&self) -> Result<Described> {
        let u = self.load()?;
        Ok(Described {
            model: format!("Devialet {}", u.model).trim().to_string(),
            firmware: u.firmware,
            identity: Some(u.serial.to_lowercase()),
            devices: vec![device(u.serial, "speaker", &["media.player@1"], u.name)],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let u = self.unit()?;
        let s = self.state(&u)?;
        Ok(vec![(u.serial, s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != "media.player" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let playback = |what: &str| self.post(&format!("{GROUP}/current/playback/{what}"), None);
        match action {
            "set" => {
                if let Some(v) = params.get("volume").and_then(Value::as_i64) {
                    self.post(VOLUME, Some(json!({"volume": v.clamp(0, 100)})))?;
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    playback(if m { "mute" } else { "unmute" })?;
                }
                if let Some(on) = params.get("playing").and_then(Value::as_bool) {
                    playback(if on { "play" } else { "pause" })?;
                }
            }
            "next" => playback("next")?,
            "previous" => playback("previous")?,
            "play_favorite" => {
                let wanted = params.get("favorite").and_then(Value::as_str).unwrap_or_default();
                let (_, id, _) = self.sources(&self.unit()?)?.into_iter().find(|(n, ..)| n == wanted).ok_or_else(|| Error::Invalid(format!("{wanted}: no such source")))?;
                self.post(&format!("{GROUP}/{id}/playback/play"), None)?;
            }
            _ => return Err(Error::Unsupported(format!("Devialet: {action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let u = Devialet { host: host_.to_string(), unit: RefCell::default(), volume: Cell::new(0) }.load().ok()?;
        Some(Found { model: format!("Devialet {} · {}", u.model, u.name), device_id: Some(u.serial.to_lowercase()), firmware: u.firmware, ..Found::default() })
    }
}

module!(Devialet);
