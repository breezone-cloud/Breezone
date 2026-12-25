//! Jellyfin and Emby: the players connected to the server (the apps of a television, a box, a
//! phone), as `jellyfin-apiclient-python` and `pyEmby` (Home Assistant) drive them. Both servers
//! share this API: `GET /Sessions`, and commands sent to a session.
//!
//! The id of a session changes at each connection: a player is known by the id of its device, and
//! stays listed, off, once it is no longer connected.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Result, State, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;

const TIMEOUT_MS: u32 = 8_000;
/// Players kept: a server also sees the browsers of passing guests.
const MAX_PLAYERS: usize = 24;
const STORE: &str = "players";

pub struct Jellyfin {
    base: String,
    key: String,
    /// The players seen: reference, name.
    players: RefCell<BTreeMap<String, String>>,
}

#[derive(Clone, Debug)]
struct Session {
    reference: String,
    id: String,
    name: String,
    raw: Value,
}

/// "192.168.1.20", "192.168.1.20:8096" or "https://jellyfin.example.com/base".
fn address(typed: &str) -> Option<String> {
    let t = typed.trim().trim_end_matches('/');
    let (scheme, rest) = t.split_once("://").unwrap_or(("http", t));
    let host = rest.split('/').next().unwrap_or_default();
    let ok = !host.is_empty() && matches!(scheme, "http" | "https") && rest.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '/' | '_'));
    if !ok {
        return None;
    }
    let bare = !t.contains("://") && !host.contains(':');
    Some(if bare { format!("http://{host}:8096{}", &rest[host.len()..]) } else { format!("{scheme}://{rest}") })
}

/// A short reference from the id of a device, which may be a long text (FNV-1a).
fn reference(device_id: &str) -> String {
    let h = device_id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().map(str::trim).unwrap_or_default()
}

fn title(item: &Value) -> String {
    let name = text(item, "Name");
    if text(item, "Type") == "Episode" {
        let number = match (item["ParentIndexNumber"].as_i64(), item["IndexNumber"].as_i64()) {
            (Some(s), Some(e)) => format!("S{s:02}E{e:02}"),
            _ => String::new(),
        };
        return [text(item, "SeriesName"), &number, name].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ");
    }
    let artist = item["Artists"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(", ");
    if artist.is_empty() {
        name.to_string()
    } else {
        format!("{name} — {artist}")
    }
}

impl Jellyfin {
    fn ask(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value> {
        // The one form of the key both servers take.
        let auth = format!("MediaBrowser Client=\"Breezone\", Device=\"Breezone\", DeviceId=\"breezone\", Version=\"1\", Token=\"{}\"", self.key);
        let headers = [("Accept", "application/json"), ("Content-Type", "application/json"), ("Authorization", auth.as_str())];
        let body = body.map(|b| b.to_string());
        let a = host::request(method, &format!("{}{path}", self.base), &headers, body.as_ref().map(|b| b.as_bytes()), TIMEOUT_MS)?;
        match a.status {
            200..=299 if a.body.is_empty() => Ok(Value::Null),
            200..=299 => serde_json::from_slice(&a.body).map_err(|_| Error::Invalid("cette adresse ne répond pas comme un serveur Jellyfin ou Emby".into())),
            401 | 403 => Err(Error::Invalid("le serveur refuse cette clé API : créez-en une autre dans son tableau de bord".into())),
            s => Err(Error::Unreachable(format!("Jellyfin: HTTP {s}"))),
        }
    }

    /// The players that take commands, one per device.
    fn sessions(&self) -> Result<Vec<Session>> {
        let mut out: Vec<Session> = vec![];
        for raw in self.ask("GET", "/Sessions", None)?.as_array().into_iter().flatten() {
            let (id, dev) = (text(raw, "Id"), text(raw, "DeviceId"));
            if id.is_empty() || dev.is_empty() || dev == "breezone" || raw["SupportsRemoteControl"] != true {
                continue;
            }
            let reference = reference(dev);
            let name = [text(raw, "DeviceName"), text(raw, "Client")].into_iter().find(|n| !n.is_empty()).unwrap_or("Jellyfin").to_string();
            let s = Session { reference, id: id.to_string(), name, raw: raw.clone() };
            match out.iter_mut().find(|o| o.reference == s.reference) {
                // Two sessions of one device: the one that plays.
                Some(o) if !o.raw["NowPlayingItem"].is_object() => *o = s,
                Some(_) => {}
                None => out.push(s),
            }
        }
        let mut players = self.players.borrow_mut();
        let before = players.len();
        for s in &out {
            if players.len() < MAX_PLAYERS || players.contains_key(&s.reference) {
                players.entry(s.reference.clone()).or_insert_with(|| s.name.clone());
            }
        }
        if players.len() != before {
            host::store_set(STORE, serde_json::to_vec(&*players).ok().as_deref());
        }
        Ok(out)
    }

    fn command(&self, session: &Session, name: &str, arguments: Value) -> Result<()> {
        self.ask("POST", &format!("/Sessions/{}/Command", session.id), Some(json!({"Name": name, "Arguments": arguments}))).map(drop)
    }

    fn play(&self, session: &Session, command: &str) -> Result<()> {
        self.ask("POST", &format!("/Sessions/{}/Playing/{command}", session.id), None).map(drop)
    }
}

fn state(s: &Session) -> State {
    let play = &s.raw["PlayState"];
    let mut out = State::from_iter([("on".to_string(), json!(true)), ("model".to_string(), json!(text(&s.raw, "Client")))]);
    if let Some(v) = play["VolumeLevel"].as_f64() {
        out.insert("volume".into(), json!(v.round().clamp(0.0, 100.0) as i64));
    }
    if let Some(m) = play["IsMuted"].as_bool() {
        out.insert("muted".into(), json!(m));
    }
    let item = &s.raw["NowPlayingItem"];
    out.insert("playing".into(), json!(item.is_object() && play["IsPaused"] != true));
    let shown = title(item);
    if !shown.is_empty() {
        out.insert("title".into(), json!(shown));
    }
    out
}

impl Driver for Jellyfin {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let base = address(config["host"].as_str().unwrap_or_default()).ok_or_else(|| Error::Invalid("invalid address of the server".into()))?;
        let key = secret.as_ref().and_then(|s| s["api_key"].as_str()).map(str::trim).unwrap_or_default().to_string();
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(Error::Invalid("the API key is needed".into()));
        }
        let players = host::store_get(STORE).and_then(|s| serde_json::from_slice(&s).ok()).unwrap_or_default();
        Ok(Jellyfin { base, key, players: RefCell::new(players) })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.ask("GET", "/System/Info", None)?;
        self.sessions()?;
        let kind = if text(&info, "ProductName").to_lowercase().contains("jellyfin") { "Jellyfin" } else { "Emby" };
        Ok(Described {
            model: format!("{kind} · {}", text(&info, "ServerName")),
            firmware: Some(text(&info, "Version").to_string()).filter(|v| !v.is_empty()),
            identity: Some(text(&info, "Id").to_string()).filter(|v| !v.is_empty()),
            devices: self.players.borrow().iter().map(|(r, name)| device(r.clone(), "media.tv", &["media.tv@1"], name.clone())).collect(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let sessions = self.sessions()?;
        let off = || State::from_iter([("on".to_string(), json!(false)), ("playing".to_string(), json!(false))]);
        Ok(self.players.borrow().keys().map(|r| (r.clone(), sessions.iter().find(|s| s.reference == *r).map_or_else(off, state))).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != "media.tv" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let sessions = self.sessions()?;
        let s = sessions.iter().find(|s| s.reference == reference).ok_or_else(|| Error::Unreachable("ce lecteur n'est pas connecté au serveur : ouvrez son application".into()))?;
        match action {
            "set" => {
                if params.contains_key("on") {
                    return Err(Error::Unsupported("ce lecteur ne peut être ni allumé ni éteint depuis Breezone".into()));
                }
                if let Some(v) = params.get("volume").and_then(Value::as_f64) {
                    self.command(s, "SetVolume", json!({"Volume": (v.clamp(0.0, 100.0).round() as i64).to_string()}))?;
                }
                if let Some(m) = params.get("muted").and_then(Value::as_bool) {
                    self.command(s, if m { "Mute" } else { "Unmute" }, json!({}))?;
                }
            }
            "key" => match params.get("key").and_then(Value::as_str).unwrap_or_default() {
                "play_pause" => self.play(s, "PlayPause")?,
                "channel_up" => self.play(s, "NextTrack")?,
                "channel_down" => self.play(s, "PreviousTrack")?,
                key => {
                    let name = match key {
                        "up" => "MoveUp",
                        "down" => "MoveDown",
                        "left" => "MoveLeft",
                        "right" => "MoveRight",
                        "ok" => "Select",
                        "back" => "Back",
                        "home" => "GoHome",
                        "menu" => "ToggleContextMenu",
                        "volume_up" => "VolumeUp",
                        "volume_down" => "VolumeDown",
                        "mute" => "ToggleMute",
                        k => return Err(Error::Unsupported(format!("Jellyfin: key {k}"))),
                    };
                    self.command(s, name, json!({}))?;
                }
            },
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let kinds: Vec<Value> = self.sessions()?.iter().map(|s| json!({"client": s.raw["Client"], "commands": s.raw["SupportedCommands"]})).collect();
        Ok(json!({"players": self.players.borrow().len(), "connected": kinds}))
    }
}

module!(Jellyfin);
