//! Flipr pool analysers and their Hub (a socket for the pump), through their cloud, as `flipr-api`
//! (Home Assistant) uses it:
//!
//!   POST /OAuth2/token (grant_type=password) → {access_token, expires_in}
//!   GET  /modules → [{Serial, ModuleType_Id: 1 analyser | 2 Hub}]
//!   GET  /modules/{serial}/NewResume → {Current: {DateTime, Temperature, PH, Desinfectant, …}}
//!   GET  /hub/{serial}/state · PUT /hub/{serial}/mode/{mode} · POST /hub/{serial}/Manual/{True|False}
//!
//! An analyser measures once an hour at most.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, State, Value};
use std::cell::RefCell;
use std::fmt::Write;

const API: &str = "https://apis.goflipr.com";
const TIMEOUT_MS: u32 = 20_000;
/// The modes of the Hub, and their names.
const MODES: [(&str, &str); 3] = [("auto", "Automatique"), ("manual", "Manuel"), ("planning", "Programme")];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Analyser,
    Hub,
}

pub struct Flipr {
    email: String,
    password: String,
    /// The token, and until when.
    token: RefCell<Option<(String, i64)>>,
    modules: RefCell<Vec<(String, Kind)>>,
}

fn refused() -> Error {
    Error::Invalid("Flipr refuse cet e-mail ou ce mot de passe".into())
}

fn form(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            // Writing to a text never fails.
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

impl Flipr {
    fn token(&self) -> Result<String> {
        let now = host::now();
        if let Some((t, _)) = self.token.borrow().as_ref().filter(|(_, until)| now < *until) {
            return Ok(t.clone());
        }
        let body = format!("grant_type=password&username={}&password={}", form(&self.email), form(&self.password));
        let a = host::request("POST", &format!("{API}/OAuth2/token"), &[("Content-Type", "application/x-www-form-urlencoded")], Some(body.as_bytes()), TIMEOUT_MS)?;
        let v = a.json().unwrap_or(Value::Null);
        match (a.status, v["access_token"].as_str().filter(|t| t.chars().all(|c| c.is_ascii_graphic()))) {
            (200, Some(t)) => {
                *self.token.borrow_mut() = Some((t.to_string(), now + v["expires_in"].as_i64().unwrap_or(3600) - 60));
                Ok(t.to_string())
            }
            (400 | 401 | 403, _) => Err(refused()),
            (s, _) => Err(Error::Unreachable(format!("Flipr: HTTP {s}"))),
        }
    }

    fn call(&self, method: &str, path: &str) -> Result<Value> {
        let auth = format!("Bearer {}", self.token()?);
        // An empty body: some servers want its length.
        let body = (method != "GET").then_some(&b""[..]);
        let a = host::request(method, &format!("{API}/{path}"), &[("Authorization", &auth), ("Cache-Control", "no-cache")], body, TIMEOUT_MS)?;
        match a.status {
            200..=299 => Ok(a.json().unwrap_or(Value::Null)),
            401 => {
                *self.token.borrow_mut() = None;
                Err(Error::Unreachable("Flipr: the session ended".into()))
            }
            s => Err(Error::Unreachable(format!("Flipr: HTTP {s}"))),
        }
    }

    fn load(&self) -> Result<Vec<(String, Kind)>> {
        let v = self.call("GET", "modules")?;
        let read = |m: &Value| {
            let serial = m["Serial"].as_str().map(str::trim).filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric()))?;
            let kind = match m["ModuleType_Id"].as_i64()? {
                1 => Kind::Analyser,
                2 => Kind::Hub,
                _ => return None,
            };
            Some((serial.to_string(), kind))
        };
        let all: Vec<_> = v.as_array().into_iter().flatten().filter_map(read).collect();
        *self.modules.borrow_mut() = all.clone();
        Ok(all)
    }

    fn modules(&self) -> Result<Vec<(String, Kind)>> {
        let known = self.modules.borrow().clone();
        if known.is_empty() {
            self.load()
        } else {
            Ok(known)
        }
    }

    fn pool(&self, serial: &str) -> Result<Vec<(String, State)>> {
        let v = self.call("GET", &format!("modules/{serial}/NewResume"))?;
        let now = &v["Current"];
        let mut out = vec![];
        if let Some(t) = now["Temperature"].as_f64() {
            let mut s = State::from_iter([("temperature".to_string(), json!(t))]);
            if let Some(b) = now["Battery"]["Deviation"].as_f64() {
                s.insert("battery".into(), json!((b * 100.0).round().clamp(0.0, 100.0)));
            }
            out.push((serial.to_string(), s));
        }
        for (key, field, unit) in [("ph", "PH", "pH"), ("chlorine", "Desinfectant", "mg/L"), ("redox", "OxydoReductionPotentiel", "mV")] {
            if let Some(x) = now[field]["Value"].as_f64() {
                out.push((format!("{serial}/{key}"), State::from_iter([("value".to_string(), json!(x)), ("unit".to_string(), json!(unit))])));
            }
        }
        Ok(out)
    }

    fn hub(&self, serial: &str) -> Result<Vec<(String, State)>> {
        let v = self.call("GET", &format!("hub/{serial}/state"))?;
        let on = v["stateEquipment"].as_bool().or_else(|| v["stateEquipment"].as_i64().map(|n| n != 0));
        let mode = v["behavior"].as_str().unwrap_or_default().to_lowercase();
        let mut out = vec![];
        if let Some(on) = on {
            out.push((serial.to_string(), State::from_iter([("on".to_string(), json!(on))])));
        }
        if let Some((_, name)) = MODES.iter().find(|(m, _)| *m == mode) {
            out.push((format!("{serial}/mode"), State::from_iter([("value".to_string(), json!(name)), ("options".to_string(), json!(MODES.map(|(_, n)| n)))])));
        }
        Ok(out)
    }
}

impl Driver for Flipr {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let email = config["email"].as_str().map(str::trim).filter(|s| !s.is_empty()).ok_or_else(refused)?;
        let password = secret.and_then(|s| s["password"].as_str().map(str::to_string)).filter(|s| !s.is_empty()).ok_or_else(refused)?;
        Ok(Flipr { email: email.to_string(), password, token: RefCell::default(), modules: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let all = self.load()?;
        if all.is_empty() {
            return Err(Error::Invalid("aucun appareil Flipr dans ce compte".into()));
        }
        let analysers = all.iter().filter(|(_, k)| *k == Kind::Analyser).count();
        let mut devices = vec![];
        for (serial, kind) in &all {
            if *kind == Kind::Hub {
                devices.push(device(serial.clone(), "generic.switch", &["generic.switch@1"], "Pompe de la piscine"));
                devices.push(device(format!("{serial}/mode"), "select", &["generic.select@1"], "Pompe de la piscine – mode"));
                continue;
            }
            let name = if analysers > 1 { format!("Piscine {serial}") } else { "Piscine".into() };
            devices.push(device(serial.clone(), "sensor", &["environment.sensor@1"], name.clone()));
            for (key, label) in [("ph", "pH"), ("chlorine", "chlore"), ("redox", "redox")] {
                devices.push(device(format!("{serial}/{key}"), "sensor", &["generic.sensor@1"], format!("{name} – {label}")));
            }
        }
        let first = all.first().map(|(s, _)| format!("flipr-{s}"));
        Ok(Described { model: "Flipr".into(), firmware: None, identity: first, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = vec![];
        for (serial, kind) in self.modules()? {
            out.extend(if kind == Kind::Hub { self.hub(&serial)? } else { self.pool(&serial)? });
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (serial, what) = reference.split_once('/').unwrap_or((reference, ""));
        if action != "set" || !self.modules()?.iter().any(|(s, k)| s == serial && *k == Kind::Hub) {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        if what == "mode" {
            let said = params.get("value").and_then(Value::as_str).unwrap_or_default();
            let (mode, _) = MODES.iter().find(|(_, n)| *n == said).ok_or_else(|| Error::Invalid(format!("{said}: no such choice")))?;
            self.call("PUT", &format!("hub/{serial}/mode/{mode}"))?;
        } else {
            let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("nothing to change".into()))?;
            // In another mode, the Hub would turn it back by itself.
            self.call("PUT", &format!("hub/{serial}/mode/manual"))?;
            self.call("POST", &format!("hub/{serial}/Manual/{}", if on { "True" } else { "False" }))?;
        }
        host::changed();
        Ok(())
    }
}

module!(Flipr);
