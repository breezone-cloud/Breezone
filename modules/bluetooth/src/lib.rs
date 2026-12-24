//! Bluetooth sensors, heard without being paired: they broadcast their measures, and the relays of
//! the home (`relay`: an ESP32 running ESPHome, a Shelly) pass on what they hear. Breezone itself
//! needs no Bluetooth: a server in a container or a NAS seldom has any.
//!
//! One source has all the relays of the home, so that a sensor several of them hear stays one
//! device. The format read is BTHome v2 (`bthome`), in clear or encrypted with the key of each
//! sensor. What each last said is kept with the source (`sensors`).

mod advert;
mod bthome;
mod relay;
mod sensors;

use advert::{address_of, bytes_of, Address};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, State, Value};
use sensors::Sensors;
use std::cell::RefCell;
use std::collections::HashMap;

/// A relay that does not answer is tried again this often: each try holds the others up.
const RETRY_S: i64 = 60;
/// How often the last values are kept (a new sensor is at once).
const KEEP_S: i64 = 600;
const KEPT: &str = "sensors";

struct Relay {
    address: String,
    line: Option<relay::Line>,
    name: Option<String>,
    /// Why it has no line, and when it was last tried.
    failed: Option<(Error, i64)>,
}

pub struct Bluetooth {
    api_keys: Vec<String>,
    keys: HashMap<Address, bthome::Key>,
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

    /// Takes in what a relay heard; true when something changed.
    fn hear(&self, adverts: Vec<relay::Advert>) -> bool {
        let now = host::now();
        let (mut changed, mut presses) = (false, vec![]);
        for a in adverts {
            let Some(data) = advert::service(&a.data, bthome::SERVICE) else { continue };
            let Some(heard) = bthome::read(data, a.address, |address| self.keys.get(address).copied()) else { continue };
            let (c, p) = self.sensors.borrow_mut().hear(heard, advert::name(&a.data), now);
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
            let read = one.split_once('=').and_then(|(a, k)| Some((address_of(a.trim())?, bytes_of::<16>(k.trim())?)));
            let (address, key) = read.ok_or_else(|| Error::Invalid("Bluetooth : clé de capteur non valable (adresse=clé, la clé a 32 caractères de 0 à 9 et de A à F)".into()))?;
            keys.insert(address, key);
        }
        Ok(Self {
            api_keys,
            keys,
            relays: RefCell::new(relays.into_iter().map(|address| Relay { address, line: None, name: None, failed: None }).collect()),
            sensors: RefCell::new(host::store_get(KEPT).map(|k| Sensors::from_bytes(&k)).unwrap_or_default()),
            kept_at: RefCell::new(0),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.connect()?;
        let names: Vec<String> = self.relays.borrow().iter().filter(|r| r.line.is_some()).filter_map(|r| r.name.clone()).collect();
        Ok(Described { model: format!("Bluetooth · {}", names.join(", ")), firmware: None, devices: self.sensors.borrow().devices(), identity: None })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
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
