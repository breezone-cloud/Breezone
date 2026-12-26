//! Electrolux, AEG and Zanussi connected appliances, through Electrolux's open API:
//!
//!   POST /api/v1/token/refresh {refreshToken}        → the access; the refresh token changes too
//!   GET  /api/v1/appliances                          → the appliances
//!   GET  /api/v1/appliances/{id}/info, /state        → what one can do, what it does
//!   PUT  /api/v1/appliances/{id}/command             → a command
//!
//! 5 000 calls a day: each appliance is read as often as that allows.

mod appliance;
#[cfg(test)]
mod tests;

use appliance::Appliance;
use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{devices, encode, need, states, text, unsupported, Maker, Shown};
use std::cell::{Cell, RefCell};

const API: &str = "https://api.developer.electrolux.one/api/v1";
const ELECTROLUX: Maker = Maker { kind: "electrolux", name: "Electrolux" };
const LIST_S: i64 = 12 * 3600;
/// The calls of a day kept for the readings.
const CALLS: i64 = 4_000;
/// What was asked shows this long before it is read again.
const HOLD_S: i64 = 20;

fn login(account: &Value) -> Result<Value> {
    let (key, typed) = (need(account, "api_key")?, need(account, "token")?);
    // The token typed serves once: the next one came with the access.
    let refresh = text(account, "refresh_token").filter(|_| account["typed"].as_str() == Some(&typed)).unwrap_or_else(|| typed.clone());
    let body = json!({"refreshToken": refresh}).to_string();
    let a = ELECTROLUX.send("POST", &format!("{API}/token/refresh"), &[("x-api-key", &key), ("Accept", "application/json"), ("Content-Type", "application/json")], Some(&body))?;
    let v = a.json().unwrap_or(Value::Null);
    let access = text(&v, "accessToken").filter(|_| a.status < 300);
    let access = access.ok_or_else(|| Error::Invalid("Electrolux refuses the key or the token: make new ones on developer.electrolux.one".into()))?;
    let ends = host::now() + v["expiresIn"].as_i64().unwrap_or(12 * 3600);
    Ok(json!({"access_token": access, "expires_at": ends, "refresh_token": text(&v, "refreshToken").unwrap_or(refresh), "typed": typed}))
}

fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let key = need(&host::account(ELECTROLUX.kind)?, "api_key")?;
    let body = body.map(Value::to_string);
    let (status, v) = ELECTROLUX.call(login, |token| {
        let bearer = format!("Bearer {token}");
        ELECTROLUX.send(
            method,
            &format!("{API}{path}"),
            &[("Authorization", &bearer), ("x-api-key", &key), ("Accept", "application/json"), ("Content-Type", "application/json")],
            body.as_deref(),
        )
    })?;
    match (status, ["message", "detail", "error"].iter().find_map(|k| text(&v, k))) {
        (400..=499, Some(said)) if status != 403 => Err(Error::Invalid(format!("Electrolux: {said}"))),
        _ => ELECTROLUX.good((status, v)),
    }
}

/// The appliances, with what each can do.
fn appliances() -> Result<Vec<Appliance>> {
    let v = call("GET", "/appliances", None)?;
    let all = v.as_array().ok_or_else(|| ELECTROLUX.unexpected())?;
    let mut out = vec![];
    for a in all {
        let Some(id) = text(a, "applianceId") else { continue };
        let info = call("GET", &format!("/appliances/{}/info", encode(&id)), None)?;
        out.push(Appliance::new(id, a, &info));
    }
    Ok(out)
}

pub struct Electrolux {
    all: RefCell<Vec<Appliance>>,
    listed_at: Cell<i64>,
}

impl Electrolux {
    fn refresh(&self) -> Result<()> {
        let now = host::now();
        let mut kept = self.all.borrow_mut();
        if kept.is_empty() || now - self.listed_at.get() >= LIST_S {
            *kept = appliances()?;
            self.listed_at.set(now);
        }
        if kept.is_empty() {
            return Err(ELECTROLUX.empty());
        }
        let pace = (86_400 * kept.len() as i64 / CALLS).max(50);
        for a in kept.iter_mut().filter(|a| now >= a.until) {
            let v = call("GET", &format!("/appliances/{}/state", encode(&a.id)), None)?;
            a.take(&v);
            a.until = now + pace;
        }
        Ok(())
    }

    fn shown(&self) -> Vec<Shown> {
        self.all.borrow().iter().flat_map(Appliance::shown).collect()
    }
}

impl Driver for Electrolux {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Electrolux { all: RefCell::default(), listed_at: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let identity = self.all.borrow().first().map(|a| format!("electrolux-{}", a.id));
        Ok(Described { model: "Electrolux".into(), firmware: None, identity, devices: devices(&self.shown()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(states(self.shown()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.all.borrow().is_empty() {
            self.refresh()?;
        }
        let mut all = self.all.borrow_mut();
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        let a = all.iter_mut().find(|a| a.id == id).ok_or_else(|| unsupported(reference, trait_name, action))?;
        for (path, value) in a.order(part, action, params)?.ok_or_else(|| unsupported(reference, trait_name, action))? {
            let mut body = path.rsplit('/').fold(value.clone(), |v, key| {
                let mut o = breezone_module_sdk::Map::new();
                o.insert(key.to_string(), v);
                Value::Object(o)
            });
            // The newer air conditioners take a list.
            if a.id.starts_with("1:") {
                body = json!({"commands": [body]});
            }
            call("PUT", &format!("/appliances/{}/command", encode(&a.id)), Some(&body))?;
            a.expect(&path, &value);
        }
        a.until = host::now() + HOLD_S;
        drop(all);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        Ok(json!({"appliances": self.all.borrow().iter().map(Appliance::diagnostic).collect::<Vec<_>>()}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        ELECTROLUX.expire()?;
        ELECTROLUX.tell(&appliances()?.into_iter().map(|a| a.name).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Electrolux, service: Account);
