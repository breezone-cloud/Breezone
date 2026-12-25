//! WiiM, Arylic, Audio Pro and the other players built on LinkPlay, on the local network: their
//! HTTP API (`GET /httpapi.asp?command=…`), as `python-linkplay` (Home Assistant) uses it. Recent
//! firmwares answer over HTTPS with a certificate of their own, older ones over HTTP.
//!
//! The presets (named by a WiiM, numbered otherwise) and the inputs are its favourites.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5_000;

/// Inputs: bit of `plm_support`, name of the firmware (`switchmode`), name shown.
const INPUTS: [(u32, &str, &str); 17] = [
    (0x2, "line-in", "Line-in"),
    (0x4, "bluetooth", "Bluetooth"),
    (0x8, "udisk", "USB"),
    (0x10, "optical", "Optical"),
    (0x20, "RCA", "RCA"),
    (0x40, "co-axial", "Coaxial"),
    (0x80, "FM", "FM"),
    (0x100, "line-in2", "Line-in 2"),
    (0x200, "XLR", "XLR"),
    (0x400, "HDMI", "HDMI"),
    (0x800, "cd", "CD"),
    (0x2000, "TFcard", "SD"),
    (0x8000, "PCUSB", "USB DAC"),
    (0x1_0000, "phono", "Phono"),
    (0x4_0000, "optical2", "Optical 2"),
    (0x8_0000, "co-axial2", "Coaxial 2"),
    (0x40_0000, "ARC", "HDMI ARC"),
];

#[derive(Clone, Debug)]
struct Unit {
    id: String,
    name: String,
    model: String,
    firmware: Option<String>,
    /// Name shown, command.
    favorites: Vec<(String, String)>,
}

pub struct LinkPlay {
    host: String,
    /// "https" or "http", once one has answered.
    scheme: RefCell<Option<&'static str>>,
    unit: RefCell<Option<Unit>>,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().map(str::trim).unwrap_or_default()
}

/// Numbers come as texts.
fn number(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// The titles are UTF-8 in hexadecimal on most firmwares, plain on a few; "unknown" is nothing.
fn title(s: &str) -> Option<String> {
    let s = s.trim();
    let bytes: Option<Vec<u8>> = (s.len() >= 2 && s.len() % 2 == 0 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| (0..s.len()).step_by(2).filter_map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect());
    let said = bytes.and_then(|b| String::from_utf8(b).ok()).filter(|t| !t.chars().any(char::is_control)).unwrap_or_else(|| s.to_string());
    let said = said.trim();
    (!said.is_empty() && !matches!(said.to_lowercase().as_str(), "unknown" | "unknow" | "un_known" | "none" | "null")).then(|| said.to_string())
}

/// What a command cannot carry as it is.
fn encoded(command: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._~:/?=,@!$'()*;".contains(&b);
    command.bytes().map(|b| if plain(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

impl LinkPlay {
    fn command(&self, command: &str) -> Result<String> {
        let known = *self.scheme.borrow();
        let mut last = Error::Unreachable(format!("LinkPlay {}: no answer", self.host));
        for scheme in known.map_or(vec!["https", "http"], |s| vec![s]) {
            let url = format!("{scheme}://{}/httpapi.asp?command={}", self.host, encoded(command));
            let answer = if scheme == "https" { host::request_insecure("GET", &url, &[], None, TIMEOUT_MS) } else { host::request("GET", &url, &[], None, TIMEOUT_MS) };
            match answer {
                Ok(a) if a.status == 200 => {
                    *self.scheme.borrow_mut() = Some(scheme);
                    let said = String::from_utf8_lossy(&a.body).trim().to_string();
                    if said.to_lowercase().starts_with("unknown command") {
                        return Err(Error::Unsupported(format!("LinkPlay: {}", command.split(':').next().unwrap_or_default())));
                    }
                    return Ok(said);
                }
                Ok(a) => last = Error::Unreachable(format!("LinkPlay {}: HTTP {}", self.host, a.status)),
                Err(e) => last = e,
            }
        }
        // It may have changed with a new firmware: both are tried next time.
        *self.scheme.borrow_mut() = None;
        Err(last)
    }

    fn json(&self, command: &str) -> Result<Value> {
        serde_json::from_str(&self.command(command)?).map_err(|_| Error::Invalid(format!("{}: not a LinkPlay player", self.host)))
    }

    fn order(&self, command: &str) -> Result<()> {
        let said = self.command(command)?;
        if said.eq_ignore_ascii_case("ok") || said.to_lowercase().replace(' ', "").contains("\"status\":\"ok\"") {
            return Ok(());
        }
        Err(Error::Invalid(format!("LinkPlay: {} refused", command.split(':').take(2).collect::<Vec<_>>().join(":"))))
    }

    fn load(&self) -> Result<Unit> {
        let v = self.json("getStatusEx")?;
        let id: String = [text(&v, "uuid"), text(&v, "upnp_uuid")]
            .into_iter()
            .find(|u| !u.is_empty())
            .unwrap_or_default()
            .trim_start_matches("uuid:")
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        if id.len() < 8 {
            return Err(Error::Invalid(format!("{}: not a LinkPlay player", self.host)));
        }
        let model = [text(&v, "project"), text(&v, "priv_prj")].into_iter().find(|p| !p.is_empty()).unwrap_or("LinkPlay").replace('_', " ");
        let mut favorites: Vec<(String, String)> = vec![];
        // Only a WiiM names its presets.
        if let Ok(p) = self.json("getPresetInfo") {
            for p in p["preset_list"].as_array().into_iter().flatten() {
                if let (Some(n), Some(name)) = (number(&p["number"]).filter(|n| (1..=20).contains(n)), title(text(p, "name"))) {
                    favorites.push((name, format!("MCUKeyShortClick:{n}")));
                }
            }
        } else {
            let count = number(&v["preset_key"]).filter(|n| (1..=20).contains(n)).unwrap_or(6);
            favorites.extend((1..=count).map(|n| (format!("Preset {n}"), format!("MCUKeyShortClick:{n}"))));
        }
        let plm = u32::from_str_radix(text(&v, "plm_support").trim_start_matches("0x"), 16).unwrap_or(0);
        favorites.push(("Wi-Fi".into(), "setPlayerCmd:switchmode:wifi".into()));
        favorites.extend(INPUTS.iter().filter(|(bit, ..)| plm & bit != 0).map(|(_, code, name)| (name.to_string(), format!("setPlayerCmd:switchmode:{code}"))));
        let u = Unit {
            id: id.to_lowercase(),
            name: [text(&v, "DeviceName"), text(&v, "GroupName"), text(&v, "ssid")].into_iter().find(|n| !n.is_empty()).unwrap_or(&model).to_string(),
            firmware: Some(text(&v, "firmware").to_string()).filter(|f| !f.is_empty()),
            model,
            favorites,
        };
        *self.unit.borrow_mut() = Some(u.clone());
        Ok(u)
    }

    fn unit(&self) -> Result<Unit> {
        let known = self.unit.borrow().clone();
        known.map_or_else(|| self.load(), Ok)
    }

    fn status(&self) -> Result<Value> {
        self.json("getPlayerStatusEx").or_else(|_| self.json("getPlayerStatus"))
    }
}

/// `loop`: shuffle and repeat together.
fn modes(code: i64) -> Option<(bool, &'static str)> {
    Some(match code {
        0 => (false, "all"),
        1 => (false, "one"),
        2 => (true, "all"),
        3 => (true, "off"),
        4 | -1 => (false, "off"),
        5 => (true, "one"),
        _ => return None,
    })
}

fn state(v: &Value) -> State {
    let mut s = State::new();
    s.insert("playing".into(), json!(matches!(text(v, "status"), "play" | "load" | "loading")));
    s.insert("volume".into(), json!(number(&v["vol"]).unwrap_or(0).clamp(0, 100)));
    s.insert("muted".into(), json!(number(&v["mute"]) == Some(1)));
    for (key, from) in [("title", "Title"), ("artist", "Artist"), ("album", "Album")] {
        if let Some(t) = title(text(v, from)) {
            s.insert(key.into(), json!(t));
        }
    }
    let mode = number(&v["mode"]).unwrap_or(0);
    s.insert(
        "source".into(),
        json!(match mode {
            49 | 58 => "tv",
            40 | 41 | 43..=48 | 50 | 51 | 54 | 56 | 57 => "line_in",
            _ => "music",
        }),
    );
    // A follower plays what its leader plays.
    if mode == 99 {
        s.insert("grouped".into(), json!(true));
    }
    if let Some(d) = number(&v["totlen"]).filter(|d| *d > 0) {
        s.insert("track_duration".into(), json!(d / 1000));
        s.insert("track_position".into(), json!(number(&v["curpos"]).unwrap_or(0).max(0) / 1000));
    }
    if let Some((shuffle, repeat)) = number(&v["loop"]).and_then(modes) {
        s.insert("shuffle".into(), json!(shuffle));
        s.insert("repeat".into(), json!(repeat));
    }
    s
}

impl Driver for LinkPlay {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
            return Err(Error::Invalid("invalid LinkPlay address".into()));
        }
        Ok(LinkPlay { host: host_.to_string(), scheme: RefCell::default(), unit: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let u = self.load()?;
        Ok(Described { model: u.model, firmware: u.firmware, identity: Some(u.id.clone()), devices: vec![device(u.id, "speaker", &["media.player@1"], u.name)] })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let u = self.unit()?;
        let mut s = state(&self.status()?);
        s.insert("favorites".into(), json!(u.favorites.iter().map(|(n, _)| n).collect::<Vec<_>>()));
        Ok(vec![(u.id, s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != "media.player" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        match action {
            "set" => {
                if let Some(v) = params.get("volume").and_then(Value::as_i64) {
                    self.order(&format!("setPlayerCmd:vol:{}", v.clamp(0, 100)))?;
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    self.order(&format!("setPlayerCmd:mute:{}", u8::from(m)))?;
                }
                if let Some(on) = params.get("playing").and_then(Value::as_bool) {
                    self.order(if on { "setPlayerCmd:resume" } else { "setPlayerCmd:pause" })?;
                }
            }
            "next" => self.order("setPlayerCmd:next")?,
            "previous" => self.order("setPlayerCmd:prev")?,
            "seek" => self.order(&format!("setPlayerCmd:seek:{}", params.get("position").and_then(Value::as_i64).unwrap_or(0).max(0)))?,
            "play_mode" => {
                // One number for both: what is not asked stays as it is.
                let (shuffle, repeat) = number(&self.status()?["loop"]).and_then(modes).unwrap_or((false, "off"));
                let wanted = (params.get("shuffle").and_then(Value::as_bool).unwrap_or(shuffle), params.get("repeat").and_then(Value::as_str).unwrap_or(repeat));
                let code = (0..=5).find(|c| modes(*c) == Some(wanted)).ok_or_else(|| Error::Invalid("no such mode".into()))?;
                self.order(&format!("setPlayerCmd:loopmode:{code}"))?;
            }
            "play_favorite" => {
                let wanted = params.get("favorite").and_then(Value::as_str).unwrap_or_default();
                let (_, command) = self.load()?.favorites.into_iter().find(|(n, _)| n == wanted).ok_or_else(|| Error::Invalid(format!("{wanted}: no such preset")))?;
                self.order(&command)?;
            }
            "play_url" => {
                let given = params.get("url").and_then(Value::as_str).unwrap_or_default();
                let url = if given.starts_with('/') { host::lan_url(given)? } else { given.to_string() };
                if !url.starts_with("http") {
                    return Err(Error::Invalid("not an address to play".into()));
                }
                self.order(&format!("setPlayerCmd:play:{url}"))?;
            }
            _ => return Err(Error::Unsupported(format!("LinkPlay: {action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let u = LinkPlay { host: host_.to_string(), scheme: RefCell::default(), unit: RefCell::default() }.load().ok()?;
        Some(Found { model: format!("{} · {}", u.model, u.name), device_id: Some(u.id), firmware: u.firmware, ..Found::default() })
    }
}

module!(LinkPlay);
