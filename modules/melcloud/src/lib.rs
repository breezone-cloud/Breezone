//! Mitsubishi Electric air conditioners and heat pumps (Ecodan) of the MELCloud app, through its
//! account. The units have no open local interface; those moved to the MELCloud Home app are
//! read by the module `melcloud_home`.
//!
//! One request reads everything (`User/ListDevices`). The service refuses those who ask often:
//! it is read every 5 minutes, and the answer to an order tells the new state of the unit.
//! An order takes the whole state of the unit (`Device/Get`), changed, with the flags of what
//! changes (`Device/SetAta`, `Device/SetAtw`).

mod api;
#[cfg(test)]
mod tests;
mod unit;

use api::{Cloud, ACCOUNT, LINK};
use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use unit::Unit;

const EVERY_S: i64 = 300;
/// A state older than this is no longer told.
const STALE_S: i64 = 2 * 3600;

/// The units of the account, whatever floor or room they are filed in.
fn units(cloud: &Cloud) -> Result<BTreeMap<i64, Unit>> {
    let v = cloud.call("GET", "User/ListDevices", None)?;
    let homes = v.as_array().ok_or_else(|| Error::Unreachable("MELCloud: unexpected answer".into()))?;
    let mut out = BTreeMap::new();
    for h in homes {
        let home = h["Name"].as_str().filter(|_| homes.len() > 1);
        let mut places = vec![&h["Structure"]];
        while let Some(p) = places.pop() {
            places.extend(["Floors", "Areas"].iter().filter_map(|k| p[*k].as_array()).flatten());
            out.extend(p["Devices"].as_array().into_iter().flatten().filter_map(|d| Unit::from(d, home)).map(|u| (u.id, u)));
        }
    }
    Ok(out)
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let cloud = Cloud::default();
        cloud.sign_in(&host::account(ACCOUNT)?)?;
        let names: Vec<String> = units(&cloud)?.into_values().map(|u| u.name).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

#[derive(Default)]
pub struct Melcloud {
    cloud: Cloud,
    /// The account the units are of: its e-mail and password.
    of: RefCell<(Value, Value)>,
    /// What the last reading failed with, told until the next one is due.
    failed: RefCell<Option<Error>>,
    units: RefCell<BTreeMap<i64, Unit>>,
    read_at: Cell<i64>,
    next_at: Cell<i64>,
}

impl Melcloud {
    /// Reads the units when it is time; those known when the service does not answer.
    fn refresh(&self) -> Result<()> {
        let account = host::account(ACCOUNT).map_err(|_| Error::Invalid(LINK.into()))?;
        let of = (account["email"].clone(), account["password"].clone());
        if *self.of.borrow() != of {
            if self.of.borrow().0 != of.0 {
                self.units.borrow_mut().clear();
                self.read_at.set(0);
            }
            *self.of.borrow_mut() = of;
            self.next_at.set(0);
        }
        let now = host::now();
        let stale = now - self.read_at.get() > STALE_S;
        if now >= self.next_at.get() {
            self.next_at.set(now + EVERY_S);
            let read = units(&self.cloud).map(|units| {
                *self.units.borrow_mut() = units;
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

impl Driver for Melcloud {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Melcloud::default())
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        Ok(Described { model: "MELCloud".into(), firmware: None, identity: None, devices: self.units.borrow().values().flat_map(Unit::devices).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(self.units.borrow().values().flat_map(Unit::states).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if action != "set" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        self.refresh()?;
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        // Only a unit of this account.
        let unit = id.parse().ok().and_then(|id: i64| self.units.borrow().get(&id).cloned()).ok_or_else(|| Error::Invalid(format!("{reference}: not a unit of this account")))?;
        // Told by the service rather than by the last reading: someone may have changed it since.
        let mut state = self.cloud.call("GET", &format!("Device/Get?id={}&buildingID={}", unit.id, unit.building), None)?;
        if !state.is_object() {
            return Err(Error::Unreachable("MELCloud: unexpected answer".into()));
        }
        let mut now = unit;
        now.settle(&state);
        let changes = now.order(part, trait_name, params)?;
        for (k, v) in changes.fields {
            state[k] = v;
        }
        state["EffectiveFlags"] = json!(changes.flags);
        state["HasPendingCommand"] = json!(true);
        let answer = self.cloud.call("POST", if now.water { "Device/SetAtw" } else { "Device/SetAta" }, Some(&state))?;
        now.settle(&state);
        now.settle(&answer);
        self.units.borrow_mut().insert(now.id, now);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        // The serial number and the addresses of a unit are left out.
        let told = ["Power", "Mode", "Temp", "Fan", "Has", "Can", "Supports", "Offline", "Idle", "HotWater"];
        let units: Vec<Value> = self
            .units
            .borrow()
            .values()
            .map(|u| json!({"water": u.water, "state": u.state.iter().filter(|(k, _)| told.iter().any(|t| k.contains(t))).map(|(k, v)| (k.clone(), v.clone())).collect::<BTreeMap<_, _>>()}))
            .collect();
        Ok(json!({"units": units, "read_at": self.read_at.get(), "next_at": self.next_at.get()}))
    }
}

module!(driver: Melcloud, service: Account);
