//! Free Mobile: the notifications of Breezone (`notify@1`) by SMS, on the line of the subscriber,
//! with the option « Notifications par SMS » of their account.
//!
//!   POST https://smsapi.free-mobile.fr/sendmsg {user, pass, msg}
//!     → 200, 402 too many at once, 403 refused or option off, 500 later

use breezone_module_sdk::{host, json, module, Error, Result, Service, Value};

const API: &str = "https://smsapi.free-mobile.fr/sendmsg";
/// Free cuts a longer message.
const MAX_TEXT: usize = 999;

fn account() -> Result<(String, String)> {
    let a = host::account("free_mobile")?;
    // The identifier may come as a number.
    let user = a["user"].as_str().map(str::to_string).or_else(|| a["user"].as_i64().map(|n| format!("{n:08}"))).unwrap_or_default();
    let user: String = user.chars().filter(|c| !c.is_whitespace()).collect();
    if user.len() != 8 || !user.chars().all(|c| c.is_ascii_digit()) {
        return Err(Error::Invalid("l'identifiant Free Mobile a 8 chiffres".into()));
    }
    Ok((user, a["key"].as_str().unwrap_or_default().trim().to_string()))
}

fn send(title: &str, message: &str) -> Result<()> {
    let (user, key) = account()?;
    let text: String = if title.is_empty() { message.to_string() } else { format!("{title}\n{message}") }.chars().take(MAX_TEXT).collect();
    let body = json!({"user": user, "pass": key, "msg": text}).to_string();
    let a = host::request("POST", API, &[("Content-Type", "application/json")], Some(body.as_bytes()), 15_000)?;
    match a.status {
        200..=299 => Ok(()),
        402 => Err(Error::Unreachable("Free Mobile : trop de SMS en peu de temps, réessayez plus tard".into())),
        400 | 403 => Err(Error::Invalid("Free Mobile refuse : vérifiez l'identifiant et la clé, et que l'option « Notifications par SMS » est activée".into())),
        s => Err(Error::Unreachable(format!("Free Mobile répond {s}"))),
    }
}

pub struct FreeMobile;

impl Service for FreeMobile {
    fn check() -> Result<()> {
        send("Breezone", "Les notifications de la maison arriveront ici.")?;
        let (user, _) = account()?;
        // The line is told by its last digits.
        host::account_update(&json!({"shown": {"name": format!("•••• {}", &user[4..])}}))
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

module!(service: FreeMobile);

#[cfg(test)]
mod tests;
