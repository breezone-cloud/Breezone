//! DoorBird door stations on the local network, through their LAN API (HTTP, Basic authentication):
//!
//!   GET /bha-api/info.cgi → {BHA: {RETURNCODE, VERSION: [{FIRMWARE, WIFI_MAC_ADDR, RELAYS, DEVICE-TYPE}]}}
//!   GET /bha-api/image.cgi · /light-on.cgi · /open-door.cgi?r={relay}
//!   GET /bha-api/monitor.cgi?ring=doorbell,motionsensor → an endless answer: `doorbell:H`, `motionsensor:L`…
//!   rtsp://{host}/mpeg/media.amp
//!
//! The endless answer is a TCP stream kept by Breezone, asked with a request written here.

#[cfg(test)]
mod tests;

use base64::Engine;
use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Picture, Result, State, Value};
use std::cell::{Cell, RefCell};

const TIMEOUT_MS: u32 = 10_000;
const MONITOR: &str = "/bha-api/monitor.cgi?ring=doorbell,motionsensor";
/// The stream says something every few seconds; silent that long, it is dead.
const SILENT_S: i64 = 180;
const RETRY_S: i64 = 60;
/// A motion whose end was missed.
const MOTION_S: i64 = 60;
const MAX_LINE: usize = 4096;

struct Stream {
    subscription: u32,
    /// What came after the last whole line.
    rest: Vec<u8>,
}

#[derive(Default, Clone, Copy)]
struct Seen {
    ringing: bool,
    motion_at: Option<i64>,
    last: Option<(&'static str, i64)>,
}

pub struct DoorBird {
    host: String,
    user: String,
    password: String,
    relays: RefCell<Vec<String>>,
    stream: RefCell<Option<Stream>>,
    heard_at: Cell<i64>,
    tried_at: Cell<i64>,
    seen: Cell<Seen>,
}

fn refused() -> Error {
    Error::Invalid("DoorBird refuse cet utilisateur ou ce mot de passe : prenez ceux d'un utilisateur créé dans son application".into())
}

fn denied() -> Error {
    Error::Invalid("cet utilisateur DoorBird n'a pas le droit nécessaire : donnez-lui « Regarder en permanence » et « API » dans son application".into())
}

/// A relay as the unit names it: "1", or "ghchdi@1" for that of a door controller.
fn valid_relay(r: &str) -> bool {
    !r.is_empty() && r.len() <= 40 && r.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '@' | '-' | '_'))
}

impl DoorBird {
    fn auth(&self) -> String {
        format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", self.user, self.password)))
    }

    fn get(&self, path: &str) -> Result<host::Answer> {
        let a = host::request("GET", &format!("http://{}{path}", self.host), &[("Authorization", &self.auth())], None, TIMEOUT_MS)?;
        match a.status {
            200 => Ok(a),
            401 => Err(refused()),
            204 | 403 => Err(denied()),
            s => Err(Error::Unreachable(format!("DoorBird {}: HTTP {s}", self.host))),
        }
    }

    fn info(&self) -> Result<Value> {
        let v = self.get("/bha-api/info.cgi")?.json()?;
        let info = v["BHA"]["VERSION"][0].clone();
        if !info.is_object() {
            return Err(Error::Invalid(format!("{}: not a DoorBird", self.host)));
        }
        let relays: Vec<String> = info["RELAYS"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|r| valid_relay(r)).map(str::to_string).collect();
        // The oldest ones do not tell their only relay.
        *self.relays.borrow_mut() = if relays.is_empty() { vec!["1".into()] } else { relays };
        Ok(info)
    }

    fn streaming(&self) -> bool {
        self.stream.borrow().is_some() && host::now() - self.heard_at.get() < SILENT_S
    }

    fn close_stream(&self) {
        if let Some(s) = self.stream.borrow_mut().take() {
            host::unsubscribe(s.subscription);
        }
    }

    fn listen(&self) {
        let now = host::now();
        if self.streaming() || now - self.tried_at.get() < RETRY_S {
            return;
        }
        self.tried_at.set(now);
        self.close_stream();
        let address = if self.host.contains(':') { self.host.clone() } else { format!("{}:80", self.host) };
        let ask = format!("GET {MONITOR} HTTP/1.1\r\nHost: {}\r\nAuthorization: {}\r\nAccept: */*\r\nConnection: keep-alive\r\n\r\n", self.host, self.auth());
        let opened = host::subscribe(&format!("tcp://{address}")).and_then(|s| host::send(s, ask.as_bytes()).inspect_err(|_| host::unsubscribe(s)).map(|()| s));
        match opened {
            Ok(subscription) => {
                *self.stream.borrow_mut() = Some(Stream { subscription, rest: vec![] });
                self.heard_at.set(now);
            }
            Err(e) => host::log("info", &format!("DoorBird events not heard ({e:?})")),
        }
    }

    /// A line of the stream; false when the unit refused it.
    fn heard(&self, line: &str) -> bool {
        let now = host::now();
        let mut seen = self.seen.get();
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("HTTP/1.") {
            return rest.split(' ').nth(1) == Some("200");
        }
        let Some((event, level)) = line.split_once(':') else { return true };
        match (event, level.trim()) {
            ("doorbell", "H") if !seen.ringing => {
                seen.ringing = true;
                seen.last = Some(("ring", now));
                host::pressed("door", 1, "single");
            }
            ("doorbell", "L") => seen.ringing = false,
            ("motionsensor", "H") => {
                if seen.motion_at.is_none() && !seen.ringing {
                    seen.last = Some(("motion", now));
                }
                seen.motion_at = Some(now);
            }
            ("motionsensor", "L") => seen.motion_at = None,
            _ => return true,
        }
        self.seen.set(seen);
        host::changed();
        true
    }
}

impl Driver for DoorBird {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let h = config["host"].as_str().map(|h| h.trim().trim_start_matches("http://").trim_end_matches('/')).unwrap_or_default();
        if h.is_empty() || !h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid address".into()));
        }
        let user = config["username"].as_str().map(str::trim).filter(|u| !u.is_empty()).ok_or_else(refused)?;
        let password = secret.and_then(|s| s["password"].as_str().map(str::to_string)).filter(|p| !p.is_empty()).ok_or_else(refused)?;
        Ok(DoorBird {
            host: h.to_string(),
            user: user.to_string(),
            password,
            relays: RefCell::default(),
            stream: RefCell::default(),
            heard_at: Cell::new(0),
            tried_at: Cell::new(0),
            seen: Cell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.info()?;
        let text = |k: &str| info[k].as_str().map(str::trim).filter(|s| !s.is_empty());
        let mut devices = vec![device("door", "doorbell", &["camera@1", "button@1"], "Sonnette DoorBird")];
        let relays = self.relays.borrow();
        for r in relays.iter() {
            let name = if relays.len() == 1 { "Ouverture de la porte".into() } else { format!("Ouverture de la porte ({r})") };
            devices.push(device(format!("relay-{r}"), "lock", &["lock@1"], name));
        }
        devices.push(device("light", "other", &["generic.button@1"], "Éclairage de nuit DoorBird"));
        let mac = text("PRIMARY_MAC_ADDR").or_else(|| text("WIFI_MAC_ADDR"));
        Ok(Described {
            model: text("DEVICE-TYPE").unwrap_or("DoorBird").to_string(),
            firmware: text("FIRMWARE").map(str::to_string),
            identity: mac.map(|m| format!("doorbird-{}", m.to_lowercase())),
            devices,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        if self.relays.borrow().is_empty() || !self.streaming() {
            // Without its events, the unit is asked whether it is there.
            self.info()?;
        }
        self.listen();
        let now = host::now();
        let mut seen = self.seen.get();
        seen.motion_at = seen.motion_at.filter(|at| now - at < MOTION_S);
        self.seen.set(seen);
        let mut door = State::new();
        door.insert("online".into(), json!(true));
        door.insert("motion".into(), json!(seen.motion_at.is_some()));
        door.insert("live".into(), json!(true));
        door.insert("image_at".into(), json!(now - now % 60));
        door.insert("buttons".into(), json!(1));
        if let Some((event, at)) = seen.last {
            door.insert("last_event".into(), json!(event));
            door.insert("last_event_at".into(), json!(at));
        }
        let mut out = vec![("door".to_string(), door), ("light".into(), State::new())];
        for r in self.relays.borrow().iter() {
            // A relay opens for a moment, then the door is locked again.
            out.push((format!("relay-{r}"), State::from_iter([("locked".into(), json!(true)), ("status".into(), json!("locked")), ("openable".into(), json!(true))])));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let locked = params.get("locked").and_then(Value::as_bool);
        let path = match (reference, reference.strip_prefix("relay-"), action) {
            ("light", _, "press") => "/bha-api/light-on.cgi".to_string(),
            // It locks itself again.
            (_, Some(_), "set") if locked == Some(true) => return Ok(()),
            (_, Some(r), "set" | "open") if valid_relay(r) => format!("/bha-api/open-door.cgi?r={r}"),
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        };
        let v = self.get(&path)?.json().unwrap_or(Value::Null);
        match v["BHA"]["RETURNCODE"].as_str() {
            None | Some("1") => Ok(()),
            Some(code) => Err(Error::Invalid(format!("DoorBird: refused ({code})"))),
        }
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let lines: Vec<String> = match self.stream.borrow_mut().as_mut() {
            Some(s) if s.subscription == subscription => {
                s.rest.extend_from_slice(data);
                let end = s.rest.iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
                let whole: Vec<u8> = s.rest.drain(..end).collect();
                if s.rest.len() > MAX_LINE {
                    s.rest.clear();
                }
                String::from_utf8_lossy(&whole).lines().map(str::to_string).collect()
            }
            _ => return Ok(()),
        };
        self.heard_at.set(host::now());
        for l in lines {
            if !self.heard(&l) {
                host::log("info", &format!("DoorBird events refused: {l}"));
                self.close_stream();
                break;
            }
        }
        Ok(())
    }

    fn picture(&self, _reference: &str) -> Result<Picture> {
        let a = self.get("/bha-api/image.cgi")?;
        if !a.body.starts_with(b"\xff\xd8") {
            return Err(Error::Unreachable("DoorBird: no picture".into()));
        }
        Ok(Picture { data: a.body, media_type: "image/jpeg".into() })
    }

    fn live_stream(config: Value, secret: Option<Value>, _reference: &str) -> Result<Value> {
        let d = DoorBird::open(config, secret)?;
        let name = d.host.split(':').next().unwrap_or_default();
        Ok(json!({"url": format!("rtsp://{name}/mpeg/media.amp"), "username": d.user, "password": d.password}))
    }

    fn identify(_host: &str, announced: Option<&Value>) -> Option<Found> {
        // It answers nothing without a user: what it announces is enough (other cameras announce
        // the same service).
        let said = announced?.to_string().to_lowercase().replace([':', '-'], "");
        let mac = said.find("1ccae3").and_then(|i| said.get(i..i + 12)).map(str::to_string);
        (mac.is_some() || said.contains("doorbird")).then(|| Found {
            model: "DoorBird".into(),
            note: Some("identifiant et mot de passe d'un utilisateur DoorBird".into()),
            mac: mac.filter(|m| m.chars().all(|c| c.is_ascii_hexdigit())),
            ..Found::default()
        })
    }

    fn close(&self) {
        self.close_stream();
    }
}

module!(DoorBird);
