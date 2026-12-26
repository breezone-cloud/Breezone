//! Easee charging stations, through the cloud API of Easee:
//!
//!   POST /api/accounts/login {userName, password}        → the access, for a day
//!   GET  /api/chargers                                   → the stations of the account
//!   GET  /state/{id}/observations?ids=…                  → what a station says, by number
//!   POST /api/chargers/{id}/commands/…, /settings        → commands
//!
//! Easee takes 500 calls in 5 minutes.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{devices, measure, need, number, round, shown, states, text, time, unsupported, wants, Maker, Shown, REFUSED_S};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const API: &str = "https://api.easee.com";
const EASEE: Maker = Maker { kind: "easee", name: "Easee" };
const LIST_S: i64 = 3600;

/// What is asked of a station, by the numbers of Easee.
mod id {
    pub const ENABLED: i64 = 31;
    pub const PHASES: i64 = 38;
    pub const MAX_CURRENT: i64 = 47;
    pub const DYNAMIC_CURRENT: i64 = 48;
    pub const MODE: i64 = 109;
    pub const POWER: i64 = 120;
    pub const SESSION: i64 = 121;
    pub const LIFETIME: i64 = 124;
    pub const SESSION_START: i64 = 223;
    pub const CLOUD: i64 = 250;
    pub const ALL: [i64; 10] = [ENABLED, PHASES, MAX_CURRENT, DYNAMIC_CURRENT, MODE, POWER, SESSION, LIFETIME, SESSION_START, CLOUD];
}

/// Why nothing charges, as told.
fn waits(mode: i64) -> Option<&'static str> {
    Some(match mode {
        2 | 100 => "En attente",
        4 => "Charge terminée",
        6 => "Prête",
        7 | 104 | 107 => "En attente d'autorisation",
        8 => "Autorisation retirée",
        101 => "Arrêt en cours",
        103 | 108 | 109 => "En attente de puissance",
        105 | 106 => "Départ programmé",
        5 | 157..=161 => "En défaut",
        0 | 102 => "Hors ligne",
        1 => "Libre",
        3 => "En charge",
        _ => return None,
    })
}

fn login(account: &Value) -> Result<Value> {
    EASEE.held(account)?;
    let body = json!({"userName": need(account, "email")?, "password": need(account, "password")?}).to_string();
    let a = EASEE.send("POST", &format!("{API}/api/accounts/login"), &[("Content-Type", "application/json"), ("Accept", "application/json")], Some(&body))?;
    let v = a.json().unwrap_or(Value::Null);
    let access = text(&v, "accessToken").filter(|_| a.status == 200).ok_or_else(|| EASEE.hold(EASEE.refused(), REFUSED_S))?;
    Ok(json!({"access_token": access, "expires_at": host::now() + v["expiresIn"].as_f64().unwrap_or(3600.0) as i64}))
}

fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let body = body.map(Value::to_string);
    EASEE.good(EASEE.call(login, |token| {
        let bearer = format!("Bearer {token}");
        EASEE.send(method, &format!("{API}{path}"), &[("Authorization", &bearer), ("Accept", "application/json"), ("Content-Type", "application/json")], body.as_deref())
    })?)
}

struct Station {
    id: String,
    name: String,
    told: BTreeMap<i64, Value>,
}

fn stations() -> Result<Vec<Station>> {
    let v = call("GET", "/api/chargers", None)?;
    let all = v.as_array().ok_or_else(|| EASEE.unexpected())?;
    Ok(all
        .iter()
        .filter_map(|c| {
            let id = text(c, "id").filter(|i| i.chars().all(|c| c.is_ascii_alphanumeric()))?;
            Some(Station { name: text(c, "name").unwrap_or_else(|| format!("Easee {id}")), id, told: BTreeMap::new() })
        })
        .collect())
}

impl Station {
    fn refresh(&mut self) -> Result<()> {
        let ids = id::ALL.map(|i| i.to_string()).join(",");
        let v = call("GET", &format!("/state/{}/observations?ids={ids}", self.id), None)?;
        for o in v["observations"].as_array().into_iter().flatten() {
            if let Some(id) = o["id"].as_i64() {
                self.told.insert(id, o["value"].clone());
            }
        }
        Ok(())
    }

    fn n(&self, id: i64) -> Option<f64> {
        self.told.get(&id).and_then(number)
    }

    fn yes(&self, id: i64) -> Option<bool> {
        let v = self.told.get(&id)?;
        v.as_bool().or_else(|| match v.as_str()?.to_lowercase().as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        })
    }

    fn mode(&self) -> i64 {
        self.n(id::MODE).unwrap_or(0.0) as i64
    }

    fn shown(&self) -> Vec<Shown> {
        let mode = self.mode();
        let offline = matches!(mode, 0 | 102) || self.yes(id::CLOUD) == Some(false);
        let status = match mode {
            _ if offline => "fault",
            3 => "charging",
            1 => "available",
            5 | 157..=161 => "fault",
            _ => "plugged",
        };
        let most = self.n(id::MAX_CURRENT).filter(|m| *m >= 6.0).unwrap_or(32.0);
        let limit = self.n(id::DYNAMIC_CURRENT).unwrap_or(most).min(most);
        let started = self.told.get(&id::SESSION_START).and_then(Value::as_str).and_then(time).filter(|_| status == "charging");
        let mut out = vec![shown(
            self.id.clone(),
            "ev.charger",
            "ev.charger@1",
            self.name.clone(),
            json!({
                "status": status,
                "vehicle": (!offline).then_some(status != "available" && status != "fault"),
                "paused": status == "plugged" && limit < 6.0,
                "locked": self.yes(id::ENABLED) == Some(false),
                "session_energy": round(self.n(id::SESSION).unwrap_or(0.0).max(0.0), 3),
                "session_secs": started.map_or(0, |s| (host::now() - s).max(0)),
                "limit": limit.round() as i64,
                "limit_min": 6,
                "limit_max": most.round() as i64,
                "phases": match self.n(id::PHASES).map(|p| p as i64) { Some(1) => Some(1), Some(3) => Some(3), _ => None },
            }),
        )];
        let name = |label: &str| format!("{} – {label}", self.name);
        if let Some(p) = self.n(id::POWER) {
            out.push(shown(format!("{}/power", self.id), "energy", "energy.power@1", name("puissance"), json!({"power": round(p * 1000.0, 0)})));
        }
        if let Some(e) = self.n(id::LIFETIME) {
            out.push(shown(format!("{}/energy", self.id), "energy.meter", "energy.meter@1", name("énergie"), json!({"energy_in": round(e, 3)})));
        }
        let said = if offline { Some("Hors ligne") } else { waits(mode) };
        let mut state = measure(format!("{}/state", self.id), name("état"), 0.0, "");
        state.state = cloud_account::state(json!({"text": said.unwrap_or("Inconnu")}));
        out.push(state);
        out
    }
}

pub struct Easee {
    stations: RefCell<Vec<Station>>,
    listed_at: Cell<i64>,
}

impl Easee {
    fn refresh(&self) -> Result<()> {
        let now = host::now();
        let mut kept = self.stations.borrow_mut();
        if kept.is_empty() || now - self.listed_at.get() > LIST_S {
            let mut all = stations()?;
            for s in &mut all {
                if let Some(old) = kept.iter_mut().find(|o| o.id == s.id) {
                    s.told = std::mem::take(&mut old.told);
                }
            }
            *kept = all;
            self.listed_at.set(now);
        }
        if kept.is_empty() {
            return Err(EASEE.empty());
        }
        kept.iter_mut().try_for_each(Station::refresh)
    }

    fn shown(&self) -> Vec<Shown> {
        self.stations.borrow().iter().flat_map(Station::shown).collect()
    }
}

impl Driver for Easee {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Easee { stations: RefCell::default(), listed_at: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let identity = self.stations.borrow().first().map(|s| format!("easee-{}", s.id));
        Ok(Described { model: "Easee".into(), firmware: None, identity, devices: devices(&self.shown()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(states(self.shown()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.stations.borrow().is_empty() {
            self.refresh()?;
        }
        let mode = self.stations.borrow().iter().find(|s| s.id == reference).map(Station::mode);
        let Some(mode) = mode.filter(|_| trait_name == "ev.charger") else { return Err(unsupported(reference, trait_name, action)) };
        let command = |name: &str, body: Option<Value>| call("POST", &format!("/api/chargers/{reference}/commands/{name}"), body.as_ref()).map(|_| ());
        let limit = params.get("limit").and_then(Value::as_i64);
        let current = |amps: i64| command("set_dynamic_charger_current", Some(json!({"amps": amps.clamp(6, 32), "minutes": 0})));
        match action {
            "set_limit" => current(limit.ok_or_else(|| Error::Invalid("`limit` is required".into()))?)?,
            "start" => {
                if params.contains_key("energy") {
                    return Err(Error::Unsupported("Easee does not stop at an energy".into()));
                }
                if let Some(l) = limit {
                    current(l)?;
                }
                // A station that wants an authorisation gets it from the start.
                command(if matches!(mode, 7 | 8 | 104 | 107) { "start_charging" } else { "resume_charging" }, None)?;
            }
            "stop" => command("pause_charging", None)?,
            "lock" => {
                let locked = params.get("locked").and_then(Value::as_bool).map_or_else(|| wants(params), Ok)?;
                call("POST", &format!("/api/chargers/{reference}/settings"), Some(&json!({"enabled": !locked})))?;
            }
            _ => return Err(unsupported(reference, trait_name, action)),
        }
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        let all: Vec<Value> = self.stations.borrow().iter().map(|s| json!(s.told)).collect();
        Ok(json!({"stations": all}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        EASEE.restart()?;
        EASEE.tell(&stations()?.into_iter().map(|s| s.name).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Easee, service: Account);
