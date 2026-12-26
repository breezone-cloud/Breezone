//! Dreame's robot vacuums, through the account of the Dreamehome app ([`cloud`]): each is read
//! with one request ([`robot`]).

mod cloud;
mod robot;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud::{Cloud, Robot};
use std::cell::RefCell;

const TRAIT: &str = "vacuum";

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account("dreame")?;
        // Kept as what the app sends, never as it was typed.
        if let Some(p) = a["password"].as_str().map(str::trim).filter(|p| !p.is_empty()) {
            host::account_update(&json!({"password": cloud::hashed(p)}))?;
        }
        let (robots, others) = Cloud::default().robots()?;
        let names: Vec<&str> = robots.iter().map(|r| r.name.as_str()).collect();
        host::account_update(&json!({"shown": {"devices": names, "not_handled": others}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

#[derive(Default)]
pub struct Dreame {
    cloud: Cloud,
    robots: RefCell<Vec<Robot>>,
}

impl Dreame {
    fn list(&self) -> Result<Vec<Robot>> {
        let robots = self.cloud.robots()?.0;
        self.robots.replace(robots.clone());
        Ok(robots)
    }

    fn known(&self) -> Result<Vec<Robot>> {
        let known = self.robots.borrow().clone();
        if known.is_empty() {
            self.list()
        } else {
            Ok(known)
        }
    }

    fn state(&self, r: &Robot) -> Result<Option<State>> {
        let p = robot::props(&self.cloud.send(r, "get_properties", &robot::asked())?);
        Ok(robot::state_of(&p, robot::old_states(&r.model, &r.firmware)))
    }

    fn order(&self, r: &Robot, (method, params): (&str, Value)) -> Result<()> {
        let result = self.cloud.send(r, method, &params)?;
        if robot::done(&result) {
            Ok(())
        } else {
            Err(Error::Invalid(format!("{} refuse cette commande pour le moment", r.name)))
        }
    }
}

impl Driver for Dreame {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Dreame::default())
    }

    fn describe(&self) -> Result<Described> {
        let devices = self.list()?.into_iter().map(|r| device(r.did, TRAIT, &["vacuum@1"], r.name)).collect();
        Ok(Described { model: "Dreame".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = vec![];
        for r in self.known()? {
            match self.state(&r) {
                Ok(s) => out.extend(s.map(|s| (r.did.clone(), s))),
                // One switched off does not hide the others.
                Err(e) if cloud::of_one_robot(&e) => host::log("debug", &format!("{}: {e:?}", r.model)),
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if trait_name != TRAIT {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}")));
        }
        // Only a robot of this account.
        let r = self.known()?.into_iter().find(|r| r.did == reference).ok_or_else(|| Error::Invalid(format!("{reference} : inconnu de ce compte")))?;
        let order = robot::order(&r.did, action, params)?;
        if action == "set" {
            let (siid, piid) = robot::SETTINGS;
            let p = robot::props(&self.cloud.send(&r, "get_properties", &json!([{"did": "0", "siid": siid, "piid": piid}]))?);
            if let Some(off) = robot::boost_off(&r.did, &p) {
                self.order(&r, off)?;
            }
        }
        self.order(&r, order)?;
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let robots = self.known()?;
        let one = |r: &Robot| {
            json!({
                "model": r.model,
                "firmware": r.firmware,
                "old_states": robot::old_states(&r.model, &r.firmware),
                "properties": self.cloud.send(r, "get_properties", &robot::asked()).ok(),
            })
        };
        Ok(json!({"robots": robots.iter().map(one).collect::<Vec<_>>()}))
    }
}

module!(driver: Dreame, service: Account);

#[cfg(test)]
mod tests;
