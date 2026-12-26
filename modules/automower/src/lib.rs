//! Husqvarna Automower mowers, through Husqvarna's open API (Automower Connect):
//!
//!   POST api.authentication.husqvarnagroup.dev/v1/oauth2/token   client_credentials
//!   GET  api.amc.husqvarna.dev/v1/mowers                          → all of every mower
//!   POST /mowers/{id}/actions, /settings, /errors/confirm         → commands
//!   wss://ws.openapi.husqvarna.dev/v1                             → what changes, at once
//!
//! The user makes an application on Husqvarna's site: its key and its secret are the account.
//! 10 000 calls a month: the stream says what changes, all is read again now and then.

mod errors;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{asked, devices, flag, form, measure, need, number, number_of, shown, states, switch, text, unsupported, wants, Maker, Shown};
use std::cell::RefCell;

const AUTH: &str = "https://api.authentication.husqvarnagroup.dev/v1/oauth2/token";
const API: &str = "https://api.amc.husqvarna.dev/v1";
const STREAM: &str = "wss://ws.openapi.husqvarna.dev/v1";
const HUSQVARNA: Maker = Maker { kind: "automower", name: "Husqvarna" };
/// All is read again this often: 4 300 calls a month.
const AGAIN_S: i64 = 600;
/// Husqvarna closes a stream after two hours.
const STREAM_S: i64 = 110 * 60;
const REOPEN_S: i64 = 120;
const HOUR: f64 = 60.0;

fn login(account: &Value) -> Result<Value> {
    let body = form(&[("grant_type", "client_credentials"), ("client_id", &need(account, "client_id")?), ("client_secret", &need(account, "client_secret")?)]);
    let a = HUSQVARNA.send("POST", AUTH, &[("Content-Type", "application/x-www-form-urlencoded"), ("Accept", "application/json")], Some(&body))?;
    let v = a.json().unwrap_or(Value::Null);
    let access = text(&v, "access_token").filter(|_| a.status < 300).ok_or_else(|| Error::Invalid("Husqvarna refuses the key or the secret of the application".into()))?;
    if text(&v, "scope").is_some_and(|s| !s.split(' ').any(|s| s == "amc:api")) {
        return Err(no_api());
    }
    Ok(json!({"access_token": access, "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(3600)}))
}

fn no_api() -> Error {
    Error::Invalid("the Husqvarna application lacks the Automower Connect API: add it on developer.husqvarnagroup.cloud".into())
}

fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let body = body.map(Value::to_string);
    let key = need(&host::account(HUSQVARNA.kind)?, "client_id")?;
    let (status, v) = HUSQVARNA.call(login, |token| {
        let bearer = format!("Bearer {token}");
        let headers = [
            ("Authorization", bearer.as_str()),
            ("Authorization-Provider", "husqvarna"),
            ("X-Api-Key", &key),
            ("Accept", "application/vnd.api+json"),
            ("Content-Type", "application/vnd.api+json"),
        ];
        HUSQVARNA.send(method, &format!("{API}{path}"), &headers, body.as_deref())
    })?;
    match status {
        403 => Err(no_api()),
        400..=499 => Err(match text(&v["errors"][0], "detail").or_else(|| text(&v["errors"][0], "title")) {
            Some(said) => Error::Invalid(format!("Husqvarna: {said}")),
            None => Error::Unreachable(format!("Husqvarna: HTTP {status}")),
        }),
        _ => Ok(v),
    }
}

/// What a mower does, as told.
fn doing(state: &str, activity: &str) -> &'static str {
    match (state, activity) {
        ("ERROR" | "FATAL_ERROR" | "ERROR_AT_POWER_UP", _) => "En erreur",
        ("PAUSED", _) => "En pause",
        ("OFF" | "STOPPED", _) => "Arrêtée",
        ("WAIT_UPDATING" | "WAIT_POWER_UP", _) => "Démarre",
        (_, "MOWING") => "Tond",
        (_, "GOING_HOME") => "Rentre à sa station",
        (_, "LEAVING") => "Quitte sa station",
        (_, "CHARGING") => "En charge",
        (_, "PARKED_IN_CS") => "À sa station",
        (_, "STOPPED_IN_GARDEN") => "Arrêtée dans le jardin",
        _ => "—",
    }
}

/// Merges what the stream says into what is known.
fn merge(into: &mut Value, from: &Value) {
    match (into, from) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                merge(a.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (a, b) => *a = b.clone(),
    }
}

/// How long it mows when it is started, as chosen by the user.
fn minutes(id: &str) -> f64 {
    host::store_get(&format!("minutes/{id}")).and_then(|b| String::from_utf8(b).ok()?.parse().ok()).unwrap_or(HOUR)
}

#[derive(Default)]
struct Garden {
    /// By id, their attributes.
    mowers: Vec<(String, Value)>,
    read_at: i64,
    stream: Option<u32>,
    opened_at: i64,
}

fn mowers() -> Result<Vec<(String, Value)>> {
    let v = call("GET", "/mowers", None)?;
    let all = v["data"].as_array().ok_or_else(|| HUSQVARNA.unexpected())?;
    // « 0-0 » stands for a mower that was removed.
    let good = |id: &String| id != "0-0" && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    Ok(all.iter().filter(|m| m["attributes"].is_object()).filter_map(|m| Some((text(m, "id").filter(good)?, m["attributes"].clone()))).collect())
}

fn name_of(a: &Value) -> String {
    text(&a["system"], "name").or_else(|| text(&a["system"], "model")).unwrap_or_else(|| "Automower".into())
}

impl Garden {
    fn refresh(&mut self) -> Result<()> {
        let now = host::now();
        if self.mowers.is_empty() || now - self.read_at >= AGAIN_S {
            match mowers() {
                Ok(all) => {
                    self.mowers = all;
                    self.read_at = now;
                }
                Err(Error::Unreachable(why)) if !self.mowers.is_empty() => {
                    host::log("info", &why);
                    self.read_at = now - AGAIN_S + REOPEN_S;
                }
                Err(e) => return Err(e),
            }
            if self.mowers.is_empty() {
                return Err(HUSQVARNA.empty());
            }
        }
        let age = now - self.opened_at;
        // An empty message keeps the stream, and tells whether it is still there.
        let alive = self.stream.is_some_and(|s| host::send(s, b"").is_ok());
        if (alive && age >= STREAM_S) || (!alive && age >= REOPEN_S) {
            self.close();
            self.opened_at = now;
            let bearer = format!("Bearer {}", HUSQVARNA.token(login)?);
            match host::subscribe_with(STREAM, &[("Authorization", &bearer)], false) {
                Ok(s) => self.stream = Some(s),
                Err(e) => host::log("info", &format!("the stream of Husqvarna: {e:?}")),
            }
        }
        Ok(())
    }

    fn close(&mut self) {
        if let Some(s) = self.stream.take() {
            host::unsubscribe(s);
        }
    }

    fn hear(&mut self, v: &Value) -> bool {
        let Some((_, a)) = self.mowers.iter_mut().find(|(id, _)| v["id"].as_str() == Some(id)) else { return false };
        let said = &v["attributes"];
        match v["type"].as_str().unwrap_or_default() {
            "mower-event-v2" | "battery-event-v2" | "planner-event-v2" => {
                merge(a, said);
                merge(a, &json!({"metadata": {"connected": true}}));
            }
            "cuttingHeight-event-v2" => {
                let Some(h) = number(&said["cuttingHeight"]["height"]).or_else(|| number(&said["cuttingHeight"])) else { return false };
                merge(a, &json!({"settings": {"cuttingHeight": h as i64}}));
            }
            _ => return false,
        }
        true
    }

    fn shown(&self) -> Vec<Shown> {
        self.mowers.iter().flat_map(|(id, a)| shown_of(id, a)).collect()
    }
}

fn shown_of(id: &str, a: &Value) -> Vec<Shown> {
    let title = name_of(a);
    let name = |label: &str| format!("{title} – {label}");
    let m = &a["mower"];
    let word = |k: &str| m[k].as_str().unwrap_or_default();
    let connected = a["metadata"]["connected"].as_bool() != Some(false);
    let (state, activity) = (word("state"), word("activity"));
    let button = |key: &str, label: &str| shown(format!("{id}/{key}"), "generic.button", "generic.button@1", name(label), json!({}));
    let said = if connected { doing(state, activity) } else { "Hors ligne" };
    let mut out = vec![
        switch(id, title.clone(), connected && matches!(activity, "MOWING" | "LEAVING" | "GOING_HOME") && said != "En erreur"),
        shown(format!("{id}/activity"), "sensor", "generic.sensor@1", name("activité"), json!({"text": said})),
        number_of(format!("{id}/minutes"), name("durée de tonte"), minutes(id), (15.0, 720.0, 15.0), "min"),
        button("schedule", "reprendre le programme"),
        button("park", "rentrer et y rester"),
        button("pause", "pause"),
    ];
    if let Some(b) = number(&a["battery"]["batteryPercent"]) {
        out.push(measure(format!("{id}/battery"), name("batterie"), b, "%"));
    }
    let code = m["errorCode"].as_i64().unwrap_or(0);
    let trouble = code != 0 && (state.contains("ERROR") || activity == "STOPPED_IN_GARDEN");
    let mut problem = flag(format!("{id}/problem"), name("problème"), trouble);
    if trouble {
        problem.state.insert("text".into(), json!(errors::error(code)));
    }
    out.push(problem);
    if a["capabilities"]["canConfirmError"].as_bool() == Some(true) {
        out.push(button("confirm", "confirmer l'erreur"));
    }
    if let Some(h) = number(&a["settings"]["cuttingHeight"]).filter(|h| (1.0..=9.0).contains(h)) {
        out.push(number_of(format!("{id}/height"), name("hauteur de coupe"), h, (1.0, 9.0, 1.0), ""));
    }
    // The clock of the mower, written as a number of milliseconds: it is read as it is.
    if let Some(at) = a["planner"]["nextStartTimestamp"].as_i64().filter(|t| *t > 0).map(|t| t / 1000) {
        let (_, month, day) = cloud_account::date(at.div_euclid(86_400));
        let secs = at.rem_euclid(86_400);
        let when = format!("{day:02}/{month:02} {:02}:{:02}", secs / 3600, secs % 3600 / 60);
        out.push(shown(format!("{id}/next"), "sensor", "generic.sensor@1", name("prochain départ"), json!({"text": when})));
    }
    if let Some(s) = number(&a["statistics"]["totalCuttingTime"]) {
        out.push(measure(format!("{id}/hours"), name("heures de tonte"), (s / 3600.0).round(), "h"));
    }
    out
}

pub struct Automower {
    garden: RefCell<Garden>,
}

impl Driver for Automower {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Automower { garden: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let mut g = self.garden.borrow_mut();
        g.refresh()?;
        let (id, first) = &g.mowers[0];
        let model = text(&first["system"], "model").unwrap_or_else(|| "Husqvarna Automower".into());
        Ok(Described { model, firmware: None, identity: Some(format!("automower-{id}")), devices: devices(&g.shown()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut g = self.garden.borrow_mut();
        g.refresh()?;
        Ok(states(g.shown()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let mut g = self.garden.borrow_mut();
        if g.mowers.is_empty() {
            g.refresh()?;
        }
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        let (_, a) = g.mowers.iter_mut().find(|(i, _)| i == id).ok_or_else(|| unsupported(reference, trait_name, action))?;
        let send = |kind: &str, attributes: Value| {
            let data = if attributes.is_null() { json!({"type": kind}) } else { json!({"type": kind, "attributes": attributes}) };
            call("POST", &format!("/mowers/{id}/actions"), Some(&json!({"data": data}))).map(|_| ())
        };
        // What it leads to, until the mower tells it.
        let mut then = |activity: &str| merge(a, &json!({"mower": {"activity": activity, "state": "IN_OPERATION"}}));
        match (part, action) {
            ("", "set") if wants(params)? => {
                send("Start", json!({"duration": minutes(id) as i64}))?;
                then("LEAVING");
            }
            ("", "set") => {
                send("ParkUntilNextSchedule", Value::Null)?;
                then("PARKED_IN_CS");
            }
            ("minutes", "set") => host::store_set(&format!("minutes/{id}"), Some(asked(params, "value", 15.0, 720.0, 15.0)?.to_string().as_bytes())),
            ("schedule", "press") => send("ResumeSchedule", Value::Null)?,
            ("park", "press") => {
                send("ParkUntilFurtherNotice", Value::Null)?;
                then("PARKED_IN_CS");
            }
            ("pause", "press") => {
                send("Pause", Value::Null)?;
                merge(a, &json!({"mower": {"state": "PAUSED"}}));
            }
            ("confirm", "press") => call("POST", &format!("/mowers/{id}/errors/confirm"), None).map(|_| ())?,
            ("height", "set") => {
                let h = asked(params, "value", 1.0, 9.0, 1.0)? as i64;
                call("POST", &format!("/mowers/{id}/settings"), Some(&json!({"data": {"type": "settings", "attributes": {"cuttingHeight": h}}})))?;
                merge(a, &json!({"settings": {"cuttingHeight": h}}));
            }
            _ => return Err(unsupported(reference, trait_name, action)),
        }
        drop(g);
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let mut g = self.garden.borrow_mut();
        let v: Value = serde_json::from_slice(data).unwrap_or(Value::Null);
        let changed = g.stream == Some(subscription) && g.hear(&v);
        drop(g);
        if changed {
            host::changed();
        }
        Ok(())
    }

    fn close(&self) {
        self.garden.borrow_mut().close();
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        HUSQVARNA.restart()?;
        HUSQVARNA.tell(&mowers()?.iter().map(|(_, a)| name_of(a)).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Automower, service: Account);
