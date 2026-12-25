//! Bluesound and other BluOS players (NAD, Dali), on the local network: Lenbrook's « BluOS Custom
//! Integration API » (port 11000, GET requests, XML), as `pyblu` (Home Assistant) uses it.
//!
//!   GET /SyncStatus (who it is, volume, group), /Status (what plays), /Presets,
//!       /RadioBrowse?service=Capture (inputs), /Play, /Pause, /Skip, /Back, /Volume, /Preset
//!
//! Its presets and its inputs are its favourites.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use roxmltree::{Document, Node};
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5_000;
/// The presets and inputs seldom change: read again after this many readings.
const FAVORITES_EVERY: u32 = 30;

#[derive(Clone, Debug, PartialEq)]
struct Favorite {
    name: String,
    /// What to ask to play it.
    path: String,
    art: String,
}

pub struct Bluesound {
    /// With its port.
    host: String,
    id: RefCell<Option<String>>,
    favorites: RefCell<(u32, Vec<Favorite>)>,
}

/// "192.168.1.20" or "192.168.1.20:11010" (the other zones of a multi-zone player).
fn address(typed: &str) -> Option<String> {
    let h = typed.trim();
    if h.is_empty() || !h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
        return None;
    }
    Some(if h.contains(':') { h.to_string() } else { format!("{h}:11000") })
}

/// What a query takes as it is; the rest in percent.
fn encoded(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

fn decoded(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn text(n: Node<'_, '_>, tag: &str) -> Option<String> {
    n.children().find(|c| c.has_tag_name(tag))?.text().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

fn parse(xml: &str) -> Result<Document<'_>> {
    let doc = Document::parse(xml).map_err(|e| Error::Unreachable(format!("BluOS: unreadable answer ({e})")))?;
    if doc.root_element().has_tag_name("error") {
        return Err(Error::Invalid(format!("BluOS: {}", text(doc.root_element(), "message").unwrap_or_else(|| "refused".into()))));
    }
    Ok(doc)
}

impl Bluesound {
    fn get(&self, path: &str) -> Result<String> {
        let a = host::request("GET", &format!("http://{}{path}", self.host), &[], None, TIMEOUT_MS)?;
        if a.status != 200 {
            return Err(Error::Unreachable(format!("BluOS {}: HTTP {}", self.host, a.status)));
        }
        Ok(String::from_utf8_lossy(&a.body).into_owned())
    }

    /// A command: an empty answer is a yes too.
    fn order(&self, path: &str) -> Result<()> {
        let xml = self.get(path)?;
        if !xml.trim().is_empty() {
            parse(&xml)?;
        }
        Ok(())
    }

    /// An address the player gives of itself, or of elsewhere, for a picture.
    fn picture(&self, path: &str) -> Option<String> {
        match path {
            "" => None,
            p if p.starts_with("http://") || p.starts_with("https://") => Some(p.to_string()),
            p if p.starts_with('/') => Some(format!("http://{}{p}", self.host)),
            _ => None,
        }
    }

    /// The presets, then the inputs.
    fn load_favorites(&self) -> Vec<Favorite> {
        let mut out: Vec<Favorite> = vec![];
        let mut add = |f: Favorite| {
            if !f.name.is_empty() && !out.iter().any(|o| o.name == f.name) {
                out.push(f);
            }
        };
        if let Some(xml) = self.get("/Presets").ok().as_ref().and_then(|x| parse(x).ok()) {
            for p in xml.root_element().children().filter(|c| c.has_tag_name("preset")) {
                if let Some(id) = p.attribute("id").filter(|i| i.parse::<u32>().is_ok()) {
                    let art = self.picture(p.attribute("image").unwrap_or_default()).unwrap_or_default();
                    add(Favorite { name: p.attribute("name").unwrap_or_default().trim().to_string(), path: format!("/Preset?id={id}"), art });
                }
            }
        }
        if let Some(xml) = self.get("/RadioBrowse?service=Capture").ok().as_ref().and_then(|x| parse(x).ok()) {
            for i in xml.root_element().descendants().filter(|c| c.has_tag_name("item") || c.has_tag_name("remoteitem")) {
                if let Some(url) = i.attribute("URL").or(i.attribute("url")).filter(|u| !u.is_empty()) {
                    // Given encoded, and encoded again to be sent.
                    let path = format!("/Play?url={}", encoded(&decoded(url)));
                    add(Favorite { name: i.attribute("text").unwrap_or_default().trim().to_string(), path, art: String::new() });
                }
            }
        }
        out
    }

    fn favorites(&self) -> Vec<Favorite> {
        let (left, known) = self.favorites.borrow().clone();
        if left > 0 && !known.is_empty() {
            self.favorites.borrow_mut().0 = left - 1;
            return known;
        }
        let read = self.load_favorites();
        *self.favorites.borrow_mut() = (FAVORITES_EVERY, read.clone());
        read
    }

    fn id(&self) -> Result<String> {
        if let Some(id) = self.id.borrow().clone() {
            return Ok(id);
        }
        self.describe().map(|d| d.devices[0].reference.clone())
    }

    fn state(&self) -> Result<State> {
        let mut s = State::new();
        let sync = self.get("/SyncStatus")?;
        let sync = parse(&sync)?;
        let own = sync.root_element();
        // -1: a fixed volume.
        s.insert("volume".into(), json!(own.attribute("volume").and_then(|v| v.parse::<i64>().ok()).filter(|v| *v >= 0).unwrap_or(100).min(100)));
        s.insert("muted".into(), json!(own.attribute("muteVolume").is_some() || own.attribute("mute") == Some("1")));
        if own.children().any(|c| c.has_tag_name("master") || c.has_tag_name("slave")) {
            s.insert("grouped".into(), json!(true));
            if let Some(g) = own.attribute("group").filter(|g| !g.is_empty()) {
                s.insert("group".into(), json!(g));
            }
        }
        let xml = self.get("/Status")?;
        let doc = parse(&xml)?;
        let st = doc.root_element();
        s.insert("playing".into(), json!(matches!(text(st, "state").as_deref(), Some("play" | "stream"))));
        for (key, tags) in [("title", ["name", "title1"]), ("artist", ["artist", "title2"]), ("album", ["album", "title3"])] {
            if let Some(v) = tags.iter().find_map(|t| text(st, t)) {
                s.insert(key.into(), json!(v));
            }
        }
        if let Some(a) = text(st, "image").and_then(|p| self.picture(&p)) {
            s.insert("art".into(), json!(a));
        }
        let service = text(st, "service").unwrap_or_default();
        let source = match service.as_str() {
            "Capture" => "line_in",
            "TuneIn" | "RadioParadise" | "RadioPlayer" => "radio",
            _ => "music",
        };
        s.insert("source".into(), json!(source));
        let seconds = |t: &str| text(st, t).and_then(|v| v.parse::<f64>().ok()).map(|v| v as i64);
        if let Some(d) = seconds("totlen").filter(|d| *d > 0) {
            s.insert("track_duration".into(), json!(d));
        }
        if let Some(p) = seconds("secs").filter(|p| *p >= 0) {
            s.insert("track_position".into(), json!(p));
        }
        if let Some(v) = text(st, "shuffle") {
            s.insert("shuffle".into(), json!(v == "1"));
        }
        if let Some(v) = text(st, "repeat") {
            s.insert(
                "repeat".into(),
                json!(match v.as_str() {
                    "0" => "all",
                    "1" => "one",
                    _ => "off",
                }),
            );
        }
        let favorites = self.favorites();
        if !favorites.is_empty() {
            s.insert("favorites".into(), json!(favorites.iter().map(|f| &f.name).collect::<Vec<_>>()));
            s.insert("favorite_arts".into(), json!(favorites.iter().map(|f| &f.art).collect::<Vec<_>>()));
        }
        Ok(s)
    }

    /// Next and previous: a radio gives its own addresses for them, on the player.
    fn skip(&self, name: &str, path: &str) -> Result<()> {
        let xml = self.get("/Status")?;
        let doc = parse(&xml)?;
        let own = doc
            .descendants()
            .find(|n| n.has_tag_name("action") && n.attribute("name") == Some(name))
            .and_then(|a| a.attribute("url"))
            .filter(|u| u.starts_with('/') && !u.starts_with("//"));
        self.order(own.unwrap_or(path))
    }
}

impl Driver for Bluesound {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host = address(config["host"].as_str().unwrap_or_default()).ok_or_else(|| Error::Invalid("invalid Bluesound address".into()))?;
        Ok(Bluesound { host, id: RefCell::default(), favorites: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let xml = self.get("/SyncStatus")?;
        let doc = parse(&xml)?;
        let a = doc.root_element();
        if !a.has_tag_name("SyncStatus") {
            return Err(Error::Unreachable(format!("{}: not a BluOS player", self.host)));
        }
        let model = [a.attribute("brand").unwrap_or("Bluesound"), a.attribute("modelName").unwrap_or_default()].join(" ").trim().to_string();
        let mac = a.attribute("mac").unwrap_or_default().to_lowercase();
        let id = if mac.is_empty() { "player".to_string() } else { mac.replace(':', "") };
        *self.id.borrow_mut() = Some(id.clone());
        let name = a.attribute("name").map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&model).to_string();
        Ok(Described {
            firmware: a.attribute("version").map(str::to_string),
            identity: (!mac.is_empty()).then(|| id.clone()),
            devices: vec![device(id, "speaker", &["media.player@1"], name)],
            model,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(vec![(self.id()?, self.state()?)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != "media.player" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        match action {
            "set" => {
                if let Some(v) = params.get("volume").and_then(Value::as_i64) {
                    self.order(&format!("/Volume?level={}&tell_slaves=0", v.clamp(0, 100)))?;
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    self.order(&format!("/Volume?mute={}&tell_slaves=0", u8::from(m)))?;
                }
                if let Some(on) = params.get("playing").and_then(Value::as_bool) {
                    self.order(if on { "/Play" } else { "/Pause" })?;
                }
            }
            "next" => self.skip("skip", "/Skip")?,
            "previous" => self.skip("back", "/Back")?,
            "seek" => self.order(&format!("/Play?seek={}", params.get("position").and_then(Value::as_i64).unwrap_or(0).max(0)))?,
            "play_mode" => {
                if let Some(on) = params.get("shuffle").and_then(Value::as_bool) {
                    self.order(&format!("/Shuffle?state={}", u8::from(on)))?;
                }
                if let Some(mode) = params.get("repeat").and_then(Value::as_str) {
                    let state = match mode {
                        "all" => 0,
                        "one" => 1,
                        _ => 2,
                    };
                    self.order(&format!("/Repeat?state={state}"))?;
                }
            }
            "play_favorite" => {
                let wanted = params.get("favorite").and_then(Value::as_str).unwrap_or_default();
                let f = self.load_favorites().into_iter().find(|f| f.name == wanted).ok_or_else(|| Error::Invalid(format!("{wanted}: no such preset")))?;
                self.order(&f.path)?;
            }
            "play_url" => {
                let given = params.get("url").and_then(Value::as_str).unwrap_or_default();
                let url = if given.starts_with('/') { host::lan_url(given)? } else { given.to_string() };
                if !url.starts_with("http") {
                    return Err(Error::Invalid("not an address to play".into()));
                }
                self.order(&format!("/Play?url={}", encoded(&url)))?;
            }
            _ => return Err(Error::Unsupported(format!("Bluesound: {action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let port = announced.and_then(|a| a["port"].as_u64()).filter(|p| *p > 0 && *p != 11000);
        let at = port.map(|p| format!("{host_}:{p}"));
        let me = Bluesound { host: address(at.as_deref().unwrap_or(host_))?, id: RefCell::default(), favorites: RefCell::default() };
        let d = me.describe().ok()?;
        Some(Found { model: format!("{} · {}", d.model, d.devices[0].name), device_id: d.identity, firmware: d.firmware, host: at, ..Found::default() })
    }
}

module!(Bluesound);
