//! Vaillant, Saunier Duval, Bulex and Glow-worm, through the account of their applications
//! (myVAILLANT, MiGo Link):
//!
//!   GET /homes                                       → the installations
//!   GET /systems/{id}/meta-info/control-identifier   → which of the two families of controls
//!   GET /systems/{id}(/tli)                          → everything: state, properties, settings
//!   GET /systems/{id}/diagnostic-trouble-codes       → the faults
//!   GET …/ambisense/facilities/{id}/rooms            → the radiator valves
//!
//! Vaillant counts the calls: one by installation and by reading, the rest from time to time.

mod account;
mod system;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{devices, states, text, unsupported, Maker, Shown};
use std::cell::{Cell, RefCell};
use system::System;

const SERVICE: &str = "https://api.vaillant-group.com/service-connected-control";
const VAILLANT: Maker = Maker { kind: "vaillant", name: "Vaillant" };
/// The key of the applications, the same for everyone.
const KEY: &str = "1e0a2f3511fb4c5bbb1c7f9fedd20b1c";
const FRESH_S: i64 = 300;
const LIST_S: i64 = 12 * 3600;
const FAULTS_S: i64 = 3600;
/// What was asked shows this long before it is read again.
const HOLD_S: i64 = 45;

fn call(method: &str, url: &str, body: Option<&Value>) -> Result<Value> {
    let body = body.map(Value::to_string);
    let (status, v) = VAILLANT.call(account::login, |token| {
        let bearer = format!("Bearer {token}");
        let mut headers = vec![
            ("Authorization", bearer.as_str()),
            ("Accept", "application/json, text/plain, */*"),
            ("User-Agent", "okhttp/4.9.2"),
            ("x-app-identifier", "VAILLANT"),
            ("x-client-locale", "fr-FR"),
            ("x-idm-identifier", "KEYCLOAK"),
            ("ocp-apim-subscription-key", KEY),
        ];
        if body.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        VAILLANT.send(method, url, &headers, body.as_deref())
    })?;
    match status {
        403 => Err(Error::Unreachable("Vaillant: too many calls, trying again later".into())),
        404 if method == "GET" => Ok(Value::Null),
        400..=499 if method != "GET" => Err(Error::Invalid("Vaillant: the control refuses this setting".into())),
        _ => VAILLANT.good((status, v)),
    }
}

fn systems() -> Result<Vec<System>> {
    let homes = call("GET", &format!("{SERVICE}/end-user-app-api/v1/homes"), None)?;
    let mut out = vec![];
    for h in homes.as_array().into_iter().flatten() {
        let Some(id) = text(h, "systemId").filter(|i| i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) else { continue };
        let control = call("GET", &format!("{SERVICE}/end-user-app-api/v1/systems/{id}/meta-info/control-identifier"), None)?;
        let old = match control["controlIdentifier"].as_str() {
            Some("vrc700") => true,
            Some("tli") | None => false,
            Some(other) => {
                host::log("warn", &format!("the control « {other} » is not read"));
                continue;
            }
        };
        let valves = call("GET", &format!("{SERVICE}/end-user-app-api/v1/api/v1/ambisense/facilities/{id}/capability"), None).unwrap_or(Value::Null);
        let name = text(h, "homeName").unwrap_or_else(|| "Vaillant".into());
        out.push(System::new(id, name, old, valves["rbrCapable"].as_bool() == Some(true)));
    }
    Ok(out)
}

pub struct Vaillant {
    all: RefCell<Vec<System>>,
    listed_at: Cell<i64>,
    faults_at: Cell<i64>,
}

impl Vaillant {
    fn refresh(&self) -> Result<()> {
        let now = host::now();
        let mut kept = self.all.borrow_mut();
        if kept.is_empty() || now - self.listed_at.get() >= LIST_S {
            *kept = systems()?;
            self.listed_at.set(now);
            self.faults_at.set(0);
        }
        if kept.is_empty() {
            return Err(VAILLANT.empty());
        }
        let faults = now - self.faults_at.get() >= FAULTS_S;
        for s in kept.iter_mut().filter(|s| now >= s.until) {
            s.data = call("GET", &s.base(), None)?;
            if s.valves {
                s.rooms = call("GET", &format!("{}/rooms", s.facility()), None)?;
            }
            if faults {
                s.faults = call("GET", &format!("{SERVICE}/end-user-app-api/v1/systems/{}/diagnostic-trouble-codes", s.id), None).unwrap_or(Value::Null);
                self.faults_at.set(now);
            }
            s.until = now + FRESH_S;
        }
        Ok(())
    }

    fn shown(&self) -> Vec<Shown> {
        self.all.borrow().iter().flat_map(System::shown).collect()
    }
}

impl Driver for Vaillant {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Vaillant { all: RefCell::default(), listed_at: Cell::default(), faults_at: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let identity = self.all.borrow().first().map(|s| format!("vaillant-{}", s.id));
        Ok(Described { model: "Vaillant".into(), firmware: None, identity, devices: devices(&self.shown()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(states(self.shown()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.all.borrow().is_empty() {
            self.refresh()?;
        }
        let refused = || unsupported(reference, trait_name, action);
        let (id, part) = reference.split_once('/').ok_or_else(refused)?;
        let mut all = self.all.borrow_mut();
        let s = all.iter_mut().find(|s| s.id.starts_with(id)).ok_or_else(refused)?;
        if action != "set" {
            return Err(refused());
        }
        for order in s.order(part, params)?.ok_or_else(refused)? {
            call(order.method, &order.url, order.body.as_ref())?;
            s.expect(&order);
        }
        s.until = host::now() + HOLD_S;
        drop(all);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        Ok(json!({"systems": self.all.borrow().iter().map(|s| json!({"old": s.old, "data": s.data, "rooms": s.rooms, "faults": s.faults})).collect::<Vec<_>>()}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        host::account_update(&json!({"expires_at": 0, "access_token": null, "refresh_token": null, "realm": null, "held": null}))?;
        VAILLANT.tell(&systems()?.into_iter().map(|s| s.name).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Vaillant, service: Account);
