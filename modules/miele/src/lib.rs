//! Miele: washing machines, dryers, dishwashers, ovens, hobs, hoods, fridges, coffee machines and
//! robots, through the official « 3rd Party API » of Miele.
//!
//! The account is an app of the user on developer.miele.com (free): its client id and secret, and
//! the code of one authorisation in the browser, traded here for a refresh token; Breezone then
//! renews the access itself (`host::access_token`).
//!
//!   GET /v1/devices?language=en          → {serial: {ident, state}}, every appliance at once
//!   GET /v1/devices/{serial}/actions     → what it takes now, with the bounds of its temperatures
//!   PUT /v1/devices/{serial}/actions     {powerOn, powerOff, light, processAction, targetTemperature, programId}

mod appliance;

use appliance::{Appliance, Family};
use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use std::cell::RefCell;

const API: &str = "https://api.mcs3.miele.com/v1";
const LOGIN: &str = "https://api.mcs3.miele.com/thirdparty/login";
const TOKEN_URL: &str = "https://api.mcs3.miele.com/thirdparty/token";
/// Where the authorisation goes back: the page does not need to exist, its address gives the code.
const REDIRECT: &str = "https://localhost/breezone";

fn url_encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn authorize_url(client_id: &str) -> String {
    format!("{LOGIN}?client_id={}&response_type=code&redirect_uri={}&state=breezone", url_encode(client_id), url_encode(REDIRECT))
}

/// The code of an authorisation: itself, or taken from the address the browser was sent to.
fn code_of(text: &str) -> Option<String> {
    let t = text.trim();
    let code = t.split_once("code=").map_or(t, |(_, rest)| rest.split('&').next().unwrap_or_default());
    (!code.is_empty() && !code.contains([' ', '/'])).then(|| code.replace("%3D", "=").replace("%2F", "/").replace("%2B", "+"))
}

fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let auth = format!("Bearer {}", host::access_token()?);
    let text = body.map(Value::to_string);
    let headers = [("Authorization", auth.as_str()), ("Accept", "application/json"), ("Content-Type", "application/json")];
    let a = host::request(method, &format!("{API}{path}"), &headers, text.as_deref().map(str::as_bytes), 20_000)?;
    match a.status {
        200..=299 => Ok(a.json().unwrap_or(Value::Null)),
        401 => Err(Error::Invalid("Miele refuse l'accès : connectez à nouveau le compte".into())),
        400 if method == "PUT" => {
            Err(Error::Invalid("l'appareil Miele n'accepte pas cette commande maintenant : porte ouverte, démarrage à distance coupé ou programme à choisir".into()))
        }
        429 => Err(Error::Unreachable("Miele : trop d'appels, nouvel essai plus tard".into())),
        s => Err(Error::Unreachable(format!("Miele : HTTP {s}"))),
    }
}

fn list() -> Result<Vec<Appliance>> {
    let all = call("GET", "/devices?language=en", None)?;
    Ok(all.as_object().into_iter().flatten().filter(|(_, v)| v["ident"].is_object()).map(|(id, v)| Appliance::new(id, v)).collect())
}

pub struct Miele {
    appliances: RefCell<Vec<Appliance>>,
}

impl Miele {
    fn refresh(&self) -> Result<()> {
        let mut all = list()?;
        let mut known = self.appliances.borrow_mut();
        for a in &mut all {
            if let Some(k) = known.iter().find(|k| k.id == a.id) {
                a.ranges.clone_from(&k.ranges);
                if k.busy() && a.finished() {
                    host::pressed(&format!("{}/finished", a.id), 1, "single");
                }
            }
        }
        *known = all;
        Ok(())
    }
}

impl Driver for Miele {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Miele { appliances: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        for a in self.appliances.borrow_mut().iter_mut().filter(|a| a.family == Family::Cold && a.connected()) {
            if let Ok(v) = call("GET", &format!("/devices/{}/actions", url_encode(&a.id)), None) {
                let zone = |n: usize| v["targetTemperature"].as_array().into_iter().flatten().find(|z| z["zone"] == n);
                a.ranges = (1..=3).map(|n| zone(n).and_then(|z| Some((z["min"].as_f64()?, z["max"].as_f64()?))).filter(|(min, max)| min < max)).collect();
            }
        }
        let devices = self.appliances.borrow().iter().flat_map(Appliance::devices).collect();
        Ok(Described { model: "Miele".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(self.appliances.borrow().iter().flat_map(Appliance::states).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        if self.appliances.borrow().is_empty() {
            self.refresh()?;
        }
        // Only an appliance of this account.
        let body = {
            let known = self.appliances.borrow();
            let a = known.iter().find(|a| a.id == id).ok_or_else(|| Error::Unsupported(format!("{reference}: unknown device")))?;
            a.command(part, trait_name, action, params)?
        };
        call("PUT", &format!("/devices/{}/actions", url_encode(id)), Some(&body))?;
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let all = call("GET", "/devices?language=en", None)?;
        Ok(
            json!({"appliances": all.as_object().into_iter().flatten().map(|(_, v)| json!({"type": v["ident"]["type"], "model": v["ident"]["deviceIdentLabel"]["techType"], "state": v["state"]})).collect::<Vec<_>>()}),
        )
    }
}

pub struct Account;

impl Service for Account {
    /// The code of the authorisation is traded once for the refresh token; then the appliances
    /// must answer, and their names are shown with the account.
    fn check() -> Result<()> {
        let a = host::account("miele")?;
        let text = |k: &str| a[k].as_str().map(str::trim).filter(|c| !c.is_empty());
        let client_id = text("client_id").ok_or_else(|| Error::Invalid("Miele : l'ID client est requis".into()))?;
        let secret = text("client_secret").ok_or_else(|| Error::Invalid("Miele : le secret client est requis".into()))?;
        let code = text("code").and_then(code_of);
        if text("refresh_token").is_none() || code.is_some() {
            let Some(code) = code else {
                return Err(Error::Invalid(format!(
                    "Miele : ouvrez {} , donnez votre accord avec le compte Miele, puis copiez l'adresse obtenue (même si la page ne s'affiche pas) dans « Code »",
                    authorize_url(client_id)
                )));
            };
            let form = format!(
                "grant_type=authorization_code&client_id={}&client_secret={}&code={}&redirect_uri={}",
                url_encode(client_id),
                url_encode(secret),
                url_encode(&code),
                url_encode(REDIRECT)
            );
            let r = host::request("POST", TOKEN_URL, &[("Content-Type", "application/x-www-form-urlencoded"), ("Accept", "application/json")], Some(form.as_bytes()), 20_000)?;
            let v: Value = r.json().unwrap_or(Value::Null);
            if r.status != 200 || v["refresh_token"].as_str().is_none() {
                let said = v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("HTTP").to_string();
                return Err(Error::Invalid(format!("Miele refuse le code ({said}) : videz « Code » et connectez à nouveau, un code ne sert qu'une fois et quelques minutes")));
            }
            host::account_update(&json!({
                "code": null,
                "refresh_token": v["refresh_token"],
                "access_token": v["access_token"],
                "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(86_400),
            }))?;
        }
        let names: Vec<Value> = list()?.iter().map(|a| json!(a.name)).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Miele, service: Account);

#[cfg(test)]
mod tests;
