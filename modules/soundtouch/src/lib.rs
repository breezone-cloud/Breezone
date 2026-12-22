//! Bose SoundTouch speakers and sound bars, on the local network: the Web API of the speaker
//! (port 8090, XML), as `libsoundtouch` (Home Assistant) uses it. A file is played through its
//! UPnP port (8091), which only takes `http://`.
//!
//!   GET  /info, /now_playing, /volume, /presets, /sources
//!   POST /volume, /key (press, then release), /select (a preset or an input)
//!
//! The presets and the inputs of the speaker (AUX, Bluetooth) are its favourites.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use roxmltree::{Document, Node};
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5_000;

#[derive(Clone, Debug)]
struct Unit {
    id: String,
    name: String,
    kind: String,
    firmware: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
struct Favorite {
    name: String,
    /// The `ContentItem` to select, as the speaker gave it.
    item: String,
    art: String,
}

pub struct SoundTouch {
    host: String,
    unit: RefCell<Option<Unit>>,
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn child<'a, 'i>(n: Node<'a, 'i>, tag: &str) -> Option<Node<'a, 'i>> {
    n.descendants().find(|c| c.has_tag_name(tag))
}

fn text(n: Node<'_, '_>, tag: &str) -> Option<String> {
    child(n, tag)?.text().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

/// A playing speaker: one that fills its buffer is about to.
fn playing(status: &str) -> bool {
    matches!(status, "PLAY_STATE" | "BUFFERING_STATE")
}

impl SoundTouch {
    fn get(&self, path: &str) -> Result<String> {
        let a = host::request("GET", &format!("http://{}:8090/{path}", self.host), &[], None, TIMEOUT_MS)?;
        if a.status != 200 {
            return Err(Error::Unreachable(format!("SoundTouch {}: HTTP {} for {path}", self.host, a.status)));
        }
        Ok(String::from_utf8_lossy(&a.body).into_owned())
    }

    fn post(&self, path: &str, body: &str) -> Result<()> {
        let a = host::request("POST", &format!("http://{}:8090/{path}", self.host), &[("Content-Type", "application/xml")], Some(body.as_bytes()), TIMEOUT_MS)?;
        match a.status {
            200..=299 => Ok(()),
            s => Err(Error::Invalid(format!("SoundTouch: {path} refused (HTTP {s})"))),
        }
    }

    fn key(&self, key: &str) -> Result<()> {
        for state in ["press", "release"] {
            self.post("key", &format!(r#"<key state="{state}" sender="Gabbo">{key}</key>"#))?;
        }
        Ok(())
    }

    fn load(&self) -> Result<Unit> {
        let xml = self.get("info")?;
        let doc = parse(&xml)?;
        let info = doc.descendants().find(|n| n.has_tag_name("info")).ok_or_else(|| Error::Unreachable("not a SoundTouch speaker".into()))?;
        let id = info.attribute("deviceID").unwrap_or_default().to_string();
        let kind = text(info, "type").unwrap_or_else(|| "SoundTouch".into());
        let u = Unit { name: text(info, "name").unwrap_or_else(|| kind.clone()), firmware: text(info, "softwareVersion"), id, kind };
        *self.unit.borrow_mut() = Some(u.clone());
        Ok(u)
    }

    fn id(&self) -> Result<String> {
        if let Some(u) = self.unit.borrow().as_ref() {
            return Ok(u.id.clone());
        }
        Ok(self.load()?.id)
    }

    /// The presets, then the inputs the speaker has.
    fn favorites(&self) -> Vec<Favorite> {
        let mut out: Vec<Favorite> = vec![];
        if let Ok(xml) = self.get("presets") {
            out.extend(presets(&xml));
        }
        if let Ok(xml) = self.get("sources") {
            out.extend(inputs(&xml));
        }
        out
    }

    /// Plays a file: the speaker fetches it itself.
    fn play_url(&self, params: &State) -> Result<()> {
        let given = params.get("url").and_then(Value::as_str).unwrap_or_default();
        let url = if given.starts_with('/') { host::lan_url(given)? } else { given.to_string() };
        if !url.starts_with("http://") {
            return Err(Error::Invalid("SoundTouch : l'enceinte ne lit que les adresses http://".into()));
        }
        let action = "urn:schemas-upnp-org:service:AVTransport:1#SetAVTransportURI";
        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/" xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><u:SetAVTransportURI xmlns:u="urn:schemas-upnp-org:service:AVTransport:1"><InstanceID>0</InstanceID><CurrentURI>{}</CurrentURI><CurrentURIMetaData></CurrentURIMetaData></u:SetAVTransportURI></s:Body></s:Envelope>"#,
            escape(&url)
        );
        let headers = [("Content-Type", "text/xml; charset=\"utf-8\""), ("SOAPACTION", action)];
        let a = host::request("POST", &format!("http://{}:8091/AVTransport/Control", self.host), &headers, Some(body.as_bytes()), TIMEOUT_MS)?;
        match a.status {
            200..=299 => Ok(()),
            s => Err(Error::Invalid(format!("SoundTouch: the file was refused (HTTP {s})"))),
        }
    }

    fn set(&self, params: &State) -> Result<()> {
        if let Some(v) = params.get("volume").and_then(Value::as_i64) {
            self.post("volume", &format!("<volume>{}</volume>", v.clamp(0, 100)))?;
        }
        if let Some(wanted) = params.get("muted").and_then(Value::as_bool) {
            // The key toggles: pressed only when it changes something.
            let xml = self.get("volume")?;
            if text(parse(&xml)?.root(), "muteenabled").is_some_and(|m| (m == "true") != wanted) {
                self.key("MUTE")?;
            }
        }
        if let Some(on) = params.get("playing").and_then(Value::as_bool) {
            let xml = self.get("now_playing")?;
            let doc = parse(&xml)?;
            let source = doc.descendants().find_map(|n| n.attribute("source")).unwrap_or_default();
            match (on, source) {
                // Woken up, it takes up what it played last.
                (true, "STANDBY") => self.key("POWER")?,
                (true, _) => self.key("PLAY")?,
                (false, "STANDBY") => {}
                // Nothing pauses a wire: the speaker is put to sleep.
                (false, "AUX" | "PRODUCT") => self.key("POWER")?,
                (false, _) => self.key("PAUSE")?,
            }
        }
        Ok(())
    }
}

fn parse(xml: &str) -> Result<Document<'_>> {
    Document::parse(xml).map_err(|e| Error::Unreachable(format!("SoundTouch: unreadable answer ({e})")))
}

fn presets(xml: &str) -> Vec<Favorite> {
    let Ok(doc) = parse(xml) else { return vec![] };
    doc.descendants()
        .filter(|n| n.has_tag_name("preset"))
        .filter_map(|p| {
            let item = child(p, "ContentItem")?;
            Some(Favorite { name: text(item, "itemName")?, item: xml[item.range()].to_string(), art: text(item, "containerArt").unwrap_or_default() })
        })
        .collect()
}

fn inputs(xml: &str) -> Vec<Favorite> {
    let Ok(doc) = parse(xml) else { return vec![] };
    doc.descendants()
        .filter(|n| n.has_tag_name("sourceItem"))
        .filter_map(|s| {
            let source = s.attribute("source")?;
            let account = s.attribute("sourceAccount").unwrap_or_default();
            let name = match (source, account) {
                // Bluetooth is « unavailable » while no phone is connected, and still selectable.
                ("BLUETOOTH", _) => "Bluetooth".to_string(),
                ("AUX", _) if s.attribute("status") == Some("READY") => s.text().map(str::trim).filter(|t| !t.is_empty() && *t != "AUX").map_or("AUX".into(), str::to_string),
                ("PRODUCT", a) if !a.is_empty() && s.attribute("status") == Some("READY") => a.replace('_', " "),
                _ => return None,
            };
            Some(Favorite { name, item: format!(r#"<ContentItem source="{}" sourceAccount="{}"></ContentItem>"#, escape(source), escape(account)), art: String::new() })
        })
        .collect()
}

/// What plays, from `now_playing`.
fn now(xml: &str) -> Result<State> {
    let doc = parse(xml)?;
    let np = doc.descendants().find(|n| n.has_tag_name("nowPlaying")).ok_or_else(|| Error::Unreachable("SoundTouch: no state".into()))?;
    let mut s = State::new();
    let source = np.attribute("source").unwrap_or_default();
    let status = text(np, "playStatus").unwrap_or_default();
    let on = !matches!(source, "STANDBY" | "INVALID_SOURCE" | "");
    // A wire or a television plays as long as the speaker is on it.
    s.insert("playing".into(), json!(on && (playing(&status) || (status.is_empty() && matches!(source, "AUX" | "PRODUCT")))));
    if !on {
        return Ok(s);
    }
    for (key, tag) in [("title", "track"), ("artist", "artist"), ("album", "album"), ("station", "stationName")] {
        if let Some(v) = text(np, tag) {
            s.insert(key.into(), json!(v));
        }
    }
    let name = text(np, "itemName");
    if !s.contains_key("title") {
        if let Some(n) = s.get("station").cloned().or_else(|| name.clone().map(Value::from)) {
            s.insert("title".into(), n);
        }
    }
    s.insert(
        "source".into(),
        json!(match source {
            "AUX" => "line_in",
            "PRODUCT" => "tv",
            "INTERNET_RADIO" | "TUNEIN" | "LOCAL_INTERNET_RADIO" | "RADIOPLAYER" | "SIRIUSXM_EVEREST" => "radio",
            _ => "music",
        }),
    );
    if let Some(art) = child(np, "art").filter(|a| a.attribute("artImageStatus") == Some("IMAGE_PRESENT")).and_then(|a| a.text()).map(str::trim).filter(|a| a.starts_with("http")) {
        s.insert("art".into(), json!(art));
    }
    if let Some(t) = child(np, "time") {
        if let Some(total) = t.attribute("total").and_then(|v| v.parse::<i64>().ok()).filter(|v| *v > 0) {
            s.insert("track_duration".into(), json!(total));
        }
        if let Some(at) = t.text().and_then(|v| v.trim().parse::<i64>().ok()).filter(|v| *v >= 0) {
            s.insert("track_position".into(), json!(at));
        }
    }
    if let Some(v) = text(np, "shuffleSetting") {
        s.insert("shuffle".into(), json!(v == "SHUFFLE_ON"));
    }
    if let Some(v) = text(np, "repeatSetting") {
        s.insert(
            "repeat".into(),
            json!(match v.as_str() {
                "REPEAT_ALL" => "all",
                "REPEAT_ONE" => "one",
                _ => "off",
            }),
        );
    }
    if let Some(n) = name {
        s.insert("favorite".into(), json!(n));
    }
    Ok(s)
}

impl Driver for SoundTouch {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
            return Err(Error::Invalid("invalid SoundTouch address".into()));
        }
        Ok(SoundTouch { host: host_.to_string(), unit: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let u = self.load()?;
        Ok(Described {
            model: format!("Bose {}", u.kind),
            firmware: u.firmware,
            // The one the search gives: found again when its address changes.
            identity: (!u.id.is_empty()).then(|| u.id.clone()),
            devices: vec![device(u.id, "speaker", &["media.player@1"], u.name)],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let id = self.id()?;
        let mut s = now(&self.get("now_playing")?)?;
        let xml = self.get("volume")?;
        let doc = parse(&xml)?;
        let volume = text(doc.root(), "actualvolume").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
        s.insert("volume".into(), json!(volume.clamp(0, 100)));
        s.insert("muted".into(), json!(text(doc.root(), "muteenabled").as_deref() == Some("true")));
        let favorites = self.favorites();
        // The item playing is a favourite only when it is one of them.
        if !favorites.iter().any(|f| s.get("favorite").and_then(Value::as_str) == Some(f.name.as_str())) {
            s.remove("favorite");
        }
        if !favorites.is_empty() {
            s.insert("favorites".into(), json!(favorites.iter().map(|f| &f.name).collect::<Vec<_>>()));
            s.insert("favorite_arts".into(), json!(favorites.iter().map(|f| &f.art).collect::<Vec<_>>()));
        }
        Ok(vec![(id, s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != "media.player" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        match action {
            "set" => self.set(params)?,
            "next" => self.key("NEXT_TRACK")?,
            "previous" => self.key("PREV_TRACK")?,
            "play_mode" => {
                if let Some(on) = params.get("shuffle").and_then(Value::as_bool) {
                    self.key(if on { "SHUFFLE_ON" } else { "SHUFFLE_OFF" })?;
                }
                if let Some(mode) = params.get("repeat").and_then(Value::as_str) {
                    self.key(match mode {
                        "all" => "REPEAT_ALL",
                        "one" => "REPEAT_ONE",
                        _ => "REPEAT_OFF",
                    })?;
                }
            }
            "play_favorite" => {
                let wanted = params.get("favorite").and_then(Value::as_str).unwrap_or_default();
                let f = self.favorites().into_iter().find(|f| f.name == wanted).ok_or_else(|| Error::Invalid(format!("{wanted}: no such preset")))?;
                self.post("select", &f.item)?;
            }
            "play_url" => self.play_url(params)?,
            _ => return Err(Error::Unsupported(format!("SoundTouch: {action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let u = SoundTouch { host: host_.to_string(), unit: RefCell::default() }.load().ok()?;
        Some(Found { model: format!("Bose {} · {}", u.kind, u.name), device_id: Some(u.id), firmware: u.firmware, ..Found::default() })
    }

    fn diagnostic(&self) -> Result<Value> {
        let u = self.load()?;
        Ok(json!({"type": u.kind, "firmware": u.firmware, "favorites": self.favorites().len()}))
    }
}

module!(SoundTouch);
