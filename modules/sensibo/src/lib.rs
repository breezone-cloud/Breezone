//! Air conditioners driven by a Sensibo (infrared), through its official API: it has no local
//! interface but HomeKit's, on some models. The API, with the key of the account
//! (https://sensibo.github.io, and `pysensibo` for what it does not tell):
//!
//!   GET  /users/me/pods?fields=…     → {result: [{id, room, acState, remoteCapabilities, measurements, …}]}
//!   POST /pods/{id}/acStates         {acState}, the whole state: one infrared order
//!   PUT  /pods/{id}/smartmode        {enabled}: Climate React, the thermostat of Sensibo
//!
//! One request reads everything, every minute.

mod pod;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use pod::{Order, Pod};
use std::cell::{Cell, RefCell};

const API: &str = "https://home.sensibo.com/api/v2";
const ACCOUNT: &str = "sensibo";
/// Neither the address of the home nor the Wi-Fi of the device.
const FIELDS: &str =
    "id,room,location,productModel,connectionStatus,temperatureUnit,acState,remoteCapabilities,measurements,mainMeasurementsSensor,motionSensors,roomIsOccupied,smartMode";
const TIMEOUT_MS: u32 = 15_000;
/// Slightly less than the rhythm of the readings.
const EVERY_S: i64 = 55;
/// Nothing is asked for that long once the service says that it is asked too much.
const REST_S: i64 = 600;
/// A key refused is tried again only then: the site also answers 403 to who it blocks for a while.
const REFUSED_S: i64 = 3600;
/// A state older than this is no longer told.
const STALE_S: i64 = 900;

const LINK: &str = "Sensibo: link the account in Settings › Accounts and services";
const KEY: &str = "Sensibo: the API key of the account is required";
const REFUSED: &str = "Sensibo refuses this API key: create another one at home.sensibo.com/me/api, then link the account again";
const BUSY: &str = "Sensibo receives too many requests: nothing is asked for 10 minutes";
const FAILED: &str = "Sensibo could not send this order to the air conditioner";

fn key() -> Result<String> {
    let account = host::account(ACCOUNT).map_err(|_| Error::Invalid(LINK.into()))?;
    let key = account["api_key"].as_str().map(str::trim).filter(|k| !k.is_empty()).ok_or_else(|| Error::Invalid(KEY.into()))?;
    // It goes in an address.
    if key.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)) {
        Ok(key.to_string())
    } else {
        Err(Error::Invalid(REFUSED.into()))
    }
}

#[derive(Default)]
struct Cloud {
    until: Cell<i64>,
    /// The key it refused, and when.
    refused: RefCell<Option<(String, i64)>>,
}

impl Cloud {
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let key = key()?;
        if self.refused.borrow().as_ref().is_some_and(|(k, at)| *k == key && host::now() < at + REFUSED_S) {
            return Err(Error::Invalid(REFUSED.into()));
        }
        if host::now() < self.until.get() {
            return Err(Error::Unreachable(BUSY.into()));
        }
        let url = format!("{API}{path}{}apiKey={key}", if path.contains('?') { '&' } else { '?' });
        let body = body.map(Value::to_string);
        let a = host::request(method, &url, &[("Accept", "application/json"), ("Content-Type", "application/json")], body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
        match a.status {
            200..=299 => Ok(a.json().map_err(|_| Error::Unreachable("Sensibo: unexpected answer".into()))?["result"].take()),
            401 | 403 => {
                *self.refused.borrow_mut() = Some((key, host::now()));
                Err(Error::Invalid(REFUSED.into()))
            }
            429 => {
                self.until.set(host::now() + REST_S);
                Err(Error::Unreachable(BUSY.into()))
            }
            s => Err(Error::Unreachable(format!("Sensibo: HTTP {s}"))),
        }
    }

    fn pods(&self) -> Result<Vec<Pod>> {
        let list = self.call("GET", &format!("/users/me/pods?fields={FIELDS}"), None)?;
        Ok(Pod::all(list.as_array().ok_or_else(|| Error::Unreachable("Sensibo: unexpected answer (devices)".into()))?))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let names: Vec<String> = Cloud::default().pods()?.into_iter().map(|p| p.name).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

#[derive(Default)]
pub struct Sensibo {
    cloud: Cloud,
    /// The key of the account the devices are of.
    of: RefCell<Option<String>>,
    /// What the last reading failed with, told until the next one is due.
    failed: RefCell<Option<Error>>,
    pods: RefCell<Vec<Pod>>,
    read_at: Cell<i64>,
    next_at: Cell<i64>,
}

impl Sensibo {
    /// Reads the devices when it is time; those known when the service does not answer.
    fn refresh(&self) -> Result<()> {
        let of = Some(key()?);
        // Another key may be another account: nothing of the former one is told.
        if *self.of.borrow() != of {
            self.pods.borrow_mut().clear();
            self.read_at.set(0);
            self.next_at.set(0);
            *self.of.borrow_mut() = of;
        }
        let now = host::now();
        let stale = now - self.read_at.get() > STALE_S;
        if now >= self.next_at.get() {
            self.next_at.set(now + EVERY_S);
            let read = self.cloud.pods().map(|pods| {
                *self.pods.borrow_mut() = pods;
                self.read_at.set(now);
            });
            if let Err(e) = &read {
                host::log("info", &format!("{e:?}"));
            }
            *self.failed.borrow_mut() = read.err();
        }
        match self.failed.borrow().as_ref() {
            Some(e) if stale || matches!(e, Error::Invalid(_)) => Err(e.clone()),
            _ => Ok(()),
        }
    }
}

impl Driver for Sensibo {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Sensibo::default())
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        Ok(Described { model: "Sensibo".into(), firmware: None, identity: None, devices: self.pods.borrow().iter().flat_map(Pod::devices).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(self.pods.borrow().iter().flat_map(Pod::states).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if action != "set" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        self.refresh()?;
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        // Only a device of this account.
        let pod = self.pods.borrow().iter().find(|p| p.id == id).cloned().ok_or_else(|| Error::Invalid(format!("{reference}: not a device of this account")))?;
        let told = match pod.order(part, trait_name, params)? {
            Order::Air(state) => {
                let answer = self.cloud.call("POST", &format!("/pods/{id}/acStates"), Some(&json!({"acState": state})))?;
                if answer["status"].as_str().is_some_and(|s| s.eq_ignore_ascii_case("failed")) || answer["failureReason"].is_string() {
                    host::log("info", &format!("order refused: {}", answer["failureReason"]));
                    return Err(Error::Unreachable(FAILED.into()));
                }
                ("acState", state)
            }
            Order::React(on) => {
                self.cloud.call("PUT", &format!("/pods/{id}/smartmode"), Some(&json!({"enabled": on})))?;
                let mut react = pod.raw["smartMode"].clone();
                react["enabled"] = json!(on);
                ("smartMode", react)
            }
        };
        if let Some(p) = self.pods.borrow_mut().iter_mut().find(|p| p.id == id) {
            p.raw[told.0] = told.1;
        }
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        // Neither its name nor its numbers.
        let told = ["productModel", "temperatureUnit", "acState", "remoteCapabilities", "measurements", "roomIsOccupied", "smartMode"];
        let pods: Vec<Value> = self
            .pods
            .borrow()
            .iter()
            .map(|p| {
                let mut v: Value = told.iter().map(|k| (k.to_string(), p.raw[*k].clone())).collect::<breezone_module_sdk::Map<_, _>>().into();
                if let Some(react) = v["smartMode"].as_object_mut() {
                    react.retain(|k, _| k == "enabled" || k == "type");
                }
                v
            })
            .collect();
        Ok(json!({"devices": pods, "read_at": self.read_at.get(), "next_at": self.next_at.get()}))
    }
}

module!(driver: Sensibo, service: Account);
