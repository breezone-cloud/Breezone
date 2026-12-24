//! Mitsubishi Electric air conditioners and heat pumps (Ecodan) of the MELCloud Home app, through
//! its account. The units have no open local interface.
//!
//! One request reads everything (`GET /context`). What it tells lags a few seconds behind an
//! order: the settings just sent are told instead for a minute.

mod signin;
#[cfg(test)]
mod tests;
mod unit;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Map, Result, Service, State, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use unit::{text, Unit};

const API: &str = "https://mobile.bff.melcloudhome.com";
const AGENT: &str = "MonitorAndControl.App.Mobile/52 CFNetwork/3860.400.51 Darwin/25.3.0";
const ACCOUNT: &str = "melcloud_home";
const TIMEOUT_MS: u32 = 15_000;
/// How long the settings of an order are told instead of those of the service.
const LAG_S: i64 = 60;

const REFUSED: &str = "MELCloud Home refuses this account: link it again in Settings › Accounts and services";

fn once(method: &str, path: &str, body: Option<&str>) -> Result<host::Answer> {
    let token = host::access_token().map_err(|e| if format!("{e:?}").contains("refuses the refresh token") { Error::Invalid(REFUSED.into()) } else { e })?;
    let bearer = format!("Bearer {token}");
    let headers = [("Authorization", bearer.as_str()), ("Accept", "application/json"), ("Content-Type", "application/json"), ("User-Agent", AGENT)];
    host::request(method, &format!("{API}{path}"), &headers, body.map(str::as_bytes), TIMEOUT_MS)
}

fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let body = body.map(Value::to_string);
    let mut a = once(method, path, body.as_deref())?;
    if a.status == 401 {
        // The access ended before its time: another one.
        host::account_update(&json!({"expires_at": 0}))?;
        a = once(method, path, body.as_deref())?;
    }
    match a.status {
        200..=299 => Ok(a.json().unwrap_or(Value::Null)),
        401 => Err(Error::Invalid(REFUSED.into())),
        429 => Err(Error::Unreachable("MELCloud Home: too many requests, try again later".into())),
        s @ 400..=499 => Err(Error::Invalid(format!("MELCloud Home: HTTP {s}"))),
        s => Err(Error::Unreachable(format!("MELCloud Home: HTTP {s}"))),
    }
}

/// The units of the account, those of the homes shared with it included.
fn units() -> Result<Vec<Unit>> {
    let v = call("GET", "/context", None)?;
    if !v["buildings"].is_array() && !v["guestBuildings"].is_array() {
        return Err(Error::Unreachable("MELCloud Home: unexpected answer".into()));
    }
    let homes: Vec<&Value> = ["buildings", "guestBuildings"].iter().filter_map(|k| v[*k].as_array()).flatten().collect();
    let mut out: Vec<Unit> = vec![];
    for h in &homes {
        let home = h["name"].as_str().filter(|_| homes.len() > 1);
        for (key, water) in [("airToAirUnits", false), ("airToWaterUnits", true)] {
            out.extend(h[key].as_array().into_iter().flatten().filter_map(|u| Unit::from(u, water, home)));
        }
    }
    Ok(out)
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account(ACCOUNT)?;
        let field = |k: &str| a[k].as_str().filter(|v| !v.trim().is_empty());
        match (field("email"), field("password")) {
            (Some(email), Some(password)) => signin::sign_in(email.trim(), password)?,
            _ if field("refresh_token").is_some() => {}
            _ => return Err(Error::Invalid("MELCloud Home: the e-mail and the password of the account are required".into())),
        }
        let names: Vec<String> = units()?.into_iter().map(|u| u.name).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

/// The settings of an order, and until when they are told.
type Sent = (i64, BTreeMap<String, String>);

pub struct MelcloudHome {
    units: RefCell<Vec<Unit>>,
    /// By unit: the settings just sent.
    sent: RefCell<BTreeMap<String, Sent>>,
}

impl MelcloudHome {
    fn refresh(&self) -> Result<()> {
        host::account(ACCOUNT).map_err(|_| Error::Invalid("MELCloud Home: link the account in Settings › Accounts and services".into()))?;
        let mut units = units()?;
        let mut sent = self.sent.borrow_mut();
        sent.retain(|_, (until, _)| *until > host::now());
        for u in &mut units {
            if let Some((_, settings)) = sent.get(&u.id) {
                u.settings.extend(settings.clone());
            }
        }
        *self.units.borrow_mut() = units;
        Ok(())
    }
}

impl Driver for MelcloudHome {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(MelcloudHome { units: RefCell::default(), sent: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        Ok(Described { model: "MELCloud Home".into(), firmware: None, identity: None, devices: self.units.borrow().iter().flat_map(Unit::devices).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(self.units.borrow().iter().flat_map(Unit::states).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if action != "set" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        if self.units.borrow().is_empty() {
            self.refresh()?;
        }
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        // Only a unit of this account.
        let unit = self.units.borrow().iter().find(|u| u.id == id).cloned().ok_or_else(|| Error::Invalid(format!("{reference}: not a unit of this account")))?;
        let changes = unit.order(part, trait_name, params)?;
        let (path, body) = unit.message(&changes);
        call("PUT", &path, Some(&body))?;
        let settings: BTreeMap<String, String> = changes.iter().filter_map(|(k, v)| Some((k.clone(), text(v)?))).collect();
        if let Some(u) = self.units.borrow_mut().iter_mut().find(|u| u.id == id) {
            u.settings.extend(settings.clone());
        }
        let mut sent = self.sent.borrow_mut();
        let (until, kept) = sent.entry(id.to_string()).or_default();
        if *until <= host::now() {
            kept.clear();
        }
        *until = host::now() + LAG_S;
        kept.extend(settings);
        drop(sent);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let units: Vec<Map<String, Value>> = self
            .units
            .borrow()
            .iter()
            .map(|u| {
                Map::from_iter([
                    ("water".to_string(), json!(u.water)),
                    ("connected".to_string(), json!(u.connected)),
                    ("capabilities".to_string(), u.caps.clone()),
                    ("settings".to_string(), json!(u.settings)),
                ])
            })
            .collect();
        Ok(json!({"units": units}))
    }
}

module!(driver: MelcloudHome, service: Account);
