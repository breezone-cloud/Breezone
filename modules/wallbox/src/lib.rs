//! Wallbox charging stations (Pulsar, Copper, Commander, Quasar), through the cloud of the
//! myWallbox application:
//!
//!   GET  user-api…/users/signin (Basic)             → the access, for a day
//!   GET  /v3/chargers/groups                        → the stations of the account
//!   GET  /chargers/status/{id}                      → what a station says
//!   PUT  /v2/charger/{id} {locked | maxChargingCurrent}
//!   POST /v3/chargers/{id}/remote-action {action}   → 1 resume, 2 pause
//!   PUT  /v4/chargers/{id}/eco-smart                → the solar charge

#[cfg(test)]
mod tests;

use base64::Engine;
use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{choice, devices, measure, need, number, round, select, shown, states, text, unsupported, wants, Maker, Shown, REFUSED_S};
use std::cell::{Cell, RefCell};

const USERS: &str = "https://user-api.wall-box.com";
const API: &str = "https://api.wall-box.com";
const WALLBOX: Maker = Maker { kind: "wallbox", name: "Wallbox" };
/// Wallbox answers « too many calls » below a minute.
const EVERY_S: i64 = 60;
const LIST_S: i64 = 3600;
const SOLAR: [&str; 3] = ["Arrêtée", "Solaire et réseau", "Solaire seulement"];

/// What a station does, by the number of Wallbox: status, words.
fn status(id: i64) -> (&'static str, &'static str) {
    match id {
        161 | 162 => ("available", "Prête"),
        0 | 163 => ("fault", "Hors ligne"),
        14 | 15 => ("fault", "En défaut"),
        164 | 180 | 181 => ("plugged", "En attente de la voiture"),
        165 | 209 => ("available", "Verrouillée"),
        166 => ("fault", "Mise à jour"),
        177 | 179 => ("plugged", "Départ programmé"),
        178 | 182 => ("plugged", "En pause"),
        183..=186 => ("plugged", "En attente de puissance"),
        187 | 188 => ("fault", "Compteur en défaut"),
        189 => ("plugged", "En attente de soleil"),
        193..=195 => ("charging", "En charge"),
        196 => ("charging", "En décharge"),
        210 => ("plugged", "Verrouillée, voiture branchée"),
        _ => ("plugged", "Inconnu"),
    }
}

fn login(account: &Value) -> Result<Value> {
    WALLBOX.held(account)?;
    let pair = format!("{}:{}", need(account, "email")?, need(account, "password")?);
    let basic = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(pair));
    let a = WALLBOX.send("GET", &format!("{USERS}/users/signin"), &[("Authorization", &basic), ("Partner", "wallbox"), ("Accept", "application/json")], None)?;
    let v = a.json().unwrap_or(Value::Null);
    let got = &v["data"]["attributes"];
    let access = text(got, "token").filter(|_| a.status == 200).ok_or_else(|| WALLBOX.hold(WALLBOX.refused(), REFUSED_S))?;
    // A time in milliseconds, whatever its name says.
    Ok(json!({"access_token": access, "expires_at": got["ttl"].as_i64().map_or(host::now() + 3600, |t| t / 1000)}))
}

fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let body = body.map(Value::to_string);
    let answer = WALLBOX.call(login, |token| {
        let bearer = format!("Bearer {token}");
        WALLBOX.send(
            method,
            &format!("{API}{path}"),
            &[("Authorization", &bearer), ("Accept", "application/json"), ("Content-Type", "application/json;charset=UTF-8")],
            body.as_deref(),
        )
    })?;
    if answer.0 == 403 && method != "GET" {
        return Err(Error::Invalid("Wallbox: this account may not command the station, only its administrator".into()));
    }
    WALLBOX.good(answer)
}

fn list() -> Result<Vec<(i64, String)>> {
    let v = call("GET", "/v3/chargers/groups", None)?;
    let groups = v["result"]["groups"].as_array().ok_or_else(|| WALLBOX.unexpected())?;
    let all = groups.iter().flat_map(|g| g["chargers"].as_array().into_iter().flatten());
    Ok(all.filter_map(|c| Some((c["id"].as_i64()?, text(c, "name").unwrap_or_else(|| "Wallbox".into())))).collect())
}

/// What a station shows, from its status.
fn station(id: i64, fallback: &str, v: &Value) -> Vec<Shown> {
    let c = &v["config_data"];
    let title = text(v, "name").unwrap_or_else(|| fallback.to_string());
    let name = |label: &str| format!("{title} – {label}");
    let code = v["status_id"].as_i64().unwrap_or(0);
    let (what, words) = status(code);
    let locked = c["locked"].as_i64() == Some(1) || c["locked"] == true;
    let most = [&v["max_available_power"], &c["max_available_current"]].into_iter().find_map(number).filter(|m| (6.0..=32.0).contains(m)).unwrap_or(32.0);
    let kilowatts = number(&v["charging_power"]).unwrap_or(0.0);
    let session = number(&v["added_energy"]).unwrap_or(0.0).max(0.0);
    let mut out = vec![
        shown(
            id.to_string(),
            "ev.charger",
            "ev.charger@1",
            title.clone(),
            json!({
                "status": what,
                "vehicle": (what != "fault").then_some(what != "available"),
                "paused": matches!(code, 178 | 182),
                "locked": locked,
                "session_energy": round(session, 3),
                "session_secs": number(&v["charging_time"]).unwrap_or(0.0).max(0.0) as i64,
                "limit": number(&c["max_charging_current"]).map(|l| l.round() as i64),
                "limit_min": 6,
                "limit_max": most.round() as i64,
            }),
        ),
        shown(format!("{id}/power"), "energy", "energy.power@1", name("puissance"), json!({"power": round(kilowatts * 1000.0, 0)})),
    ];
    let mut state = measure(format!("{id}/state"), name("état"), 0.0, "");
    state.state = cloud_account::state(json!({"text": words}));
    out.push(state);
    if let Some(soc) = number(&v["state_of_charge"]).filter(|s| *s > 0.0) {
        out.push(shown(format!("{id}/car"), "battery", "energy.battery@1", name("batterie de la voiture"), json!({"soc": soc.clamp(0.0, 100.0).round() as i64})));
    }
    if let Some(green) = number(&v["added_green_energy"]) {
        out.push(measure(format!("{id}/green"), name("énergie solaire de la session"), round(green, 3), "kWh"));
    }
    let eco = &c["ecosmart"];
    if let Some(mode) = eco["mode"].as_i64() {
        let at = if eco["enabled"] == true || eco["enabled"].as_i64() == Some(1) { (mode + 1).clamp(1, 2) as usize } else { 0 };
        out.push(select(format!("{id}/solar"), name("charge solaire"), SOLAR[at], &SOLAR));
    }
    out
}

pub struct Wallbox {
    /// Number, name, what it said.
    stations: RefCell<Vec<(i64, String, Value)>>,
    listed_at: Cell<i64>,
    read_at: Cell<i64>,
}

impl Wallbox {
    fn refresh(&self) -> Result<()> {
        let now = host::now();
        if self.stations.borrow().is_empty() || now - self.listed_at.get() > LIST_S {
            let all = list()?;
            if all.is_empty() {
                return Err(WALLBOX.empty());
            }
            *self.stations.borrow_mut() = all.into_iter().map(|(id, name)| (id, name, Value::Null)).collect();
            self.listed_at.set(now);
            self.read_at.set(0);
        }
        if now - self.read_at.get() >= EVERY_S {
            for (id, _, v) in self.stations.borrow_mut().iter_mut() {
                *v = call("GET", &format!("/chargers/status/{id}"), None)?;
            }
            self.read_at.set(now);
        }
        Ok(())
    }

    fn shown(&self) -> Vec<Shown> {
        self.stations.borrow().iter().flat_map(|(id, name, v)| station(*id, name, v)).collect()
    }
}

impl Driver for Wallbox {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Wallbox { stations: RefCell::default(), listed_at: Cell::default(), read_at: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let identity = self.stations.borrow().first().map(|(id, ..)| format!("wallbox-{id}"));
        Ok(Described { model: "Wallbox".into(), firmware: None, identity, devices: devices(&self.shown()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(states(self.shown()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.stations.borrow().is_empty() {
            self.refresh()?;
        }
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        let known = self.stations.borrow().iter().any(|(i, ..)| i.to_string() == id);
        if !known {
            return Err(unsupported(reference, trait_name, action));
        }
        let limit = params.get("limit").and_then(Value::as_i64);
        let put = |body: Value| call("PUT", &format!("/v2/charger/{id}"), Some(&body)).map(|_| ());
        let remote = |what: i64| call("POST", &format!("/v3/chargers/{id}/remote-action"), Some(&json!({"action": what}))).map(|_| ());
        match (part, trait_name, action) {
            ("", "ev.charger", "set_limit") => put(json!({"maxChargingCurrent": limit.ok_or_else(|| Error::Invalid("`limit` is required".into()))?.clamp(6, 32)}))?,
            ("", "ev.charger", "start") => {
                if params.contains_key("energy") {
                    return Err(Error::Unsupported("Wallbox does not stop at an energy".into()));
                }
                if let Some(l) = limit {
                    put(json!({"maxChargingCurrent": l.clamp(6, 32)}))?;
                }
                remote(1)?;
            }
            ("", "ev.charger", "stop") => remote(2)?,
            ("", "ev.charger", "lock") => {
                let locked = params.get("locked").and_then(Value::as_bool).map_or_else(|| wants(params), Ok)?;
                put(json!({"locked": i64::from(locked)}))?;
            }
            ("solar", "generic.select", "set") => {
                let at = choice(params, &SOLAR)?;
                let set = json!({"enabled": i64::from(at > 0), "mode": at.saturating_sub(1)});
                call("PUT", &format!("/v4/chargers/{id}/eco-smart"), Some(&json!({"data": {"attributes": set, "type": "eco_smart"}})))?;
            }
            _ => return Err(unsupported(reference, trait_name, action)),
        }
        // The station takes some seconds to tell it.
        self.read_at.set(host::now() - EVERY_S + 5);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        let private = ["user_id", "user_name", "serial_number", "uid", "name"];
        let all: Vec<Value> = self
            .stations
            .borrow()
            .iter()
            .map(|(.., v)| {
                let mut v = v.clone();
                for k in private {
                    v.as_object_mut().map(|o| o.remove(k));
                    v["config_data"].as_object_mut().map(|o| o.remove(k));
                }
                v
            })
            .collect();
        Ok(json!({"stations": all}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        WALLBOX.restart()?;
        WALLBOX.tell(&list()?.into_iter().map(|(_, n)| n).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Wallbox, service: Account);
