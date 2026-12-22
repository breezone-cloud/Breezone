//! Nuki locks and openers through their bridge (HTTP API 1.13, port 8080), as `pynuki` (Home
//! Assistant) uses it. The bridge gives its token to who asks while its button is pressed; each
//! request carries it encrypted (`ctoken`), never in the clear.
//!
//!   GET /auth        the token, once the button is pressed
//!   GET /info        the bridge
//!   GET /list        its devices with their last known state (no Bluetooth: spares their battery)
//!   GET /lockAction  what a lock does, without waiting for it (`noWait`)
//!
//! The bridge serves one request at a time and drops those that come too close: half a second is
//! left between two.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Paired, PairedSource, Result, State, Value};
use crypto_secretbox::aead::{Aead, KeyInit};
use crypto_secretbox::{Key, Nonce, XSalsa20Poly1305};
use sha2::{Digest, Sha256};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Write as _;

const PORT: u16 = 8080;
const TIMEOUT_MS: u32 = 8_000;
const GAP_MS: u32 = 500;
/// The bridge holds `/auth` for 30 s, until its button is pressed.
const PRESS_MS: u32 = 30_000;

const OPENER: i64 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Kind {
    code: i64,
    /// An opener left in its continuous mode: every ring opens.
    continuous: bool,
}

fn continuous(d: &Value) -> bool {
    d["mode"].as_i64().or_else(|| d["lastKnownState"]["mode"].as_i64()) == Some(3)
}

pub struct Nuki {
    host: String,
    token: String,
    asked: Cell<bool>,
    /// The devices, as `/list` gave them last.
    kinds: RefCell<HashMap<String, Kind>>,
    /// The last ring told of each opener.
    rings: RefCell<HashMap<String, String>>,
}

fn hex(b: &[u8]) -> String {
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

/// "2026-12-22T18:00:00Z" from Unix seconds.
fn iso(at: i64) -> String {
    let (days, s) = (at.div_euclid(86_400), at.rem_euclid(86_400));
    // Days to a civil date (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

/// The token as a request carries it: the time and a number, sealed with the SHA-256 of the token.
fn sealed(token: &str, at: i64, number: u16, nonce: [u8; 24]) -> Result<String> {
    let key = Sha256::digest(token.as_bytes());
    let mut k = Key::default();
    k.copy_from_slice(&key);
    let mut n = Nonce::default();
    n.copy_from_slice(&nonce);
    let c = XSalsa20Poly1305::new(&k).encrypt(&n, format!("{},{number}", iso(at)).as_bytes()).map_err(|_| Error::Invalid("Nuki: the token cannot be sealed".into()))?;
    Ok(format!("ctoken={}&nonce={}", hex(&c), hex(&nonce)))
}

/// The state of a lock in the words of `lock@1`; none when the lock does not know it (not
/// calibrated, undefined), as when it is out of reach.
fn lock_status(state: i64) -> Option<&'static str> {
    Some(match state {
        1 => "locked",
        2 => "unlocking",
        3 | 6 => "unlocked",
        4 => "locking",
        5 => "open",
        7 => "opening",
        254 => "jammed",
        _ => return None,
    })
}

fn reference(d: &Value) -> Option<String> {
    d["nukiId"].as_i64().map(|i| i.to_string())
}

impl Nuki {
    fn call(&self, path: &str, more: &str) -> Result<Value> {
        if self.asked.replace(true) {
            host::wait(GAP_MS);
        }
        let mut random = [0u8; 26];
        getrandom::fill(&mut random).map_err(|_| Error::Unreachable("no randomness".into()))?;
        let mut nonce = [0u8; 24];
        nonce.copy_from_slice(&random[..24]);
        let auth = sealed(&self.token, host::now(), u16::from_be_bytes([random[24], random[25]]), nonce)?;
        let a = host::request("GET", &format!("http://{}/{path}?{auth}{more}", self.host), &[], None, TIMEOUT_MS)?;
        match a.status {
            200 => a.json(),
            401 => Err(Error::Invalid("Nuki : le bridge refuse le jeton de Breezone, ajoutez-le de nouveau (vérifiez aussi l'heure du serveur)".into())),
            404 => Err(Error::Invalid("Nuki : le bridge ne connaît plus cet appareil".into())),
            503 => Err(Error::Unreachable("Nuki : la serrure est occupée ou hors de portée du bridge".into())),
            s => Err(Error::Unreachable(format!("Nuki bridge: HTTP {s}"))),
        }
    }

    fn list(&self) -> Result<Vec<Value>> {
        let v = self.call("list", "")?;
        let all = v.as_array().cloned().ok_or_else(|| Error::Unreachable("Nuki bridge: unreadable list".into()))?;
        *self.kinds.borrow_mut() = all.iter().filter_map(|d| Some((reference(d)?, Kind { code: d["deviceType"].as_i64().unwrap_or(0), continuous: continuous(d) }))).collect();
        Ok(all)
    }

    fn action(&self, reference: &str, action: u8) -> Result<()> {
        if !self.kinds.borrow().contains_key(reference) {
            self.list()?;
        }
        let kind = self.kinds.borrow().get(reference).copied().ok_or_else(|| Error::Invalid(format!("{reference}: unknown Nuki device")))?;
        let v = self.call("lockAction", &format!("&nukiId={reference}&deviceType={}&action={action}&noWait=1", kind.code))?;
        if v["success"] == false {
            return Err(Error::Unreachable("Nuki : la serrure n'a pas pris l'ordre".into()));
        }
        host::changed();
        Ok(())
    }
}

fn has_door(state: &Value) -> bool {
    matches!(state["doorsensorState"].as_i64(), Some(2 | 3))
}

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
}

/// "host:port", the port of the API unless given.
fn with_port(h: &str) -> String {
    if h.contains(':') {
        h.to_string()
    } else {
        format!("{h}:{PORT}")
    }
}

impl Driver for Nuki {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let address = config["host"].as_str().map(str::trim).filter(|h| valid_host(h)).ok_or_else(|| Error::Invalid("invalid Nuki bridge address".into()))?;
        let token = secret.as_ref().and_then(|s| s.as_str().or_else(|| s["token"].as_str())).map(str::trim).filter(|t| !t.is_empty());
        let token = token.ok_or_else(|| Error::Invalid("Nuki : le bridge n'est pas associé".into()))?;
        Ok(Nuki { host: with_port(address), token: token.to_string(), asked: Cell::new(false), kinds: RefCell::default(), rings: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.call("info", "")?;
        let mut devices = vec![];
        for d in self.list()? {
            let Some(id) = reference(&d) else { continue };
            let name = d["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Nuki").to_string();
            let opener = d["deviceType"].as_i64() == Some(OPENER);
            let traits: &[&str] = if opener { &["lock@1", "button@1"] } else { &["lock@1"] };
            devices.push(device(id.clone(), "lock", traits, name.clone()));
            if !opener && has_door(&d["lastKnownState"]) {
                devices.push(device(format!("{id}/door"), "sensor.contact", &["sensor.contact@1"], format!("{name} · porte")));
            }
        }
        Ok(Described {
            model: "Nuki Bridge".into(),
            firmware: info["versions"]["firmwareVersion"].as_str().map(str::to_string),
            identity: info["ids"]["hardwareId"].as_i64().or_else(|| info["ids"]["serverId"].as_i64()).map(|i| format!("nuki-{i:X}")),
            devices,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = vec![];
        for d in self.list()? {
            let Some(id) = reference(&d) else { continue };
            let st = &d["lastKnownState"];
            let code = st["state"].as_i64().unwrap_or(255);
            let mut s = State::new();
            if d["deviceType"].as_i64() == Some(OPENER) {
                if !matches!(code, 1 | 3 | 5 | 7) {
                    continue;
                }
                // « Ring to open » or its continuous mode: who rings gets in.
                let free = code == 3 || continuous(&d);
                s.insert("locked".into(), json!(!free));
                s.insert(
                    "status".into(),
                    json!(match code {
                        5 => "open",
                        7 => "opening",
                        _ if free => "unlocked",
                        _ => "locked",
                    }),
                );
                s.insert("buttons".into(), json!(1));
                if let Some(at) = st["ringactionTimestamp"].as_str().filter(|a| !a.is_empty()) {
                    let before = self.rings.borrow_mut().insert(id.clone(), at.to_string());
                    // The ring told at the first reading may be days old.
                    if before.is_some_and(|b| b != at) {
                        host::pressed(&id, 1, "single");
                    }
                } else {
                    self.rings.borrow_mut().entry(id.clone()).or_default();
                }
            } else {
                // Told even when the lock does not know its own state.
                if has_door(st) {
                    out.push((format!("{id}/door"), json!({"open": st["doorsensorState"] == 3}).as_object().cloned().unwrap_or_default()));
                }
                let Some(status) = lock_status(code) else { continue };
                s.insert("locked".into(), json!(status == "locked"));
                s.insert("status".into(), json!(status));
                if let Some(b) = st["batteryChargeState"].as_f64() {
                    s.insert("battery".into(), json!(b.clamp(0.0, 100.0)));
                }
            }
            s.insert("openable".into(), json!(true));
            out.push((id, s));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.kinds.borrow().is_empty() {
            self.list()?;
        }
        match (trait_name, action) {
            ("lock", "set") => {
                let lock = params.get("locked").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("nothing to change".into()))?;
                // Of an opener, 1 and 2 switch « ring to open » on and off.
                self.action(reference, if lock { 2 } else { 1 })?;
                // Its continuous mode is another setting: ended too, or the door stays free.
                if lock && self.kinds.borrow().get(reference).is_some_and(|k| k.code == OPENER && k.continuous) {
                    self.action(reference, 5)?;
                }
                Ok(())
            }
            // The latch of a lock, the strike of an opener.
            ("lock", "open") => self.action(reference, 3),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn pair(step: &str, input: Value) -> Result<Paired> {
        if step != "link" {
            return Err(Error::Unsupported(format!("unknown step {step}")));
        }
        let address = input["host"].as_str().map(str::trim).filter(|h| valid_host(h)).ok_or_else(|| Error::Invalid("invalid address".into()))?;
        let bridge = format!("http://{}", with_port(address));
        let a = match host::request("GET", &format!("{bridge}/auth"), &[], None, PRESS_MS) {
            // It may say nothing until its button is pressed: is it there at all?
            Err(e) => host::request("GET", &format!("{bridge}/info"), &[], None, TIMEOUT_MS).map_err(|_| e)?,
            Ok(a) => a,
        };
        let lang = input["lang"].as_str().unwrap_or("fr");
        if a.status == 403 {
            return Err(Error::Invalid(
                match lang {
                    "en" => "The bridge refuses new applications: allow the discovery (« API ») in the Nuki app, bridge management.",
                    "es" => "El puente rechaza nuevas aplicaciones: permita la detección («API») en la aplicación Nuki, gestión del puente.",
                    _ => "Le bridge refuse les nouvelles applications : autorisez l'API dans l'application Nuki, gestion du bridge.",
                }
                .into(),
            ));
        }
        let token = a.json().ok().and_then(|v| v["token"].as_str().map(str::to_string)).filter(|t| !t.is_empty());
        match token {
            Some(token) => {
                let me = Nuki::open(json!({"host": address}), Some(json!(token)))?;
                let mut config = json!({"host": address});
                if let Some(id) = me.call("info", "")?["ids"]["hardwareId"].as_i64() {
                    config["device_id"] = json!(format!("{id:X}"));
                }
                Ok(Paired::Done(PairedSource { config: config.to_string(), secret: token, name: "Nuki".into() }))
            }
            None => Ok(Paired::Waiting(
                match lang {
                    "en" => "Click « Add », then press the button of the Nuki bridge within 30 seconds.",
                    "es" => "Haga clic en «Añadir» y pulse el botón del puente Nuki en 30 segundos.",
                    _ => "Cliquez sur « Ajouter », puis appuyez sur le bouton du bridge Nuki dans les 30 secondes.",
                }
                .into(),
            )),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let info = self.call("info", "")?;
        let devices: Vec<Value> =
            self.list()?.iter().map(|d| json!({"type": d["deviceType"], "firmware": d["firmwareVersion"], "state": d["lastKnownState"]["state"], "mode": d["mode"]})).collect();
        Ok(json!({"bridge": info["bridgeType"], "firmware": info["versions"]["firmwareVersion"], "devices": devices}))
    }
}

module!(Nuki);
