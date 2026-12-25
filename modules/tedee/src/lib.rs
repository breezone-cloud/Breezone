//! Tedee locks through their bridge, on the local network (`http://{bridge}/v1.0`), as its local
//! API is documented:
//!
//!   GET  /bridge · /lock → [{id, name, type, state, jammed, isConnected, batteryLevel, doorState}]
//!   POST /lock/{id}/lock · /unlock?mode=3 (without the latch) · /pull (opens the door)
//!
//! The token goes hashed with the time (`sha256(token + ms) + ms`), or plain when the bridge is set
//! that way: what the bridge accepted first is kept.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, State, Value};
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::fmt::Write;

const TIMEOUT_MS: u32 = 10_000;

fn refused() -> Error {
    Error::Invalid("le pont Tedee refuse ce jeton : copiez celui de son API locale dans l'application Tedee".into())
}

/// Kind of a device of the bridge: a keypad is not a lock.
fn is_lock(l: &Value) -> bool {
    !matches!(l["type"].as_i64(), Some(3 | 10))
}

fn status(l: &Value) -> Option<&'static str> {
    if l["jammed"] == 1 || l["jammed"] == true {
        return Some("jammed");
    }
    match l["state"].as_i64()? {
        // Half open, the bolt is not in the frame.
        2 | 3 => Some("unlocked"),
        4 => Some("unlocking"),
        5 => Some("locking"),
        6 => Some("locked"),
        7 | 255 => Some("open"),
        8 => Some("opening"),
        _ => None,
    }
}

pub struct Tedee {
    host: String,
    token: String,
    plain: Cell<bool>,
    /// The last time given, in milliseconds: the bridge wants it to grow.
    stamp: Cell<i64>,
}

impl Tedee {
    fn key(&self, plain: bool) -> String {
        if plain {
            return self.token.clone();
        }
        let ms = (host::now() * 1000).max(self.stamp.get() + 1);
        self.stamp.set(ms);
        let digest = Sha256::digest(format!("{}{ms}", self.token));
        let mut out = digest.iter().fold(String::new(), |mut s, b| {
            // Writing to a text never fails.
            let _ = write!(s, "{b:02x}");
            s
        });
        out.push_str(&ms.to_string());
        out
    }

    fn call(&self, method: &str, path: &str) -> Result<Value> {
        let url = format!("http://{}/v1.0{path}", self.host);
        let send = |plain: bool| host::request(method, &url, &[("api_token", &self.key(plain))], None, TIMEOUT_MS);
        let mut a = send(self.plain.get())?;
        if a.status == 401 {
            let other = !self.plain.get();
            a = send(other)?;
            if a.status == 401 {
                return Err(refused());
            }
            self.plain.set(other);
        }
        match a.status {
            200..=299 => Ok(a.json().unwrap_or(Value::Null)),
            405 | 406 => Err(Error::Unreachable("la serrure Tedee n'est pas à portée de son pont".into())),
            429 => Err(Error::Unreachable("Tedee: too many requests".into())),
            s => Err(Error::Unreachable(format!("Tedee {}: HTTP {s}", self.host))),
        }
    }

    fn locks(&self) -> Result<Vec<(i64, Value)>> {
        let v = self.call("GET", "/lock")?;
        let all = v.as_array().ok_or_else(|| Error::Invalid(format!("{}: not a Tedee bridge", self.host)))?;
        Ok(all.iter().filter(|l| is_lock(l)).filter_map(|l| Some((l["id"].as_i64()?, l.clone()))).collect())
    }
}

/// The door, when a sensor of it is paired: open or not.
fn door(l: &Value) -> Option<bool> {
    match l["doorState"].as_i64()? {
        2 => Some(true),
        3 => Some(false),
        _ => None,
    }
}

impl Driver for Tedee {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let h = config["host"].as_str().map(|h| h.trim().trim_start_matches("http://").trim_end_matches('/')).unwrap_or_default();
        if h.is_empty() || !h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid address".into()));
        }
        let token = secret.and_then(|s| s["token"].as_str().map(|t| t.trim().to_string())).filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_graphic()));
        Ok(Tedee { host: h.to_string(), token: token.ok_or_else(refused)?, plain: Cell::new(false), stamp: Cell::new(0) })
    }

    fn describe(&self) -> Result<Described> {
        let bridge = self.call("GET", "/bridge")?;
        let mut devices = vec![];
        for (id, l) in self.locks()? {
            let name = l["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("Tedee").to_string();
            devices.push(device(format!("lock-{id}"), "lock", &["lock@1"], name.clone()));
            // 0: no door sensor paired.
            if l["doorState"].as_i64().is_some_and(|d| d > 0) {
                devices.push(device(format!("door-{id}"), "sensor", &["sensor.contact@1"], format!("{name} – porte")));
            }
        }
        let serial = bridge["serialNumber"].as_str().filter(|s| !s.is_empty());
        Ok(Described { model: "Tedee Bridge".into(), firmware: bridge["version"].as_str().map(str::to_string), identity: serial.map(|s| format!("tedee-{s}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = vec![];
        for (id, l) in self.locks()? {
            // Out of the reach of the bridge, its state is an old one.
            if l["isConnected"] == 0 || l["isConnected"] == false {
                continue;
            }
            if let Some(status) = status(&l) {
                let mut s = State::new();
                s.insert("locked".into(), json!(status == "locked"));
                s.insert("status".into(), json!(status));
                s.insert("openable".into(), json!(l["deviceSettings"]["pullSpringEnabled"] == 1 || l["deviceSettings"]["pullSpringEnabled"] == true));
                if let Some(b) = l["batteryLevel"].as_f64().filter(|b| (0.0..=100.0).contains(b)) {
                    s.insert("battery".into(), json!(b));
                }
                out.push((format!("lock-{id}"), s));
            }
            if let Some(open) = door(&l) {
                out.push((format!("door-{id}"), State::from_iter([("open".to_string(), json!(open))])));
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let id = reference.strip_prefix("lock-").and_then(|i| i.parse::<i64>().ok()).filter(|_| trait_name == "lock");
        let id = id.ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
        let path = match (action, params.get("locked").and_then(Value::as_bool)) {
            ("set", Some(true)) => "lock",
            // Never opens the door by itself: that is `open`.
            ("set", Some(false)) => "unlock?mode=3",
            ("open", _) => "pull",
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        };
        self.call("POST", &format!("/lock/{id}/{path}"))?;
        host::changed();
        Ok(())
    }
}

module!(Tedee);
