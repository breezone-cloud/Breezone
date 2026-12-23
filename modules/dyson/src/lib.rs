//! Dyson fans, purifiers, heaters and humidifiers, on the local network, as `libdyson-neon` (Home
//! Assistant) speaks to them.
//!
//! Each machine is a small MQTT broker: the user is its serial number, the password a key made
//! from the Wi-Fi password printed on its label, or given by the Dyson account (`dyson_cloud`).

mod machine;
mod packet;
#[cfg(test)]
mod tests;

use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use machine::Machine;
use packet::Packet;
use sha2::{Digest, Sha512};
use std::cell::{Cell, RefCell};

const PORT: u16 = 1883;
const ALIVE_S: u16 = 120;
const ANSWER_MS: u32 = 4000;
/// The measures come after the state, and not from every machine.
const AIR_MS: u32 = 2000;
/// A machine may tell other things before it answers.
const HEARD: usize = 40;

pub const REFUSED: &str = "Dyson: the machine refuses the key (Wi-Fi name and password of the label, or the machine is not in the linked account)";
pub const NO_KEY: &str = "Dyson: give the Wi-Fi name and password of the label, or link the Dyson account in Settings › Accounts and services";
pub const LABEL: &str = "Dyson: the Wi-Fi name of the label looks like DYSON-ABC-EU-XXX0000A-475";

/// What opens a machine.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    serial: String,
    kind: String,
    password: String,
    name: Option<String>,
}

struct Link {
    subscription: u32,
    key: Key,
    buffer: Vec<u8>,
}

impl Drop for Link {
    fn drop(&mut self) {
        host::unsubscribe(self.subscription);
    }
}

impl Link {
    fn next(&mut self, wait_ms: u32) -> Result<Packet> {
        loop {
            if let Some(p) = packet::cut(&mut self.buffer) {
                return Ok(p);
            }
            self.buffer.extend(host::receive(self.subscription, wait_ms)?);
        }
    }

    fn say(&self, id: Option<u16>, mut message: Value) -> Result<()> {
        message["time"] = json!(stamp(host::now()));
        let topic = format!("{}/{}/command", self.key.kind, self.key.serial);
        host::send(self.subscription, &packet::say(&topic, id, &message.to_string()))
    }
}

pub struct Dyson {
    host: String,
    label: Option<Key>,
    serial: Option<String>,
    link: RefCell<Option<Link>>,
    machine: RefCell<Machine>,
    count: Cell<u16>,
}

/// `2026-12-23T18:00:00Z`.
fn stamp(at: i64) -> String {
    let (days, s) = (at.div_euclid(86_400), at.rem_euclid(86_400));
    // Howard Hinnant's days to a date.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

/// The key of a label: `DYSON-NN3-EU-HWL4729E-475` and its password.
fn label(wifi: &str, password: &str) -> Option<Key> {
    let wifi = wifi.trim().to_uppercase();
    let (serial, kind) = wifi.strip_prefix("DYSON-")?.rsplit_once('-')?;
    if serial.split('-').count() != 3 || !kind.starts_with(|c: char| c.is_ascii_digit()) || !(3..=4).contains(&kind.len()) {
        return None;
    }
    // The label of this one does not say what its topics do.
    let kind = if kind == "455A" { "455" } else { kind };
    Some(Key { serial: serial.into(), kind: kind.into(), password: STANDARD.encode(Sha512::digest(password.trim().as_bytes())), name: None })
}

impl Dyson {
    /// The key that opened this machine the last time, the account being there or not.
    fn kept(&self) -> Option<Key> {
        let v: Value = serde_json::from_slice(&host::store_get("key")?).ok()?;
        let text = |k: &str| v[k].as_str().map(str::to_string);
        let key = Key { serial: text("serial")?, kind: text("type")?, password: text("key")?, name: text("name") };
        // Another machine may have been chosen for this source.
        self.serial.as_ref().is_none_or(|s| *s == key.serial).then_some(key)
    }

    fn keys(&self) -> Result<Vec<Key>> {
        if let Some(k) = &self.label {
            return Ok(vec![k.clone()]);
        }
        let kept = self.kept();
        // Switched off or removed: the key already learned is enough.
        let account = host::account("dyson_cloud").unwrap_or(Value::Null);
        let mut keys: Vec<Key> = account["devices"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(serial, d)| {
                let text = |k: &str| d[k].as_str().map(str::to_string);
                Some(Key { serial: serial.clone(), kind: text("type")?, password: text("key")?, name: text("name") })
            })
            .collect();
        // The one of this address, when the search or a former connection told it.
        let known = self.serial.clone().or_else(|| kept.as_ref().map(|k| k.serial.clone()));
        if let Some(k) = keys.iter().find(|k| known.as_deref() == Some(k.serial.as_str())) {
            keys = vec![k.clone()];
        } else if let Some(k) = kept {
            keys.insert(0, k);
        }
        if keys.is_empty() {
            return Err(Error::Invalid(NO_KEY.into()));
        }
        Ok(keys)
    }

    /// `None` when the machine refuses the key.
    fn open_with(&self, key: &Key) -> Result<Option<Link>> {
        let subscription = host::subscribe(&format!("tcp://{}:{PORT}", self.host))?;
        let mut link = Link { subscription, key: key.clone(), buffer: vec![] };
        host::send(subscription, &packet::hello(&format!("breezone{:x}", host::now()), &key.serial, &key.password, ALIVE_S))?;
        match link.next(ANSWER_MS)? {
            Packet::Welcome(0) => {}
            Packet::Welcome(4 | 5) => return Ok(None),
            p => return Err(Error::Unreachable(format!("Dyson: the machine refuses the connection ({p:?})"))),
        }
        host::send(subscription, &packet::listen(&format!("{}/{}/status/current", key.kind, key.serial)))?;
        Ok(Some(link))
    }

    fn connect(&self) -> Result<Link> {
        for key in self.keys()? {
            if let Some(link) = self.open_with(&key)? {
                if self.label.is_none() {
                    let kept = json!({"serial": key.serial, "type": key.kind, "key": key.password, "name": key.name});
                    host::store_set("key", Some(kept.to_string().as_bytes()));
                }
                return Ok(link);
            }
        }
        Err(Error::Invalid(REFUSED.into()))
    }

    fn ask(&self, link: &mut Link) -> Result<()> {
        link.say(None, json!({"msg": "REQUEST-CURRENT-STATE"}))?;
        link.say(None, json!({"msg": "REQUEST-PRODUCT-ENVIRONMENT-CURRENT-SENSOR-DATA"}))?;
        let (mut state, mut air) = (false, false);
        for _ in 0..HEARD {
            match link.next(if state { AIR_MS } else { ANSWER_MS }) {
                Ok(Packet::Message(m)) => {
                    let heard = self.machine.borrow_mut().hear(&serde_json::from_slice(&m).unwrap_or_default());
                    state |= heard.0;
                    air |= heard.1;
                }
                Ok(_) => {}
                Err(_) if state => break,
                Err(e) => return Err(e),
            }
            if state && air {
                break;
            }
        }
        if state {
            Ok(())
        } else {
            Err(Error::Unreachable("Dyson: the machine does not tell its state".into()))
        }
    }

    /// Does `what` on the connection kept, opened again once when it is lost.
    fn with(&self, what: impl Fn(&mut Link) -> Result<()>) -> Result<Key> {
        let kept = self.link.borrow_mut().take();
        if let Some(mut link) = kept {
            if what(&mut link).is_ok() {
                let key = link.key.clone();
                *self.link.borrow_mut() = Some(link);
                return Ok(key);
            }
        }
        let mut link = self.connect()?;
        what(&mut link)?;
        let key = link.key.clone();
        *self.link.borrow_mut() = Some(link);
        Ok(key)
    }

    fn refresh(&self) -> Result<Key> {
        self.with(|link| self.ask(link))
    }
}

impl Driver for Dyson {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let text = |k: &str| config[k].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
        let address = text("host").ok_or_else(|| Error::Invalid("the address of the Dyson machine is required".into()))?;
        let password = secret.as_ref().and_then(|s| s["password"].as_str()).filter(|p| !p.trim().is_empty());
        let label = match (text("wifi"), password) {
            (Some(w), Some(p)) => Some(label(&w, p).ok_or_else(|| Error::Invalid(LABEL.into()))?),
            (None, None) => None,
            _ => return Err(Error::Invalid(NO_KEY.into())),
        };
        Ok(Dyson { host: address, label, serial: text("device_id"), link: RefCell::default(), machine: RefCell::default(), count: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let key = self.refresh()?;
        let name = key.name.clone().unwrap_or_else(|| "Dyson".into());
        Ok(Described { model: format!("Dyson {}", key.kind), firmware: None, identity: Some(key.serial), devices: self.machine.borrow().devices(&name) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(self.machine.borrow().read())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        // What is sent depends on the fields the machine has.
        if self.machine.borrow().state.is_empty() {
            self.refresh()?;
        }
        let fields = self.machine.borrow().change(reference, trait_name, action, params)?;
        if fields.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        self.with(|link| {
            self.count.set(self.count.get() % 0xfff + 1);
            link.say(Some(self.count.get()), json!({"msg": "STATE-SET", "mode-reason": "LAPP", "data": fields}))?;
            for _ in 0..HEARD {
                match link.next(ANSWER_MS)? {
                    Packet::Received => return Ok(()),
                    Packet::Message(m) => _ = self.machine.borrow_mut().hear(&serde_json::from_slice(&m).unwrap_or_default()),
                    _ => {}
                }
            }
            Err(Error::Unreachable("Dyson: the machine does not answer".into()))
        })?;
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let key = self.refresh()?;
        let m = self.machine.borrow();
        Ok(json!({"type": key.kind, "state": m.state, "air": m.air}))
    }

    /// A machine announces its type and its serial number: `475_NN3-EU-HWL4729E`.
    fn identify(_host: &str, announced: Option<&Value>) -> Option<Found> {
        let (kind, serial) = announced?["name"].as_str()?.split('.').next()?.split_once('_')?;
        let known = host::account("dyson_cloud").ok().and_then(|a| a["devices"][serial]["name"].as_str().map(str::to_string));
        let note = known.map(|n| format!("« {n} »")).unwrap_or_else(|| "nom et mot de passe Wi-Fi de l'étiquette, ou compte Dyson".into());
        Some(Found { model: format!("Dyson {kind}"), note: Some(note), device_id: Some(serial.to_string()), ..Found::default() })
    }

    fn close(&self) {
        *self.link.borrow_mut() = None;
    }
}

module!(Dyson);
