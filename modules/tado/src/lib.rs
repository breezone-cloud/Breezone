//! tado° thermostats, radiator valves and air conditioning controls, through the tado° account.
//!
//! The account is linked as tado° asks third parties to: a code confirmed on its site (OAuth 2
//! device flow). Homes of the V3+ generation are read on `my.tado.com`, those of tado° X on
//! `hops.tado.com`.
//!
//! tado° takes 100 requests a day from an account without a subscription (20,000 with one), and
//! says in each answer how many are left. The readings are spread over the day to keep a part of
//! them for the orders: between two of them, the last state is told again. What was read is kept
//! in the store, so that a restart costs nothing.

mod api;
#[cfg(test)]
mod tests;
mod zone;

use api::{Quota, HOPS, MY};
use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Map, Result, Service, State, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;

const CLIMATE: &str = "climate.zone";
const SWITCH: &str = "generic.switch";
const BUTTON: &str = "generic.button";

/// The rooms change seldom.
const ROOMS_S: i64 = 24 * 3600;
/// An account with more requests a day than this has a subscription.
const PLENTY: i64 = 1000;
/// The share of the requests of the day the readings take, in percent.
const READINGS: i64 = 60;
const DAY: i64 = 24 * 3600;
/// After a reading that failed.
const AGAIN_S: i64 = 600;
/// A state older than this is no longer told.
const STALE_S: i64 = 6 * 3600;

#[derive(Clone)]
struct Home {
    id: i64,
    name: String,
    /// The tado° X generation.
    x: bool,
}

fn homes_of(account: &Value) -> Vec<Home> {
    let home = |h: &Value| Some(Home { id: h["id"].as_i64()?, name: h["name"].as_str().unwrap_or("tado°").to_string(), x: h["x"] == true });
    account["homes"].as_array().into_iter().flatten().filter_map(home).collect()
}

fn homes() -> Result<Vec<Home>> {
    host::account("tado").map(|a| homes_of(&a)).map_err(|_| Error::Invalid("tado°: link the account in Settings › Accounts and services".into()))
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account("tado")?;
        if a["refresh_token"].as_str().is_none_or(str::is_empty) && !api::link(a["device_code"].as_str())? {
            return Ok(());
        }
        let mut quota = Quota::default();
        let known = homes_of(&a);
        let me = api::call(&mut quota, "GET", &format!("{MY}/me"), None)?;
        let mut homes = vec![];
        for h in me["homes"].as_array().into_iter().flatten() {
            let Some(id) = h["id"].as_i64() else { continue };
            let x = match known.iter().find(|k| k.id == id) {
                Some(k) => k.x,
                None => api::call(&mut quota, "GET", &format!("{MY}/homes/{id}"), None)?["generation"] == "LINE_X",
            };
            homes.push(json!({"id": id, "name": h["name"], "x": x}));
        }
        let names: Vec<&str> = homes.iter().filter_map(|h| h["name"].as_str()).collect();
        host::account_update(&json!({"homes": homes, "shown": {"link": null, "name": names.join(", ")}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

/// What is kept from one reading to the next, and across restarts.
#[derive(Default)]
struct Kept {
    /// By reference: `{home, id, name, type, x, caps, end}`.
    zones: BTreeMap<String, Value>,
    zones_at: i64,
    /// The homes these rooms are of.
    homes: Vec<i64>,
    /// By reference: the setting tado° told last, as it writes it.
    settings: BTreeMap<String, Value>,
    /// By reference: the last setpoint of a zone, kept while it is off.
    setpoints: BTreeMap<String, f64>,
    /// By reference: the last setting of a zone that was on. tado° tells no mode of one that is off.
    used: BTreeMap<String, Value>,
    states: BTreeMap<String, State>,
    read_at: i64,
    next_at: i64,
    quota: Quota,
}

impl Kept {
    fn load() -> Kept {
        let v: Value = host::store_get("kept").and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
        let map = |k: &str| v[k].as_object().cloned().unwrap_or_default();
        Kept {
            zones: map("zones").into_iter().collect(),
            zones_at: v["zones_at"].as_i64().unwrap_or(0),
            homes: v["homes"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect(),
            settings: map("settings").into_iter().collect(),
            setpoints: map("setpoints").into_iter().filter_map(|(k, v)| Some((k, v.as_f64()?))).collect(),
            used: map("used").into_iter().collect(),
            states: map("states").into_iter().filter_map(|(k, v)| Some((k, v.as_object()?.clone().into_iter().collect()))).collect(),
            read_at: v["read_at"].as_i64().unwrap_or(0),
            next_at: v["next_at"].as_i64().unwrap_or(0),
            quota: Quota::from(&v["quota"]),
        }
    }

    fn save(&self) {
        let v = json!({
            "zones": self.zones, "zones_at": self.zones_at, "homes": self.homes, "settings": self.settings, "setpoints": self.setpoints, "used": self.used,
            "states": self.states, "read_at": self.read_at, "next_at": self.next_at, "quota": self.quota.to_json(),
        });
        host::store_set("kept", Some(v.to_string().as_bytes()));
    }

    /// Notes the setting a zone has now.
    fn settled(&mut self, reference: &str, setting: &Value) {
        if let Some(t) = zone::setpoint(setting) {
            self.setpoints.insert(reference.into(), t);
        }
        if setting["power"] == "ON" {
            self.used.insert(reference.into(), setting.clone());
        }
        self.settings.insert(reference.into(), setting.clone());
    }

    /// Seconds from one reading to the next, for that many homes (a request each).
    fn pace(&self, homes: usize) -> i64 {
        let day = self.quota.day.unwrap_or(100).max(1);
        if day >= PLENTY {
            return 60;
        }
        let homes = i64::try_from(homes).unwrap_or(1).max(1);
        let every = DAY * homes * 100 / (day * READINGS);
        // Few are left: they are for the orders.
        if self.quota.left.is_some_and(|l| l * 10 <= day) {
            every.max(2 * 3600)
        } else {
            every
        }
    }

    fn load_zones(&mut self, homes: &[Home]) -> Result<()> {
        let mut zones = BTreeMap::new();
        for h in homes {
            if h.x {
                let v = api::call(&mut self.quota, "GET", &format!("{HOPS}/homes/{}/roomsAndDevices", h.id), None)?;
                for r in v["rooms"].as_array().into_iter().flatten() {
                    let Some(id) = r["roomId"].as_i64() else { continue };
                    let zone = json!({"home": h.id, "id": id, "name": r["roomName"], "type": zone::HEATING, "x": true, "end": r["deviceManualControlTermination"]});
                    zones.insert(format!("{}-{id}", h.id), zone);
                }
                continue;
            }
            let v = api::call(&mut self.quota, "GET", &format!("{MY}/homes/{}/zones", h.id), None)?;
            for z in v.as_array().into_iter().flatten() {
                let (Some(id), Some(kind)) = (z["id"].as_i64(), z["type"].as_str()) else { continue };
                let reference = format!("{}-{id}", h.id);
                let old = self.zones.get(&reference).filter(|o| o["type"] == kind);
                let mut zone = json!({"home": h.id, "id": id, "name": z["name"], "type": kind, "x": false});
                // What an air conditioner takes comes from its remote: it does not change.
                if kind != zone::HEATING {
                    zone["caps"] = match old.map(|o| o["caps"].clone()).filter(Value::is_object) {
                        Some(c) => c,
                        None => api::call(&mut self.quota, "GET", &format!("{MY}/homes/{}/zones/{id}/capabilities", h.id), None)?,
                    };
                }
                zones.insert(reference, zone);
            }
        }
        self.zones = zones;
        self.zones_at = host::now();
        self.homes = homes.iter().map(|h| h.id).collect();
        Ok(())
    }

    /// The rooms, read again once a day; those known when tado° does not answer.
    fn refresh_zones(&mut self, homes: &[Home]) -> Result<()> {
        let known = homes.iter().all(|h| self.homes.contains(&h.id));
        if known && host::now() - self.zones_at < ROOMS_S {
            return Ok(());
        }
        match self.load_zones(homes) {
            Err(e) if !known => Err(e),
            Err(e) => {
                host::log("info", &format!("rooms: {e:?}"));
                Ok(())
            }
            Ok(()) => Ok(()),
        }
    }

    fn read(&mut self, homes: &[Home]) -> Result<()> {
        self.refresh_zones(homes)?;
        let mut told: Vec<(String, Value)> = vec![];
        let mut away = vec![];
        for h in homes {
            if h.x {
                let v = api::call(&mut self.quota, "GET", &format!("{HOPS}/homes/{}/rooms", h.id), None)?;
                told.extend(v.as_array().into_iter().flatten().filter_map(|r| Some((format!("{}-{}", h.id, r["id"].as_i64()?), r.clone()))));
            } else {
                let v = api::call(&mut self.quota, "GET", &format!("{MY}/homes/{}/zoneStates", h.id), None)?;
                let states = v["zoneStates"].as_object().cloned().unwrap_or_default();
                if let Some(mode) = states.values().find_map(|s| s["tadoMode"].as_str()) {
                    away.push((format!("{}-away", h.id), mode == "AWAY"));
                }
                told.extend(states.into_iter().map(|(id, s)| (format!("{}-{id}", h.id), s)));
            }
        }
        self.states.clear();
        for (reference, on) in away {
            self.states.insert(reference, State::from_iter([("on".to_string(), json!(on))]));
        }
        for (reference, v) in told {
            let Some(z) = self.zones.get(&reference).cloned() else { continue };
            self.settled(&reference, &v["setting"]);
            if let Some(s) = zone::state(&z, &v) {
                self.states.insert(reference, s);
            }
        }
        self.read_at = host::now();
        Ok(())
    }

    /// How an order of the user ends, as they chose for this zone in the tado° app.
    fn end(&mut self, reference: &str) -> Value {
        let Some(z) = self.zones.get(reference).cloned() else { return Value::Null };
        let known = z["end"]["type"].as_str();
        // tado° X tells it with the rooms, and nowhere else; it knows only these.
        if z["x"] == true && !matches!(known, Some("TIMER" | "NEXT_TIME_BLOCK" | "MANUAL")) {
            return json!({"type": "NEXT_TIME_BLOCK"});
        }
        if known.is_some() {
            return z["end"].clone();
        }
        let url = format!("{MY}/homes/{}/zones/{}/defaultOverlay", z["home"], z["id"]);
        match api::call(&mut self.quota, "GET", &url, None) {
            Ok(v) if v["terminationCondition"]["type"].is_string() => {
                let end = v["terminationCondition"].clone();
                if let Some(z) = self.zones.get_mut(reference) {
                    z["end"] = end.clone();
                }
                end
            }
            _ => json!({"type": "TADO_MODE"}),
        }
    }

    fn order(&mut self, reference: &str, params: &State) -> Result<()> {
        let z = self.zones.get(reference).cloned().ok_or_else(|| Error::Invalid(format!("{reference}: not a room of this account")))?;
        let now = self.settings.get(reference).filter(|s| s["power"] == "ON").or(self.used.get(reference)).cloned().unwrap_or(Value::Null);
        let setting = zone::order(&z, &now, self.setpoints.get(reference).copied(), params)?;
        let end = self.end(reference);
        if z["x"] == true {
            let body = json!({"setting": setting, "termination": zone::termination(&end, "type")});
            api::call(&mut self.quota, "POST", &format!("{HOPS}/homes/{}/rooms/{}/manualControl", z["home"], z["id"]), Some(&body))?;
        } else {
            let body = json!({"setting": setting, "termination": zone::termination(&end, "typeSkillBasedApp")});
            api::call(&mut self.quota, "PUT", &format!("{MY}/homes/{}/zones/{}/overlay", z["home"], z["id"]), Some(&body))?;
        }
        if let Some(s) = self.states.get_mut(reference) {
            zone::settle(&z, &setting, s);
        }
        self.settled(reference, &setting);
        Ok(())
    }

    /// The rooms of a home follow their schedules again.
    fn resume(&mut self, home: &Home) -> Result<()> {
        if home.x {
            api::call(&mut self.quota, "POST", &format!("{HOPS}/homes/{}/quickActions/resumeSchedule", home.id), Some(&json!({})))?;
        } else {
            let of_home = |z: &&Value| z["home"] == home.id && z["type"] != zone::HOT_WATER;
            let ids: Vec<String> = self.zones.values().filter(of_home).map(|z| z["id"].to_string()).collect();
            api::call(&mut self.quota, "DELETE", &format!("{MY}/homes/{}/overlay?rooms={}", home.id, ids.join(",")), None)?;
        }
        self.next_at = 0;
        Ok(())
    }

    fn away(&mut self, home: &Home, away: bool) -> Result<()> {
        let lock = format!("{MY}/homes/{}/presenceLock", home.id);
        // Back home: the phones tell the presence again, when the home has that (a subscription).
        // Locked at home, tado° would go on heating once everybody has left.
        let phones = !away && {
            let state = api::call(&mut self.quota, "GET", &format!("{MY}/homes/{}/state", home.id), None)?;
            state["showSwitchToAutoGeofencingButton"].as_bool().unwrap_or(state["presenceLocked"] == false)
        };
        if phones {
            api::call(&mut self.quota, "DELETE", &lock, None)?;
        } else {
            let body = json!({"homePresence": if away { "AWAY" } else { "HOME" }});
            api::call(&mut self.quota, "PUT", &lock, Some(&body))?;
        }
        self.next_at = 0;
        Ok(())
    }
}

pub struct Tado {
    kept: RefCell<Kept>,
}

impl Driver for Tado {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Tado { kept: RefCell::new(Kept::load()) })
    }

    fn describe(&self) -> Result<Described> {
        let homes = homes()?;
        let mut k = self.kept.borrow_mut();
        let read = k.refresh_zones(&homes);
        k.save();
        read?;
        let mut devices = vec![];
        for h in &homes {
            let named = |n: &str| if homes.len() > 1 { format!("{} · {n}", h.name) } else { n.to_string() };
            for (reference, z) in k.zones.iter().filter(|(_, z)| z["home"] == h.id) {
                let name = named(z["name"].as_str().unwrap_or("tado°"));
                devices.push(if z["type"] == zone::HOT_WATER {
                    device(reference.clone(), "switch", &["generic.switch@1"], name)
                } else {
                    device(reference.clone(), CLIMATE, &["climate.zone@1"], name)
                });
            }
            devices.push(device(format!("{}-resume", h.id), "other", &["generic.button@1"], named("Reprendre les plannings")));
            if !h.x {
                devices.push(device(format!("{}-away", h.id), "switch", &["generic.switch@1"], named("Mode absent")));
            }
        }
        Ok(Described { model: "tado°".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let homes = homes()?;
        let mut k = self.kept.borrow_mut();
        let now = host::now();
        if now >= k.next_at {
            let read = k.read(&homes);
            k.next_at = now + if read.is_ok() { k.pace(homes.len()) } else { AGAIN_S };
            k.save();
            if let Err(e) = read {
                if now - k.read_at > STALE_S {
                    return Err(e);
                }
                host::log("info", &format!("{e:?}"));
            }
        } else if now - k.read_at > STALE_S {
            return Err(Error::Unreachable("tado° has not answered for a while".into()));
        }
        Ok(k.states.iter().map(|(r, s)| (r.clone(), s.clone())).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let homes = homes()?;
        let mut k = self.kept.borrow_mut();
        let home = |suffix: &str| reference.strip_suffix(suffix).and_then(|id| homes.iter().find(|h| h.id.to_string() == id));
        let done = match (trait_name, action) {
            (BUTTON, "press") if home("-resume").is_some() => home("-resume").map_or(Ok(()), |h| k.resume(h)),
            (SWITCH, "set") if home("-away").is_some() => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` is required".into()))?;
                home("-away").map_or(Ok(()), |h| k.away(h, on))
            }
            (CLIMATE | SWITCH, "set") => k.order(reference, params),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        };
        k.save();
        done?;
        drop(k);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let k = self.kept.borrow();
        let zones: Vec<Map<String, Value>> = k
            .zones
            .iter()
            .map(|(r, z)| Map::from_iter([("type".to_string(), z["type"].clone()), ("x".to_string(), z["x"].clone()), ("setting".to_string(), json!(k.settings.get(r)))]))
            .collect();
        Ok(json!({"zones": zones, "requests": k.quota.to_json(), "read_at": k.read_at, "next_at": k.next_at}))
    }
}

module!(driver: Tado, service: Account);
