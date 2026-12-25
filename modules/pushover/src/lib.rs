//! Pushover: the notifications of Breezone (`notify@1`), to a user or a group, sent by an
//! application the user declares on pushover.net.
//!
//!   POST https://api.pushover.net/1/messages.json {token, user, title, message}
//!     → {status: 1} or {status: 0, errors, token: "invalid" | user: "invalid"}

use breezone_module_sdk::{host, json, module, Error, Result, Service, Value};

const API: &str = "https://api.pushover.net/1/messages.json";
const MAX_TITLE: usize = 250;
const MAX_TEXT: usize = 1024;

/// A key of Pushover: 30 letters and digits.
fn key(v: &Value) -> Option<String> {
    let k = v.as_str()?.trim();
    (k.len() == 30 && k.chars().all(|c| c.is_ascii_alphanumeric())).then(|| k.to_string())
}

fn send(title: &str, message: &str) -> Result<()> {
    let a = host::account("pushover")?;
    let (user, token) = key(&a["user"]).zip(key(&a["token"])).ok_or_else(|| Error::Invalid("la clé et le jeton de Pushover ont 30 caractères".into()))?;
    let cut = |t: &str, n: usize| t.chars().take(n).collect::<String>();
    let mut body = json!({"token": token, "user": user, "message": cut(message, MAX_TEXT)});
    if !title.is_empty() {
        body["title"] = json!(cut(title, MAX_TITLE));
    }
    let a = host::request("POST", API, &[("Content-Type", "application/json")], Some(body.to_string().as_bytes()), 15_000)?;
    let v = a.json().unwrap_or(Value::Null);
    match a.status {
        200 if v["status"] == 1 => Ok(()),
        429 => Err(Error::Unreachable("Pushover : la limite de messages du mois est atteinte".into())),
        400..=499 if v["token"] == "invalid" => Err(Error::Invalid("Pushover refuse ce jeton d'application".into())),
        400..=499 if v["user"] == "invalid" => Err(Error::Invalid("Pushover refuse cette clé, ou aucun appareil n'est actif sur ce compte".into())),
        400..=499 => Err(Error::Invalid(format!("Pushover refuse : {}", v["errors"][0].as_str().unwrap_or("?").chars().take(160).collect::<String>()))),
        s => Err(Error::Unreachable(format!("Pushover répond {s}"))),
    }
}

pub struct Pushover;

impl Service for Pushover {
    fn check() -> Result<()> {
        send("Breezone", "Les notifications de la maison arriveront ici. ✅")?;
        host::account_update(&json!({"shown": {"name": "Pushover"}}))
    }

    fn query(contract: &str, query: &str, params: Value) -> Result<Value> {
        if (contract, query) != ("notify@1", "send") {
            return Err(Error::Unsupported(format!("{contract} {query}")));
        }
        let said = |k: &str| params[k].as_str().unwrap_or_default().trim();
        send(said("title"), said("message"))?;
        Ok(json!({"sent": 1}))
    }
}

module!(service: Pushover);

#[cfg(test)]
mod tests;
