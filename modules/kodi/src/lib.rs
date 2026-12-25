//! Kodi, on the local network: its JSON-RPC over HTTP (`POST /jsonrpc`, port 8080), as `pykodi`
//! (Home Assistant) uses it. What plays, the volume, the playback and the keys of the remote.
//! Kodi can neither be started nor put to sleep from here: that depends on the machine it runs on.

#[cfg(test)]
mod tests;

use base64::Engine;
use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};

const TIMEOUT_MS: u32 = 5_000;
const PLAYER: &str = "player";

pub struct Kodi {
    /// With its port.
    host: String,
    authorization: Option<String>,
}

/// "192.168.1.20" or "kodi.local:8081", with its port.
fn address(typed: &str) -> Option<String> {
    let h = typed.trim().trim_start_matches("http://").trim_end_matches('/');
    if h.is_empty() || !h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
        return None;
    }
    Some(if h.contains(':') { h.to_string() } else { format!("{h}:8080") })
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().map(str::trim).unwrap_or_default()
}

/// The title shown: "Show · S01E02 · Title", "Artist — Title", "Channel · Programme".
fn title(item: &Value) -> String {
    let own = [text(item, "title"), text(item, "label")].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
    let mut parts: Vec<String> = vec![];
    match text(item, "type") {
        "episode" => {
            parts.push(text(item, "showtitle").to_string());
            if let (Some(s), Some(e)) = (item["season"].as_i64().filter(|n| *n >= 0), item["episode"].as_i64().filter(|n| *n >= 0)) {
                parts.push(format!("S{s:02}E{e:02}"));
            }
            parts.push(own.to_string());
        }
        "channel" => {
            let channel = [text(item, "channel"), text(item, "label")].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
            parts.push(channel.to_string());
            if own != channel {
                parts.push(own.to_string());
            }
        }
        _ => {
            let artist = item["artist"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
            return if artist.is_empty() || own.is_empty() { own.to_string() } else { format!("{own} — {artist}") };
        }
    }
    parts.retain(|p| !p.is_empty());
    parts.join(" · ")
}

impl Kodi {
    fn call(&self, method: &str, params: Value) -> Result<Value> {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
        let mut headers = vec![("Content-Type", "application/json")];
        if let Some(a) = &self.authorization {
            headers.push(("Authorization", a));
        }
        let a = host::request("POST", &format!("http://{}/jsonrpc", self.host), &headers, Some(body.as_bytes()), TIMEOUT_MS)?;
        match a.status {
            200 => {}
            401 => return Err(Error::Invalid("Kodi refuse l'utilisateur ou le mot de passe de son contrôle à distance".into())),
            s => return Err(Error::Unreachable(format!("Kodi {}: HTTP {s}", self.host))),
        }
        let mut v = a.json()?;
        if v["error"].is_object() {
            return Err(Error::Invalid(format!("Kodi: {method}: {}", text(&v["error"], "message"))));
        }
        Ok(v["result"].take())
    }

    /// The player to follow: a film before a music, pictures never.
    fn active(&self) -> Result<Option<i64>> {
        let players = self.call("Player.GetActivePlayers", json!({}))?;
        let of = |kind: &str| players.as_array().into_iter().flatten().find(|p| p["type"] == kind)?["playerid"].as_i64();
        Ok(of("video").or_else(|| of("audio")))
    }

    fn playing(&self) -> Result<i64> {
        self.active()?.ok_or_else(|| Error::Invalid("Kodi ne lit rien pour l'instant".into()))
    }

    fn application(&self) -> Result<Value> {
        self.call("Application.GetProperties", json!({"properties": ["volume", "muted", "name", "version"]}))
    }

    fn key(&self, key: &str) -> Result<()> {
        let (method, params) = match key {
            "up" => ("Input.Up", json!({})),
            "down" => ("Input.Down", json!({})),
            "left" => ("Input.Left", json!({})),
            "right" => ("Input.Right", json!({})),
            "ok" => ("Input.Select", json!({})),
            "back" => ("Input.Back", json!({})),
            "home" => ("Input.Home", json!({})),
            "menu" => ("Input.ContextMenu", json!({})),
            "info" => ("Input.Info", json!({})),
            "volume_up" => ("Application.SetVolume", json!({"volume": "increment"})),
            "volume_down" => ("Application.SetVolume", json!({"volume": "decrement"})),
            "mute" => ("Application.SetMute", json!({"mute": "toggle"})),
            "play_pause" => ("Player.PlayPause", json!({"playerid": self.playing()?, "play": "toggle"})),
            "channel_up" => ("Player.GoTo", json!({"playerid": self.playing()?, "to": "next"})),
            "channel_down" => ("Player.GoTo", json!({"playerid": self.playing()?, "to": "previous"})),
            k => return Err(Error::Unsupported(format!("Kodi: key {k}"))),
        };
        self.call(method, params).map(drop)
    }
}

impl Driver for Kodi {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host = address(config["host"].as_str().unwrap_or_default()).ok_or_else(|| Error::Invalid("invalid Kodi address".into()))?;
        let user = config["username"].as_str().map(str::trim).filter(|u| !u.is_empty());
        let password = secret.as_ref().and_then(|s| s["password"].as_str()).filter(|p| !p.is_empty());
        let authorization = (user.is_some() || password.is_some())
            .then(|| format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", user.unwrap_or("kodi"), password.unwrap_or_default()))));
        Ok(Kodi { host, authorization })
    }

    fn describe(&self) -> Result<Described> {
        let a = self.application()?;
        let version = a["version"]["major"].as_i64().map(|m| format!("{m}.{}", a["version"]["minor"].as_i64().unwrap_or(0)));
        Ok(Described { model: "Kodi".into(), firmware: version, identity: None, devices: vec![device(PLAYER, "media.tv", &["media.tv@1"], "Kodi")] })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let a = self.application()?;
        let mut s = State::new();
        s.insert("on".into(), json!(true));
        s.insert("model".into(), json!("Kodi"));
        if let Some(v) = a["volume"].as_f64() {
            s.insert("volume".into(), json!(v.round().clamp(0.0, 100.0) as i64));
        }
        if let Some(m) = a["muted"].as_bool() {
            s.insert("muted".into(), json!(m));
        }
        s.insert("playing".into(), json!(false));
        if let Some(id) = self.active()? {
            let p = self.call("Player.GetProperties", json!({"playerid": id, "properties": ["speed"]}))?;
            s.insert("playing".into(), json!(p["speed"].as_i64().unwrap_or(0) != 0));
            let item = self.call("Player.GetItem", json!({"playerid": id, "properties": ["title", "showtitle", "season", "episode", "artist", "channel"]}))?;
            let shown = title(&item["item"]);
            if !shown.is_empty() {
                s.insert("title".into(), json!(shown));
            }
        }
        Ok(vec![(PLAYER.into(), s)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (trait_name, action) {
            ("media.tv", "set") => {
                if params.contains_key("on") {
                    return Err(Error::Unsupported("Kodi ne peut être ni allumé ni éteint depuis Breezone".into()));
                }
                if let Some(v) = params.get("volume").and_then(Value::as_f64) {
                    self.call("Application.SetVolume", json!({"volume": v.clamp(0.0, 100.0).round() as i64}))?;
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    self.call("Application.SetMute", json!({"mute": m}))?;
                }
            }
            ("media.tv", "key") => self.key(params.get("key").and_then(Value::as_str).unwrap_or_default())?,
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let port = announced?["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0);
        let name = announced?["name"].as_str().map(str::to_string);
        // Its port is part of its address when it is not the usual one.
        let host = port.filter(|p| *p != 8080).map(|p| format!("{host_}:{p}"));
        Some(Found { model: "Kodi".into(), note: name.map(|n| format!("« {n} »")), host, ..Found::default() })
    }
}

module!(Kodi);
