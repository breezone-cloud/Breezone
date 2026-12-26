//! Viessmann boilers, heat pumps, ventilation and radiator valves through the ViCare cloud: they
//! have no local interface.
//!
//!   GET  /equipment/installations?includeGateways=true → the homes, their gateways, the appliances
//!   GET  /features/installations/{home}/gateways/{gateway}/features?includeDevicesFeatures=true
//!        → what every appliance behind a gateway tells, and the commands it takes
//!   POST /features/installations/{home}/gateways/{gateway}/devices/{device}/features/{feature}/commands/{command}
//!
//! The free plan takes 1450 calls a day: one gateway is read every two minutes, several in turn as
//! often altogether.

mod api;
#[cfg(test)]
mod tests;
mod unit;

use api::Spent;
use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Result, Service, State, Value};
use std::cell::RefCell;
use unit::Unit;

const EVERY_S: i64 = 120;
/// After an order, once the appliance has taken it.
const SOON_S: i64 = 20;
/// The list of the appliances is read again after this.
const LIST_S: i64 = 12 * 3600;
/// Kept for the gateways that do not answer.
const STALE_S: i64 = 1800;

struct Gateway {
    site: String,
    serial: String,
    /// Id and model of the appliances.
    devices: Vec<(String, String)>,
    units: Vec<Unit>,
    read_at: i64,
}

#[derive(Default)]
struct Kept {
    gateways: Vec<Gateway>,
    listed_at: i64,
    next_at: i64,
    /// Nothing is asked before: the calls of the day are used up.
    until: i64,
}

fn text(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_string)
}

/// `E3_Vitodens_200` → `Vitodens 200`.
fn model(id: &str) -> String {
    let m = id.trim_start_matches("E3_").replace('_', " ");
    if m.trim().is_empty() {
        "Viessmann".into()
    } else {
        m
    }
}

fn safe(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':'))
}

impl Kept {
    fn call(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        if host::now() < self.until {
            return Err(Error::Unreachable(api::SPENT.into()));
        }
        api::call(method, path, body)?.map_err(|Spent(until)| {
            self.until = until.clamp(host::now() + 60, host::now() + 24 * 3600);
            Error::Unreachable(api::SPENT.into())
        })
    }

    fn list(&mut self) -> Result<()> {
        let v = self.call("GET", "/equipment/installations?includeGateways=true", None)?;
        let mut found = vec![];
        for site in v["data"].as_array().into_iter().flatten() {
            for g in site["gateways"].as_array().into_iter().flatten() {
                let devices = g["devices"].as_array().into_iter().flatten().map(|d| (text(&d["id"]), model(d["modelId"].as_str().unwrap_or_default())));
                let devices: Vec<_> = devices.filter(|(id, _)| safe(id)).collect();
                let (site, serial) = (text(&site["id"]), text(&g["serial"]));
                if safe(&site) && safe(&serial) && !devices.is_empty() {
                    found.push(Gateway { site, serial, devices, units: vec![], read_at: 0 });
                }
            }
        }
        for g in &mut found {
            if let Some(old) = self.gateways.iter_mut().find(|o| o.serial == g.serial) {
                (g.units, g.read_at) = (std::mem::take(&mut old.units), old.read_at);
            }
        }
        self.gateways = found;
        self.listed_at = host::now();
        Ok(())
    }

    fn read_gateway(&mut self, at: usize) -> Result<()> {
        let (site, serial) = (self.gateways[at].site.clone(), self.gateways[at].serial.clone());
        let v = self.call("GET", &format!("/features/installations/{site}/gateways/{serial}/features?includeDevicesFeatures=true"), None)?;
        let all = v["data"].as_array().ok_or_else(|| Error::Unreachable("Viessmann: unexpected answer".into()))?;
        let g = &mut self.gateways[at];
        g.units = g
            .devices
            .iter()
            .map(|(id, name)| {
                let of = |f: &&Value| f["deviceId"].as_str().map_or_else(|| f["uri"].as_str().is_some_and(|u| u.contains(&format!("/devices/{id}/"))), |d| d == id);
                let on = all.iter().filter(of).filter(|f| f["isEnabled"] != false);
                let features: serde_json::Map<String, Value> =
                    on.filter_map(|f| Some((f["feature"].as_str()?.to_string(), json!({"properties": f["properties"], "commands": f["commands"]})))).collect();
                Unit { site: site.clone(), gateway: serial.clone(), id: id.clone(), name: name.clone(), features }
            })
            .collect();
        g.read_at = host::now();
        Ok(())
    }

    fn refresh(&mut self) -> Result<()> {
        let now = host::now();
        if self.gateways.is_empty() || now - self.listed_at > LIST_S {
            let listed = self.list();
            if self.gateways.is_empty() {
                listed?;
                return Err(Error::Invalid("Viessmann: no appliance in this account".into()));
            }
            self.next_at = 0;
        }
        if now < self.next_at {
            return Ok(());
        }
        let mut failed = None;
        for at in 0..self.gateways.len() {
            // A gateway out of reach does not hide the others.
            if let Err(e) = self.read_gateway(at) {
                failed = Some(e);
            }
        }
        self.next_at = now + EVERY_S * self.gateways.len() as i64;
        for g in &mut self.gateways {
            if now - g.read_at > STALE_S {
                g.units.clear();
            }
        }
        match failed {
            Some(e) if matches!(e, Error::Invalid(_)) || self.gateways.iter().all(|g| g.units.is_empty()) => Err(e),
            _ => Ok(()),
        }
    }

    fn units(&self) -> impl Iterator<Item = &Unit> {
        self.gateways.iter().flat_map(|g| &g.units)
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        api::link(&host::account(api::ACCOUNT)?)?;
        let mut kept = Kept::default();
        kept.list()?;
        let names: Vec<&String> = kept.gateways.iter().flat_map(|g| g.devices.iter().map(|(_, n)| n)).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

pub struct ViCare {
    kept: RefCell<Kept>,
}

impl Driver for ViCare {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(ViCare { kept: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        let devices = k.units().flat_map(Unit::parts).map(|(d, _)| d).collect();
        Ok(Described { model: "Viessmann ViCare".into(), firmware: None, identity: k.gateways.first().map(|g| format!("vicare-{}", g.serial)), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        Ok(k.units().flat_map(Unit::parts).map(|(d, s)| (d.reference, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if action != "set" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        let mut parts = reference.splitn(3, '/');
        let (gateway, id, part) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
        // Only an appliance of this account.
        let g = k.gateways.iter().position(|g| g.serial == gateway).ok_or_else(|| Error::Invalid(format!("{reference}: unknown device")))?;
        let u = k.gateways[g].units.iter().position(|u| u.id == id).ok_or_else(|| Error::Invalid(format!("{reference}: unknown device")))?;
        let orders = k.gateways[g].units[u].order(part, params)?;
        let site = k.gateways[g].units[u].site.clone();
        for o in &orders {
            let path = format!("/features/installations/{site}/gateways/{gateway}/devices/{id}/features/{}/commands/{}", o.0, o.1);
            k.call("POST", &path, Some(&o.2))?;
            k.gateways[g].units[u].settle(o);
        }
        k.next_at = host::now() + SOON_S;
        drop(k);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let k = self.kept.borrow();
        let units: Vec<Value> = k.units().map(|u| json!({"model": u.name, "features": u.features.keys().collect::<Vec<_>>()})).collect();
        Ok(json!({"units": units, "next_at": k.next_at, "until": k.until}))
    }
}

module!(driver: ViCare, service: Account);
