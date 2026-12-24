//! Panasonic air conditioners of the Comfort Cloud app, through its account: they have no open
//! local interface. The API is the one of the app, as `aio-panasonic-comfort-cloud` reads it:
//!
//!   GET  /device/group              → {groupList: [{groupName, deviceList: [{deviceGuid, …}]}]}
//!   GET  /deviceStatus/{guid}       → {parameters: {operate, operationMode, …}}, asked to the unit
//!   GET  /deviceStatus/now/{guid}   → the same, as the service kept it
//!   POST /deviceStatus/control      {deviceGuid, parameters}, only what changes
//!
//! Each unit is one request: they are read every 3 minutes, and soon after an order. The heat
//! pumps (Aquarea) and the water heaters of the account have other addresses: not read here.

mod api;
mod key;
mod signin;
#[cfg(test)]
mod tests;
mod unit;

use api::{field, Cloud, ACCOUNT, LINK};
use breezone_module_fcm::encode;
use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use unit::{Unit, CLIMATE};

const EVERY_S: i64 = 180;
const LIST_EVERY_S: i64 = 1800;
/// After an order, the unit tells what it changed this much later.
const SETTLE_S: i64 = 30;
/// How long a unit that did not answer is not asked itself.
const AWAY_S: i64 = 1800;
/// A state older than this is no longer told.
const STALE_S: i64 = 2 * 3600;

fn units(cloud: &Cloud) -> Result<Vec<Unit>> {
    let account = host::account(ACCOUNT).map_err(|_| Error::Invalid(LINK.into()))?;
    // Signed in, but the service did not open then (new terms of use).
    if field(&account, "app_client").is_none() {
        cloud.enter()?;
    }
    let list = cloud.call("GET", "/device/group", None)?;
    if !list["groupList"].is_array() {
        return Err(Error::Unreachable("Panasonic: unexpected answer (devices)".into()));
    }
    Ok(Unit::all(&list))
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account(ACCOUNT)?;
        match (field(&a, "email"), a["password"].as_str().filter(|p| !p.is_empty())) {
            (Some(email), Some(password)) => signin::sign_in(&email, password)?,
            _ if field(&a, "refresh_token").is_some() => {}
            _ => return Err(Error::Invalid("Panasonic: the e-mail and the password of the account are required".into())),
        }
        let names: Vec<String> = units(&Cloud::default())?.into_iter().map(|u| u.name).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

#[derive(Default)]
pub struct Panasonic {
    cloud: Cloud,
    /// The account the units are of: its e-mail, and when it was linked.
    of: RefCell<(Value, Value)>,
    /// What the last reading failed with, told until the next one is due.
    failed: RefCell<Option<Error>>,
    units: RefCell<Vec<Unit>>,
    listed_at: Cell<i64>,
    read_at: Cell<i64>,
    next_at: Cell<i64>,
}

impl Panasonic {
    /// Another account: nothing of the former one is told.
    fn owned(&self) -> Result<()> {
        let account = host::account(ACCOUNT).map_err(|_| Error::Invalid(LINK.into()))?;
        let of = (account["email"].clone(), account["linked_at"].clone());
        if *self.of.borrow() != of {
            if self.of.borrow().0 != of.0 {
                self.units.borrow_mut().clear();
                self.read_at.set(0);
            }
            *self.of.borrow_mut() = of;
            self.listed_at.set(0);
            self.next_at.set(0);
        }
        Ok(())
    }

    /// Reads the units when it is time; those known when the service does not answer.
    fn refresh(&self) -> Result<()> {
        self.owned()?;
        let now = host::now();
        let stale = now - self.read_at.get() > STALE_S;
        if now >= self.next_at.get() {
            self.next_at.set(now + EVERY_S);
            let read = self.read_all(now);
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

    fn read_all(&self, now: i64) -> Result<()> {
        if now - self.listed_at.get() >= LIST_EVERY_S {
            let mut list = units(&self.cloud)?;
            for u in &mut list {
                if let Some(old) = self.units.borrow().iter().find(|o| o.id == u.id) {
                    let told = std::mem::replace(&mut u.state, old.state.clone());
                    u.state.extend(told);
                    (u.away_until, u.seen_at) = (old.away_until, old.seen_at);
                }
            }
            *self.units.borrow_mut() = list;
            self.listed_at.set(now);
        }
        let mut list = self.units.borrow().clone();
        let mut refused = None;
        let mut read = list.is_empty();
        for u in &mut list {
            match self.read_one(u, now)? {
                Ok(v) => {
                    u.settle(&v);
                    u.seen_at = now;
                    read = true;
                }
                Err(e) => refused = Some(e),
            }
        }
        *self.units.borrow_mut() = list;
        match refused {
            Some(e) if !read => Err(Error::Unreachable(format!("Panasonic: {e}"))),
            refused => {
                if let Some(e) = refused {
                    host::log("info", &format!("a unit is not read: {e}"));
                }
                self.read_at.set(now);
                Ok(())
            }
        }
    }

    /// Asked to the unit itself; what the service kept of it when it does not answer.
    fn read_one(&self, u: &mut Unit, now: i64) -> Result<api::Answer> {
        // The service wants the slashes of a name told so.
        let name = encode(&u.guid.replace('/', "f"));
        if now >= u.away_until {
            match self.cloud.ask("GET", &format!("/deviceStatus/{name}"), None)? {
                Ok(v) => return Ok(Ok(v)),
                Err(e) => {
                    host::log("debug", &format!("a unit does not answer: {e}"));
                    u.away_until = now + AWAY_S;
                }
            }
        }
        self.cloud.ask("GET", &format!("/deviceStatus/now/{name}"), None)
    }
}

impl Driver for Panasonic {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Panasonic::default())
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        Ok(Described { model: "Comfort Cloud".into(), firmware: None, identity: None, devices: self.units.borrow().iter().flat_map(Unit::devices).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        let since = host::now() - STALE_S;
        Ok(self.units.borrow().iter().filter(|u| u.seen_at >= since).flat_map(Unit::states).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (trait_name, action) != (CLIMATE, "set") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        self.owned()?;
        if self.units.borrow().is_empty() {
            self.refresh()?;
        }
        // Only a unit of this account.
        let unit = self.units.borrow().iter().find(|u| u.id == reference).cloned().ok_or_else(|| Error::Invalid(format!("{reference}: not a unit of this account")))?;
        let order = unit.order(params)?;
        self.cloud.call("POST", "/deviceStatus/control", Some(&json!({"deviceGuid": unit.guid, "parameters": order})))?;
        if let Some(u) = self.units.borrow_mut().iter_mut().find(|u| u.id == unit.id) {
            u.settle(&json!({"parameters": order}));
        }
        // Read again once the unit has settled, not before.
        self.next_at.set(host::now() + SETTLE_S);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        // The name of a unit for the service holds its serial number: left out.
        let told = ["Mode", "mode", "Temperature", "temperature", "fan", "operat", "iAuto", "summer", "deviceType"];
        let units: Vec<Value> = self
            .units
            .borrow()
            .iter()
            .map(|u| {
                json!({"away": u.away_until > host::now(),
                    "state": u.state.iter().filter(|(k, _)| told.iter().any(|t| k.contains(t))).map(|(k, v)| (k.clone(), v.clone())).collect::<BTreeMap<_, _>>()})
            })
            .collect();
        Ok(json!({"units": units, "read_at": self.read_at.get(), "next_at": self.next_at.get()}))
    }
}

module!(driver: Panasonic, service: Account);
