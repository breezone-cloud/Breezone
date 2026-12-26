//! EcoFlow power stations, batteries and plugs through the official API (developer-eu.ecoflow.com).
//!
//!   GET /iot-open/sign/device/list             → the devices of the account
//!   GET /iot-open/sign/device/quota/all?sn=…   → all a device tells
//!   PUT /iot-open/sign/device/quota            → an order, in the words of its family
//!
//! The devices have no local interface open to others.

mod api;
#[cfg(test)]
mod tests;
mod unit;

use api::Keys;
use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Result, Service, State, Value};
use std::cell::RefCell;
use unit::Unit;

const LIST_S: i64 = 600;
/// What an order changed is told over what is read, the time EcoFlow follows.
const TOLD_S: i64 = 45;

#[derive(Default)]
struct Kept {
    units: Vec<Unit>,
    /// Serial number, name, online.
    listed: Vec<(String, String, bool)>,
    listed_at: i64,
    /// Serial number, key, value, until when.
    told: Vec<(String, &'static str, Value, i64)>,
}

/// The values by their whole names, an object inside another included.
fn flat(at: &str, v: Value, out: &mut serde_json::Map<String, Value>) {
    match v {
        Value::Object(o) => o.into_iter().for_each(|(k, v)| flat(&if at.is_empty() { k } else { format!("{at}.{k}") }, v, out)),
        Value::Array(a) => a.into_iter().enumerate().for_each(|(i, v)| flat(&format!("{at}[{i}]"), v, out)),
        Value::Null => {}
        v => {
            out.insert(at.to_string(), v);
        }
    }
}

impl Kept {
    fn refresh(&mut self) -> Result<()> {
        let keys = Keys::kept()?;
        let now = host::now();
        if self.listed.is_empty() || now - self.listed_at >= LIST_S {
            match keys.devices() {
                Ok(l) => (self.listed, self.listed_at) = (l, now),
                Err(e) if self.listed.is_empty() => return Err(e),
                Err(e) => host::log("info", &format!("{e:?}")),
            }
            if self.listed.is_empty() {
                return Err(Error::Invalid("EcoFlow: no device in this account".into()));
            }
        }
        let mut failed = None;
        let mut units = vec![];
        for (sn, name, _) in self.listed.iter().filter(|(_, _, online)| *online) {
            // A device that fails does not hide the others.
            match keys.quota(sn) {
                Ok(v) => {
                    let mut values = serde_json::Map::new();
                    flat("", v, &mut values);
                    units.push(Unit { sn: sn.clone(), name: name.clone(), values });
                }
                Err(e) => failed = Some(e),
            }
        }
        self.told.retain(|(.., until)| *until > now);
        for (sn, key, v, _) in &self.told {
            if let Some(u) = units.iter_mut().find(|u| u.sn == *sn) {
                u.values.insert(key.to_string(), v.clone());
            }
        }
        self.units = units;
        match failed {
            Some(e) if self.units.is_empty() => Err(e),
            _ => Ok(()),
        }
    }
}

pub struct EcoFlow {
    kept: RefCell<Kept>,
}

impl Driver for EcoFlow {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(EcoFlow { kept: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        Ok(Described { model: "EcoFlow".into(), firmware: None, identity: None, devices: k.units.iter().flat_map(Unit::parts).map(|(d, _)| d).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        Ok(k.units.iter().flat_map(Unit::parts).map(|(d, s)| (d.reference, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let mut k = self.kept.borrow_mut();
        if k.units.is_empty() {
            k.refresh()?;
        }
        let (sn, part) = reference.split_once('/').unwrap_or((reference, ""));
        let u = k.units.iter().find(|u| u.sn == sn).ok_or_else(|| Error::Unreachable("this EcoFlow device is not connected".into()))?;
        let (command, key, v) = u.order(part, params).filter(|_| action == "set").ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
        Keys::kept()?.set(sn, &command)?;
        k.told.retain(|(s, k, ..)| s != sn || *k != key);
        k.told.push((sn.to_string(), key, v, host::now() + TOLD_S));
        drop(k);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let k = self.kept.borrow();
        Ok(json!({"units": k.units.iter().map(|u| json!({"name": u.name, "values": u.values})).collect::<Vec<_>>()}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let names: Vec<String> = Keys::kept()?.devices()?.into_iter().map(|(_, n, _)| n).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: EcoFlow, service: Account);
