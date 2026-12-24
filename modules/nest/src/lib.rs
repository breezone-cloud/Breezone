//! Google Nest thermostats, through Google's official API (Smart Device Management).
//!
//! The account is the user's own: a Device Access project (console.nest.google.com/device-access,
//! a one-time fee to Google), the OAuth client of a Google Cloud project, and the code of one
//! authorisation in the browser.
//!
//!   GET  /v1/enterprises/{project}/devices → {devices: [{name, type, traits, parentRelations}]}
//!   POST /v1/enterprises/{project}/devices/{id}:executeCommand {command, params}
//!
//! Google takes 5 readings of the list a minute, and 5 orders a minute (100 an hour) for each
//! thermostat. Its cameras and doorbells are left out: their video is WebRTC only.

mod api;
#[cfg(test)]
mod tests;
mod thermostat;

use api::ACCOUNT;
use breezone_module_sdk::{host, json, module, Described, Driver, Error, HardwareRoom, Map, Result, Service, State, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use thermostat::Thermostat;

/// The list is not read again sooner: describing, reading, and the reading after an order.
const FRESH_S: i64 = 15;
/// Nothing is read for this long after Google said it was asked too much.
const BUSY_S: i64 = 60;
/// What was read is told again for this long when Google does not answer.
const STALE_S: i64 = 600;

fn thermostats(project: &str) -> Result<Vec<Thermostat>> {
    Ok(api::devices(project)?.iter().filter_map(Thermostat::from).collect())
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let account = host::account(ACCOUNT)?;
        api::link(&account)?;
        // Google counts the authorisation as done only once the list has been read.
        let names: Vec<String> = thermostats(api::project(&account).unwrap_or_default())?.iter().map(Thermostat::name).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

#[derive(Default)]
struct Kept {
    /// The project these thermostats were read in.
    project: String,
    thermostats: Vec<Thermostat>,
    read_at: i64,
    /// When they may be read again.
    next_at: i64,
}

impl Kept {
    /// Reads the thermostats when it is time; those known when Google does not answer.
    fn refresh(&mut self) -> Result<()> {
        let account = host::account(ACCOUNT).map_err(|_| Error::Invalid(api::NOT_LINKED.into()))?;
        let project = api::project(&account).ok_or_else(|| Error::Invalid(api::NOT_LINKED.into()))?;
        if self.project != project {
            *self = Kept { project: project.to_string(), ..Kept::default() };
        }
        let now = host::now();
        let known = self.read_at > 0 && now - self.read_at <= STALE_S;
        if now < self.next_at {
            return if known { Ok(()) } else { Err(Error::Unreachable(api::BUSY.into())) };
        }
        match thermostats(project) {
            Ok(list) => {
                self.thermostats = list;
                (self.read_at, self.next_at) = (now, now + FRESH_S);
                for t in &self.thermostats {
                    let key = format!("mode/{}", t.id);
                    if t.mode() != "OFF" && host::store_get(&key).as_deref() != Some(t.mode().as_bytes()) {
                        host::store_set(&key, Some(t.mode().as_bytes()));
                    }
                }
                Ok(())
            }
            Err(Error::Unreachable(e)) => {
                self.next_at = now + if e == api::BUSY { BUSY_S } else { FRESH_S };
                if known {
                    host::log("info", &e);
                    return Ok(());
                }
                Err(Error::Unreachable(e))
            }
            Err(e) => Err(e),
        }
    }
}

pub struct Nest {
    kept: RefCell<Kept>,
}

impl Driver for Nest {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Nest { kept: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        Ok(Described { model: "Google Nest".into(), firmware: None, identity: None, devices: k.thermostats.iter().flat_map(Thermostat::devices).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        Ok(k.thermostats.iter().flat_map(Thermostat::states).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if action != "set" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        // Only a thermostat of this account.
        let at = k.thermostats.iter().position(|t| t.id == id).ok_or_else(|| Error::Invalid(format!("{reference}: not a thermostat of this account")))?;
        let last = host::store_get(&format!("mode/{id}")).and_then(|b| String::from_utf8(b).ok());
        let orders = k.thermostats[at].orders(part, trait_name, params, last.as_deref())?;
        let mut done = Ok(());
        for order in orders {
            done = api::execute(&k.project, id, order.0, &order.1);
            if done.is_err() {
                break;
            }
            k.thermostats[at].settle(&order);
        }
        // Google tells the former state for a moment.
        k.next_at = k.next_at.max(host::now() + FRESH_S);
        drop(k);
        host::changed();
        done
    }

    /// The rooms of the Google Home app, with the thermostats in each.
    fn rooms(&self) -> Result<Vec<HardwareRoom>> {
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        let mut rooms: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for t in &k.thermostats {
            if let Some(room) = t.room() {
                rooms.entry(room.to_string()).or_default().extend(t.devices().into_iter().map(|d| d.reference));
            }
        }
        Ok(rooms.into_iter().map(|(name, references)| HardwareRoom { name, references }).collect())
    }

    fn diagnostic(&self) -> Result<Value> {
        let k = self.kept.borrow();
        // Neither the names given at home nor the identifiers.
        let traits = |t: &Thermostat| {
            let all = t.v["traits"].as_object().cloned().unwrap_or_default();
            Value::Object(all.into_iter().filter(|(name, _)| !name.ends_with(".Info")).collect::<Map<_, _>>())
        };
        Ok(json!({"thermostats": k.thermostats.iter().map(traits).collect::<Vec<_>>(), "read_at": k.read_at, "next_at": k.next_at}))
    }
}

module!(driver: Nest, service: Account);
