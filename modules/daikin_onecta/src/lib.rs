//! Daikin air conditioners and Altherma heat pumps of the Onecta app, through Daikin's official
//! API, for the units the local module `daikin` does not reach (recent Wi-Fi adapters, Altherma).
//!
//! The account is an application of the user on developer.cloud.daikineurope.com (free): its
//! client id and secret, and the code of one authorisation in the browser.
//!
//!   GET   /v1/gateway-devices → every unit, with all it tells and what each setting takes
//!   PATCH /v1/gateway-devices/{gateway}/management-points/{point}/characteristics/{name}
//!         {value, path?}: one setting at a time
//!
//! Daikin takes 200 requests a day, and says in each answer how many are left. The readings are
//! spread over the day to keep a part of them for the orders; what was read is kept in the store,
//! so that a restart costs nothing.

mod api;
mod point;
#[cfg(test)]
mod tests;

use api::{Quota, ACCOUNT};
use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Result, Service, State, Value};
use point::Point;
use std::cell::RefCell;

const DAY: i64 = 24 * 3600;
/// The share of the requests of the day the readings take, in percent.
const READINGS: i64 = 60;
/// After a reading that failed.
const AGAIN_S: i64 = 600;
/// Daikin tells the former state for a while after an order: it is not read then.
const LAG_S: i64 = 60;
/// A state older than this is no longer told.
const STALE_S: i64 = 6 * 3600;

fn read_points(quota: &mut Quota) -> Result<Vec<Point>> {
    let v = api::call(quota, "GET", "", None)?;
    let gateways = v.as_array().ok_or_else(|| Error::Unreachable("Daikin Onecta: unexpected answer".into()))?;
    Ok(gateways.iter().flat_map(point::points).collect())
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        api::link(&host::account(ACCOUNT)?)?;
        let names: Vec<String> = read_points(&mut Quota::default())?.into_iter().map(|p| p.name).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

/// What is kept from one reading to the next, and across restarts.
#[derive(Default)]
struct Kept {
    /// The application these units were read with.
    client: Value,
    points: Vec<Point>,
    read_at: i64,
    next_at: i64,
    quota: Quota,
}

impl Kept {
    fn load() -> Kept {
        let stored = |key: &str| host::store_get(key).and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or(Value::Null);
        let v = stored("kept");
        Kept {
            client: v["client"].clone(),
            points: (0..v["points"].as_u64().unwrap_or(0)).filter_map(|i| Point::from(&stored(&format!("point/{i}")))).collect(),
            read_at: v["read_at"].as_i64().unwrap_or(0),
            next_at: v["next_at"].as_i64().unwrap_or(0),
            quota: Quota::from(&v["quota"]),
        }
    }

    /// The units one by one: together, they may be more than a value of the store takes.
    fn save_points(&self) {
        for (i, p) in self.points.iter().enumerate() {
            host::store_set(&format!("point/{i}"), Some(p.to_json().to_string().as_bytes()));
        }
    }

    fn save(&self) {
        let v = json!({"client": self.client, "points": self.points.len(), "read_at": self.read_at, "next_at": self.next_at, "quota": self.quota.to_json()});
        host::store_set("kept", Some(v.to_string().as_bytes()));
    }

    /// Seconds from one reading to the next.
    fn pace(&self) -> i64 {
        let day = self.quota.day.unwrap_or(200).max(1);
        let every = (DAY * 100 / (day * READINGS)).max(60);
        // Few are left: they are for the orders.
        if self.quota.left.is_some_and(|l| l * 10 <= day) {
            every.max(2 * 3600)
        } else {
            every
        }
    }

    /// Reads the units when it is time; those known when Daikin does not answer.
    fn refresh(&mut self) -> Result<()> {
        let account = host::account(ACCOUNT).map_err(|_| Error::Invalid("Daikin Onecta: connect the account in Settings › Accounts and services".into()))?;
        if self.client != account["client_id"] {
            *self = Kept { client: account["client_id"].clone(), ..Kept::default() };
        }
        let now = host::now();
        let stale = now - self.read_at > STALE_S;
        if now >= self.next_at {
            let read = read_points(&mut self.quota);
            self.next_at = now + if read.is_ok() { self.pace() } else { AGAIN_S };
            let failed = match read {
                Ok(points) => {
                    self.points = points;
                    self.read_at = now;
                    self.save_points();
                    None
                }
                Err(e) => Some(e),
            };
            self.save();
            return match failed {
                None => Ok(()),
                Some(e) if stale || matches!(e, Error::Invalid(_)) => Err(e),
                Some(e) => {
                    host::log("info", &format!("{e:?}"));
                    Ok(())
                }
            };
        }
        if stale {
            return Err(Error::Unreachable("Daikin Onecta has not answered for a while".into()));
        }
        Ok(())
    }
}

pub struct Onecta {
    kept: RefCell<Kept>,
}

impl Driver for Onecta {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Onecta { kept: RefCell::new(Kept::load()) })
    }

    fn describe(&self) -> Result<Described> {
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        Ok(Described { model: "Daikin Onecta".into(), firmware: None, identity: None, devices: k.points.iter().flat_map(Point::devices).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        Ok(k.points.iter().flat_map(Point::states).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if action != "set" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        let mut parts = reference.splitn(3, '/');
        let (gateway, id, part) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
        // Only a unit of this account.
        let at = k.points.iter().position(|p| p.gateway == gateway && p.id == id).ok_or_else(|| Error::Invalid(format!("{reference}: not a unit of this account")))?;
        let changes = k.points[at].order(part, trait_name, params)?;
        let mut done = Ok(());
        for c in changes {
            let path = format!("/{gateway}/management-points/{id}/characteristics/{}", c.characteristic);
            done = api::call(&mut k.quota, "PATCH", &path, Some(&c.body())).map(|_| ());
            if done.is_err() {
                break;
            }
            k.points[at].settle(&c);
        }
        k.next_at = k.next_at.max(host::now() + LAG_S);
        k.save_points();
        k.save();
        drop(k);
        host::changed();
        done
    }

    fn diagnostic(&self) -> Result<Value> {
        let k = self.kept.borrow();
        let points: Vec<Value> = k
            .points
            .iter()
            .map(|p| {
                let of = |key: &str| p.v[key].clone();
                json!({"connected": p.connected, "type": of("managementPointType"), "on": of("onOffMode"), "mode": of("operationMode"), "control": of("controlMode"),
                    "temperatures": of("temperatureControl"), "fan": of("fanControl"), "sensors": of("sensoryData")})
            })
            .collect();
        Ok(json!({"points": points, "requests": k.quota.to_json(), "read_at": k.read_at, "next_at": k.next_at}))
    }
}

module!(driver: Onecta, service: Account);
