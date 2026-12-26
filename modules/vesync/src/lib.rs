//! VeSync: the purifiers, humidifiers and fans of Levoit and the plugs of Etekcity, through the
//! account of the VeSync app ([`cloud`]). Each product is read with one request a minute: VeSync
//! counts the requests of an account in a day.

mod cloud;
mod product;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud::{Cloud, Listed};
use product::{Kind, Model};
use std::cell::RefCell;

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account("vesync")?;
        // Kept as the hash the sign-in sends.
        if let Some(p) = a["password"].as_str().map(str::trim).filter(|p| !p.is_empty()) {
            host::account_update(&json!({"password": cloud::hashed(p), "session": null}))?;
        }
        let all = Cloud::default().devices()?;
        let (known, other): (Vec<_>, Vec<_>) = all.iter().partition(|d| product::find(&d.kind).is_some());
        let names = |l: Vec<&Listed>| l.into_iter().map(|d| d.name.clone()).collect::<Vec<_>>();
        host::account_update(&json!({"shown": {"devices": names(known), "not_handled": names(other)}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

#[derive(Default)]
pub struct VeSync {
    cloud: Cloud,
    products: RefCell<Vec<(Listed, &'static Model)>>,
}

impl VeSync {
    fn list(&self) -> Result<()> {
        let all = self.cloud.devices()?.into_iter().filter_map(|d| product::find(&d.kind).map(|m| (d, m))).collect();
        self.products.replace(all);
        Ok(())
    }

    fn send(&self, d: &Listed, m: &Model, (method, data): product::Order) -> Result<Value> {
        if m.kind == Kind::Plug {
            self.cloud.first_plugs(d, method, data)
        } else {
            self.cloud.bypass(d, method, data)
        }
    }
}

impl Driver for VeSync {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(VeSync::default())
    }

    fn describe(&self) -> Result<Described> {
        self.list()?;
        Ok(Described { model: "VeSync".into(), firmware: None, identity: None, devices: self.products.borrow().iter().flat_map(|(d, m)| m.devices(d)).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        if self.products.borrow().is_empty() {
            self.list()?;
        }
        let mut out = vec![];
        for (d, m) in self.products.borrow().iter() {
            match self.send(d, m, m.asked()) {
                Ok(v) if v["connectionStatus"] != "offline" => out.extend(m.states(d, &v)),
                Ok(_) => {}
                // One unplugged does not hide the others.
                Err(e) if cloud::of_one_device(&e) => host::log("debug", &format!("{}: {e:?}", d.kind)),
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.products.borrow().is_empty() {
            self.list()?;
        }
        let (cid, part) = reference.split_once('/').unwrap_or((reference, ""));
        let known = self.products.borrow();
        let (d, m) = known.iter().find(|(d, _)| d.cid == cid).ok_or_else(|| Error::Unsupported(format!("{reference}: unknown device")))?;
        for order in m.orders(part, trait_name, action, params)? {
            self.send(d, m, order)?;
        }
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let all = self.cloud.devices()?;
        Ok(json!({"devices": all.iter().map(|d| {
            let known = product::find(&d.kind);
            json!({"type": d.kind, "known": known.is_some(), "state": known.and_then(|m| self.send(d, m, m.asked()).ok())})
        }).collect::<Vec<_>>()}))
    }
}

module!(driver: VeSync, service: Account);

#[cfg(test)]
mod tests;
