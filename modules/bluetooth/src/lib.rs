//! Bluetooth sensors, heard without being paired: they broadcast their measures, and the relays of
//! the home (`relay`: an ESP32 running ESPHome, a Shelly) pass on what they hear. Breezone itself
//! needs no Bluetooth: a server in a container or a NAS seldom has any.
//!
//! One source has all the relays of the home, so that a sensor several of them hear stays one
//! device. The formats read are BTHome v2 (`bthome`) and Xiaomi's (`xiaomi`), in clear or encrypted
//! with the key of each sensor (from the form, or the Xiaomi account for its own), and those of
//! Govee, Inkbird and ThermoPro. What each last said is kept with the source (`sensors`).

mod advert;
mod bthome;
mod govee;
mod inkbird;
mod reading;
mod relay;
mod sensors;
mod thermopro;
mod xiaomi;

use advert::{address_of, bytes_of, Address};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, State, Value};
use reading::{Heard, Key};
use sensors::Sensors;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// A relay that does not answer is tried again this often: each try holds the others up.
const RETRY_S: i64 = 60;
/// How often the last values are kept (a new sensor is at once).
const KEEP_S: i64 = 600;
const KEPT: &str = "sensors";
/// The most names remembered: the addresses of some devices change all the time.
const NAMES: usize = 500;

struct Relay {
    address: String,
    line: Option<relay::Line>,
    name: Option<String>,
    /// Why it has no line, and when it was last tried.
    failed: Option<(Error, i64)>,
}

/// The keys of the Xiaomi account.
#[derive(Default)]
struct AccountKeys {
    keys: HashMap<Address, Key>,
    read_at: Option<i64>,
    /// Those that do encrypt: Xiaomi may give a key to a sensor that speaks in clear.
    used: HashSet<Address>,
}

/// A key as it is written.
fn key_of(text: &str) -> Option<Key> {
    bytes_of(text).map(Key::Full).or_else(|| bytes_of(text).map(Key::Short))
}

pub struct Bluetooth {
    api_keys: Vec<String>,
    keys: HashMap<Address, Key>,
    account: RefCell<AccountKeys>,
    /// The names that tell the format: some sensors do not give theirs with each measure.
    names: RefCell<HashMap<Address, String>>,
    relays: RefCell<Vec<Relay>>,
    sensors: RefCell<Sensors>,
    kept_at: RefCell<i64>,
}

fn listed(text: Option<&str>) -> Vec<String> {
    text.unwrap_or_default().split([',', ';', '\n']).map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect()
}

/// The addresses of the relays, each once.
fn relays_of(config: &Value) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for a in listed(config["host"].as_str()) {
        let a = a.trim_start_matches("http://").trim_end_matches('/').to_string();
        if !a.is_empty() && !out.contains(&a) {
            out.push(a);
        }
    }
    out
}

impl Bluetooth {
    /// Opens the lines that are not, and checks the others.
    fn connect(&self) -> Result<()> {
        let now = host::now();
        for r in self.relays.borrow_mut().iter_mut() {
            if let Some(line) = &mut r.line {
                match line.keep() {
                    Ok(()) => continue,
                    Err(e) => Self::drop_line(r, &e),
                }
            }
            if r.failed.as_ref().is_some_and(|(_, at)| now - at < RETRY_S) {
                continue;
            }
            match relay::open(&r.address, &self.api_keys) {
                Ok(opened) => {
                    r.line = Some(opened.line);
                    r.name = Some(opened.name);
                    r.failed = None;
                }
                Err(e) => {
                    if r.failed.is_none() {
                        host::log("warn", &format!("{}: {e:?}", r.address));
                    }
                    r.failed = Some((e, now));
                }
            }
        }
        // One relay is enough to hear.
        let relays = self.relays.borrow();
        if relays.iter().any(|r| r.line.is_some()) {
            return Ok(());
        }
        let first = relays.iter().find_map(|r| r.failed.as_ref().map(|(e, _)| e.clone()));
        Err(first.unwrap_or_else(|| Error::Unreachable("Bluetooth: no relay answers".into())))
    }

    fn drop_line(r: &mut Relay, why: &Error) {
        host::log("debug", &format!("{}: {why:?}", r.address));
        if let Some(line) = r.line.take() {
            line.close();
        }
    }

    fn keep(&self) {
        let now = host::now();
        let mut sensors = self.sensors.borrow_mut();
        let mut kept_at = self.kept_at.borrow_mut();
        if now - *kept_at >= KEEP_S || sensors.dirty && now - *kept_at >= RETRY_S {
            host::store_set(KEPT, Some(sensors.to_json().to_string().as_bytes()));
            sensors.dirty = false;
            *kept_at = now;
        }
    }

    /// What an advertisement says, and what the sensor is called. None: not a sensor.
    fn understand(&self, a: &relay::Advert) -> Option<(Heard, Option<String>)> {
        let name = advert::name(&a.data);
        let key = |address: &Address| self.keys.get(address).copied();
        if let Some(d) = advert::service(&a.data, bthome::SERVICE) {
            return Some((bthome::read(d, a.address, key)?, name));
        }
        if let Some(d) = advert::service(&a.data, xiaomi::SERVICE) {
            return Some((self.xiaomi(d, a.address)?, xiaomi::name(d)));
        }
        let old = advert::service(&a.data, xiaomi::PLANT)
            .and_then(|d| xiaomi::plant(d, a.address))
            .or_else(|| [xiaomi::SCALE, xiaomi::BODY_SCALE].iter().find_map(|s| xiaomi::scale(*s, advert::service(&a.data, *s)?, a.address)));
        let (reading, name) = old.or_else(|| self.by_maker(a, name))?;
        Some((Heard::Reading(reading), Some(name)))
    }

    /// A Xiaomi sensor: with the key of the form, else the one of the account.
    fn xiaomi(&self, data: &[u8], address: Address) -> Option<Heard> {
        let mut account = self.account.borrow_mut();
        let heard = xiaomi::read(data, address, |a| self.keys.get(a).or_else(|| account.keys.get(a)).copied())?;
        match &heard {
            Heard::Unsafe(a) if !self.keys.contains_key(a) && !account.used.contains(a) => xiaomi::read(data, address, |_| None),
            Heard::Reading(r) if account.keys.contains_key(&r.address) && xiaomi::encrypted(data) => {
                account.used.insert(r.address);
                Some(heard)
            }
            _ => Some(heard),
        }
    }

    /// Reads the keys of the Xiaomi account: at start, then while a sensor waits for its own.
    fn account_keys(&self) {
        let now = host::now();
        let mut account = self.account.borrow_mut();
        if account.read_at.is_some_and(|at| now - at < RETRY_S || !self.sensors.borrow().waiting()) {
            return;
        }
        account.read_at = Some(now);
        // None linked, or switched off.
        let Ok(linked) = host::account("xiaomi_cloud") else { return };
        let devices = linked["devices"].as_object().into_iter().flatten();
        account.keys = devices.filter_map(|(_, d)| Some((address_of(d["mac"].as_str()?)?, key_of(d["beaconkey"].as_str()?)?))).collect();
    }

    /// The formats told by the name of the sensor and the data of its manufacturer.
    fn by_maker(&self, a: &relay::Advert, name: Option<String>) -> Option<(reading::Reading, String)> {
        let mut names = self.names.borrow_mut();
        if let Some(n) = name.filter(|n| govee::knows(n) || inkbird::knows(n) || thermopro::knows(n)) {
            if names.len() >= NAMES {
                names.clear();
            }
            names.insert(a.address, n);
        }
        let name = names.get(&a.address).map_or("", String::as_str);
        // The last one is the freshest.
        let makers: Vec<&[u8]> = advert::makers(&a.data).collect();
        makers
            .into_iter()
            .rev()
            .find_map(|d| thermopro::read(name, d, a.address).or_else(|| inkbird::read(name, d, &a.data, a.address)).or_else(|| govee::read(name, d, &a.data, a.address)))
    }

    /// Takes in what a relay heard; true when something changed.
    fn hear(&self, adverts: Vec<relay::Advert>) -> bool {
        let now = host::now();
        let (mut changed, mut presses) = (false, vec![]);
        for a in adverts {
            let Some((heard, name)) = self.understand(&a) else { continue };
            let (c, p) = self.sensors.borrow_mut().hear(heard, name, now);
            changed |= c;
            presses.extend(p);
        }
        for (reference, button, press) in presses {
            host::pressed(&reference, button, press);
        }
        changed
    }
}

impl Driver for Bluetooth {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let relays = relays_of(&config);
        if relays.is_empty() {
            return Err(Error::Invalid("l'adresse est requise".into()));
        }
        let secret = secret.unwrap_or(Value::Null);
        let api_keys = listed(secret["key"].as_str());
        if api_keys.iter().any(|k| STANDARD.decode(k).map(|b| b.len()) != Ok(32)) {
            return Err(Error::Invalid("la clé de chiffrement n'est pas valable (32 octets en base64, comme dans api: encryption: key)".into()));
        }
        let mut keys = HashMap::new();
        for one in listed(secret["sensor_keys"].as_str()) {
            let read = one.split_once('=').and_then(|(a, k)| Some((address_of(a.trim())?, key_of(k.trim())?)));
            let (address, key) = read.ok_or_else(|| {
                Error::Invalid("Bluetooth : clé de capteur non valable (adresse=clé, la clé a 32 caractères de 0 à 9 et de A à F, ou 24 pour les premiers Xiaomi)".into())
            })?;
            keys.insert(address, key);
        }
        Ok(Self {
            api_keys,
            keys,
            account: RefCell::default(),
            names: RefCell::default(),
            relays: RefCell::new(relays.into_iter().map(|address| Relay { address, line: None, name: None, failed: None }).collect()),
            sensors: RefCell::new(host::store_get(KEPT).map(|k| Sensors::from_bytes(&k)).unwrap_or_default()),
            kept_at: RefCell::new(0),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.account_keys();
        self.connect()?;
        let names: Vec<String> = self.relays.borrow().iter().filter(|r| r.line.is_some()).filter_map(|r| r.name.clone()).collect();
        Ok(Described { model: format!("Bluetooth · {}", names.join(", ")), firmware: None, devices: self.sensors.borrow().devices(), identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.account_keys();
        self.connect()?;
        self.keep();
        Ok(self.sensors.borrow().states(host::now()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let taken = {
            let mut relays = self.relays.borrow_mut();
            let Some(r) = relays.iter_mut().find(|r| r.line.as_ref().is_some_and(|l| l.subscription() == subscription)) else { return Ok(()) };
            let Some(taken) = r.line.as_mut().map(|l| l.take(data)) else { return Ok(()) };
            if let Err(e) = &taken {
                Self::drop_line(r, e);
            }
            taken
        };
        if self.hear(taken.unwrap_or_default()) {
            host::changed();
        }
        Ok(())
    }

    /// The script put on a Shelly goes with the source.
    fn forget(config: Value, _secret: Option<Value>) -> Result<()> {
        for address in relays_of(&config) {
            if let Err(e) = relay::forget(&address) {
                host::log("warn", &format!("{address}: {e:?}"));
            }
        }
        Ok(())
    }

    fn close(&self) {
        host::store_set(KEPT, Some(self.sensors.borrow().to_json().to_string().as_bytes()));
        for r in self.relays.borrow_mut().iter_mut() {
            if let Some(line) = r.line.take() {
                line.close();
            }
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        self.connect()?;
        let relays: Vec<Value> = self
            .relays
            .borrow()
            .iter()
            .map(|r| json!({"address": r.address, "name": r.name, "connected": r.line.is_some(), "error": r.failed.as_ref().map(|(e, _)| format!("{e:?}"))}))
            .collect();
        Ok(json!({"relays": relays, "sensors": self.sensors.borrow().to_json()}))
    }
}

module!(Bluetooth);

#[cfg(test)]
mod tests;
