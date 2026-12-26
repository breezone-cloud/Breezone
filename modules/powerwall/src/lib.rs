//! Tesla Powerwall 2 and Powerwall+ through their Gateway, on the local network (`https`, a
//! certificate of its own).
//!
//!   POST /api/login/Basic {username: "customer", email, password} → a session by cookies
//!   GET  /api/meters/aggregates          → grid (`site`), battery, home (`load`), solar: W and Wh
//!   GET  /api/system_status/soe          → the charge; /api/system_status → the capacity
//!   GET  /api/system_status/grid_status  → whether the grid is there
//!
//! The Powerwall 3 has no such interface: it goes through the module `tesla`.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, State, Value};
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 10_000;
/// Below, the battery is at rest.
const IDLE_W: f64 = 50.0;
const REFUSED: &str = "the Powerwall refuses the password";

pub struct Powerwall {
    base: String,
    password: String,
    cookies: RefCell<Option<String>>,
    /// It only changes with the hardware.
    capacity: RefCell<Option<f64>>,
}

fn state(pairs: &[(&str, Value)]) -> State {
    pairs.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.to_string(), v.clone())).collect()
}

/// The app of Tesla keeps 5 % aside, and shows the rest from 0 to 100.
fn shown(raw: f64) -> i64 {
    ((raw - 5.0) / 0.95).round().clamp(0.0, 100.0) as i64
}

impl Powerwall {
    fn login(&self) -> Result<String> {
        let body = json!({"username": "customer", "email": "", "password": self.password, "force_sm_off": false}).to_string();
        let a = host::request_insecure("POST", &format!("{}/api/login/Basic", self.base), &[("Content-Type", "application/json")], Some(body.as_bytes()), TIMEOUT_MS)?;
        match a.status {
            200..=299 => Ok(home_box::cookies(&a)),
            401 | 403 => Err(Error::Invalid(REFUSED.into())),
            429 => Err(Error::Unreachable("the Powerwall has seen too many sign-ins: trying again later".into())),
            s => Err(Error::Unreachable(format!("Powerwall: HTTP {s}"))),
        }
    }

    fn get(&self, path: &str) -> Result<Value> {
        let kept = self.cookies.borrow().clone();
        for known in [kept, None] {
            let fresh = known.is_none();
            let cookies = match known {
                Some(c) => c,
                None => self.login()?,
            };
            let a = host::request_insecure("GET", &format!("{}/api/{path}", self.base), &[("Cookie", &cookies)], None, TIMEOUT_MS)?;
            match a.status {
                200..=299 => {
                    *self.cookies.borrow_mut() = Some(cookies);
                    return a.json();
                }
                // The session has ended.
                401 | 403 if !fresh => *self.cookies.borrow_mut() = None,
                401 | 403 => break,
                s => return Err(Error::Unreachable(format!("Powerwall: HTTP {s}"))),
            }
        }
        Err(Error::Invalid(REFUSED.into()))
    }

    fn capacity(&self) -> Option<f64> {
        if self.capacity.borrow().is_none() {
            // Not told by every version: the rest does without.
            *self.capacity.borrow_mut() = Some(self.get("system_status").ok().and_then(|v| v["nominal_full_pack_energy"].as_f64()).unwrap_or(0.0));
        }
        self.capacity.borrow().filter(|c| *c > 0.0).map(|wh| (wh / 100.0).round() / 10.0)
    }
}

/// Whether there are panels: the meter is told without them too, always at zero.
fn has_solar(meters: &Value) -> bool {
    let of = |k: &str| meters["solar"][k].as_f64().unwrap_or(0.0).abs();
    of("energy_exported") > 0.0 || of("instant_power") > 0.0
}

impl Driver for Powerwall {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host = home_box::address(&config, None)?;
        let password = secret.and_then(|s| s["password"].as_str().map(str::to_string)).filter(|p| !p.is_empty()).ok_or_else(|| Error::Invalid(REFUSED.into()))?;
        Ok(Powerwall { base: format!("https://{host}"), password, cookies: RefCell::default(), capacity: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        const POWER: &str = "energy.power@1";
        let meters = self.get("meters/aggregates")?;
        let status = self.get("status").unwrap_or(Value::Null);
        let mut devices = vec![
            device("battery", "energy.battery", &["energy.battery@1", POWER], "Powerwall"),
            device("grid", "energy.meter", &[POWER, "energy.meter@1"], "Compteur du réseau"),
            device("home", "energy.power", &[POWER], "Consommation de la maison"),
            device("on_grid", "sensor", &["generic.sensor@1"], "Réseau électrique présent"),
        ];
        if has_solar(&meters) {
            devices.push(device("solar", "energy.power", &[POWER], "Production solaire"));
        }
        let word = |k: &str| status[k].as_str().map(str::to_string);
        Ok(Described { model: "Tesla Powerwall".into(), firmware: word("version"), identity: word("din"), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let m = self.get("meters/aggregates")?;
        let of = |meter: &str, k: &str| m[meter][k].as_f64();
        let watts = |meter: &str| of(meter, "instant_power").map(f64::round);
        let kwh = |meter: &str, k: &str| of(meter, k).map(|wh| (wh / 10.0).round() / 100.0);
        let mut out = vec![];
        if let Some(p) = watts("site") {
            let s = state(&[("power", json!(p)), ("energy_in", json!(kwh("site", "energy_imported"))), ("energy_out", json!(kwh("site", "energy_exported")))]);
            if s.contains_key("energy_in") {
                out.push(("grid".to_string(), s));
            }
        }
        if let Some(p) = watts("load") {
            out.push(("home".into(), state(&[("power", json!(p))])));
        }
        if let Some(p) = watts("solar").filter(|_| has_solar(&m)) {
            out.push(("solar".into(), state(&[("power", json!(p.max(0.0)))])));
        }
        if let Some(soc) = self.get("system_status/soe")?["percentage"].as_f64() {
            // Tesla counts what the battery gives; Breezone, what it takes.
            let p = -watts("battery").unwrap_or(0.0);
            let status = if p > IDLE_W {
                "charging"
            } else if p < -IDLE_W {
                "discharging"
            } else {
                "idle"
            };
            out.push(("battery".into(), state(&[("soc", json!(shown(soc))), ("status", json!(status)), ("power", json!(p + 0.0)), ("capacity", json!(self.capacity()))])));
        }
        if let Some(word) = self.get("system_status/grid_status").ok().and_then(|v| v["grid_status"].as_str().map(str::to_string)) {
            let there = matches!(word.as_str(), "SystemGridConnected" | "SystemTransitionToGrid");
            out.push(("on_grid".into(), state(&[("code", json!(if there { "yes" } else { "no" }))])));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn probe(host: &str) -> Option<String> {
        // Asked without a session, a Gateway says it wants one.
        let a = host::request_insecure("GET", &format!("https://{host}/api/meters/aggregates"), &[], None, 2000).ok()?;
        let said = String::from_utf8_lossy(&a.body).to_lowercase();
        ((a.status == 401 || a.status == 403) && said.contains("access denied") || a.status == 200 && said.contains("instant_power")).then(|| "Tesla Powerwall".into())
    }
}

module!(Powerwall);

#[cfg(test)]
mod tests;
