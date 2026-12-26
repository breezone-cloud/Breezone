//! Haier, Candy and Hoover appliances through the account of the hOn application:
//!
//!   GET  /ciam/authorize?username&password&code_challenge   → a session
//!   POST /ciam/token {session_id, code_verifier}            → the access, again and again
//!   POST /unified-api/v1/view/appliance-list                → the appliances
//!   GET  /commands/v1/context, /commands/v1/retrieve        → what one does, what it takes
//!   POST /commands/v1/send                                  → a command
//!
//! hOn refuses the accounts that sign in too often, even with the right password: the session is
//! kept, and a refusal stops the attempts for a while.

mod appliance;
mod orders;
#[cfg(test)]
mod tests;

use appliance::Appliance;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{day_text, devices, form, need, states, text, unsupported, Maker, Shown};
use orders::Sent;
use sha2::{Digest, Sha256};
use std::cell::{Cell, RefCell};

const API: &str = "https://api-iot.he.services";
/// The key of the application, the same for everyone.
const KEY: &str = "GRCqFhC6Gk@ikWXm1RmnSmX1cm,MxY-configuration";
const APP: &str = "2.27.9";
const AGENT: &str = "Chrome/999.999.999.999";
const HON: Maker = Maker { kind: "hon", name: "hOn" };
const LIST_S: i64 = 12 * 3600;
/// An appliance that works is read more often than one that waits.
const BUSY_S: i64 = 60;
const IDLE_S: i64 = 180;
/// What was asked shows this long before it is read again.
const HOLD_S: i64 = 20;
/// After a refusal, no other attempt before this.
const PAUSE_S: i64 = 900;
/// Between two whole sign-ins, when the accesses taken again are refused.
const AGAIN_S: i64 = 1800;

fn random() -> Result<String> {
    let mut bytes = [0u8; 48];
    getrandom::fill(&mut bytes).map_err(|e| Error::Unreachable(e.to_string()))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn ends(token: &str) -> i64 {
    let claims = token.split('.').nth(1).and_then(|c| URL_SAFE_NO_PAD.decode(c.trim_end_matches('=')).ok());
    claims.and_then(|c| serde_json::from_slice::<Value>(&c).ok()).and_then(|c| c["exp"].as_i64()).unwrap_or_else(|| host::now() + 3600)
}

/// The access of a session: nothing when the session ended.
fn access(session: &str, verifier: &str) -> Result<Option<Value>> {
    let body = json!({"session_id": session, "code_verifier": verifier}).to_string();
    let a = HON.send("POST", &format!("{API}/ciam/token"), &[("x-api-key", KEY), ("User-Agent", AGENT), ("Content-Type", "application/json")], Some(&body))?;
    let v = a.json().unwrap_or(Value::Null);
    Ok(text(&v["tokens"], "id_token")
        .zip(text(&v["tokens"], "cognito_token"))
        .map(|(id, cognito)| json!({"access_token": id, "cognito": cognito, "expires_at": ends(&id), "session": session, "verifier": verifier, "wait": null})))
}

fn login(account: &Value) -> Result<Value> {
    let now = host::now();
    // At zero, the access was refused before its end: the session is worth nothing more.
    let refused = account["expires_at"].as_i64() == Some(0);
    if let (Some(session), Some(verifier), false) = (text(account, "session"), text(account, "verifier"), refused) {
        if let Some(kept) = access(&session, &verifier)? {
            return Ok(kept);
        }
    }
    if account["wait"].as_i64().is_some_and(|until| now < until) {
        return Err(Error::Invalid("hOn refused the last sign-in: another attempt in a few minutes".into()));
    }
    let (email, password) = (need(account, "email")?, need(account, "password")?);
    let verifier = random()?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let query = form(&[("username", &email), ("password", &password), ("code_challenge", &challenge)]);
    let a = HON.send("GET", &format!("{API}/ciam/authorize?{query}"), &[("x-api-key", KEY), ("User-Agent", AGENT)], None)?;
    let session = text(&a.json().unwrap_or(Value::Null), "session_id").filter(|_| a.status < 300);
    let kept = match &session {
        Some(s) => access(s, &verifier)?,
        None => None,
    };
    let Some(mut kept) = kept else {
        host::account_update(&json!({"wait": now + PAUSE_S}))?;
        return Err(HON.refused());
    };
    if refused {
        kept["wait"] = json!(now + AGAIN_S);
    }
    if text(account, "phone").is_none() {
        kept["phone"] = json!(random()?.to_lowercase().chars().filter(char::is_ascii_alphanumeric).take(16).collect::<String>());
    }
    Ok(kept)
}

fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let body = body.map(Value::to_string);
    HON.good(HON.call(login, |token| {
        let cognito = need(&host::account(HON.kind)?, "cognito")?;
        let headers = [("Content-Type", "application/json"), ("User-Agent", AGENT), ("cognito-token", cognito.as_str()), ("id-token", token)];
        let mut a = HON.send(method, &format!("{API}{path}"), &headers, body.as_deref())?;
        if a.status == 403 {
            a.status = 401;
        }
        Ok(a)
    })?)
}

fn phone() -> Result<String> {
    Ok(text(&host::account(HON.kind)?, "phone").unwrap_or_else(|| "breezone".into()))
}

fn appliances() -> Result<Vec<Appliance>> {
    // The access comes first: it names the telephone.
    HON.token(login)?;
    let v = call("POST", "/unified-api/v1/view/appliance-list", Some(&json!({"deviceId": phone()?})))?;
    let all = v["modules"]["applianceList"]["payload"]["appliances"].as_array().ok_or_else(|| HON.unexpected())?;
    Ok(all.iter().filter_map(Appliance::new).collect())
}

/// What an appliance takes.
fn able(a: &Appliance) -> Result<Value> {
    let v = &a.entry;
    let word = |key: &str| text(v, key).or_else(|| v[key].as_i64().map(|n| n.to_string()));
    let serial = text(v, "serialNumber").unwrap_or_default();
    let code = word("code").unwrap_or_else(|| serial.chars().take(if serial.chars().count() < 18 { 8 } else { 11 }).collect());
    let model = word("applianceModelId").unwrap_or_default();
    let (firmware, version, series) = (word("eepromId"), word("fwVersion"), word("series"));
    let mut fields = vec![("applianceType", a.kind.as_str()), ("applianceModelId", &model), ("macAddress", &a.mac), ("os", "android"), ("appVersion", APP), ("code", &code)];
    for (key, value) in [("firmwareId", &firmware), ("fwVersion", &version), ("series", &series)] {
        fields.extend(value.as_deref().map(|v| (key, v)));
    }
    let said = call("GET", &format!("/commands/v1/retrieve?{}", form(&fields)), None)?;
    Ok(said["payload"].clone())
}

/// `2026-10-14T08:00:00.000Z`
fn iso(at: i64) -> String {
    let s = at.rem_euclid(86_400);
    format!("{}T{:02}:{:02}:{:02}.000Z", day_text(at), s / 3600, s / 60 % 60, s % 60)
}

fn send(a: &Appliance, order: &Sent) -> Result<()> {
    let at = iso(host::now());
    let mut body = json!({
        "macAddress": a.mac,
        "timestamp": at,
        "commandName": order.command,
        "transactionId": format!("{}_{at}", a.mac),
        "applianceOptions": a.options(),
        "device": {"appVersion": APP, "mobileId": phone()?, "mobileOs": "android", "osVersion": 34, "deviceModel": "breezone"},
        "attributes": {"channel": "mobileApp", "origin": "standardProgram", "energyLabel": "0"},
        "ancillaryParameters": order.ancillary,
        "parameters": order.parameters,
        "applianceType": a.kind,
    });
    if order.command == "startProgram" {
        body["programName"] = json!(order.program.to_uppercase());
    }
    let v = call("POST", "/commands/v1/send", Some(&body))?;
    let code = &v["payload"]["resultCode"];
    if code.as_str() == Some("0") || code.as_i64() == Some(0) {
        Ok(())
    } else {
        Err(Error::Invalid(format!("{}: the appliance refuses this command", a.name)))
    }
}

pub struct Hon {
    all: RefCell<Vec<Appliance>>,
    listed_at: Cell<i64>,
}

impl Hon {
    fn refresh(&self) -> Result<()> {
        let now = host::now();
        let mut kept = self.all.borrow_mut();
        if kept.is_empty() || now - self.listed_at.get() >= LIST_S {
            let mut all = appliances()?;
            for a in &mut all {
                match kept.iter_mut().find(|k| k.id == a.id) {
                    Some(k) => a.keep(k),
                    None => a.learn(able(a)?),
                }
            }
            *kept = all;
            self.listed_at.set(now);
        }
        if kept.is_empty() {
            return Err(HON.empty());
        }
        for a in kept.iter_mut().filter(|a| now >= a.until) {
            let query = form(&[("macAddress", &a.mac), ("applianceType", &a.kind), ("category", "CYCLE")]);
            a.take(&call("GET", &format!("/commands/v1/context?{query}"), None)?["payload"]);
            a.until = now + if a.busy() { BUSY_S } else { IDLE_S };
        }
        Ok(())
    }

    fn shown(&self) -> Vec<Shown> {
        self.all.borrow().iter().flat_map(Appliance::shown).collect()
    }
}

impl Driver for Hon {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Hon { all: RefCell::default(), listed_at: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let identity = self.all.borrow().first().map(|a| format!("hon-{}", a.id));
        Ok(Described { model: "hOn".into(), firmware: None, identity, devices: devices(&self.shown()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(states(self.shown()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.all.borrow().is_empty() {
            self.refresh()?;
        }
        let refused = || unsupported(reference, trait_name, action);
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        let mut all = self.all.borrow_mut();
        let a = all.iter_mut().find(|a| a.id == id).ok_or_else(refused)?;
        if let Some(order) = a.order(part, action, params)?.ok_or_else(refused)? {
            send(a, &order)?;
            a.expect(&order);
            a.until = host::now() + HOLD_S;
        }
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
        host::account_update(&json!({"expires_at": null, "access_token": null, "cognito": null, "session": null, "verifier": null, "wait": null}))?;
        HON.tell(&appliances()?.into_iter().map(|a| a.name).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Hon, service: Account);
