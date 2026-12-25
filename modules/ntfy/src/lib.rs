//! ntfy: the notifications of Breezone (`notify@1`) on a topic of ntfy.sh, or of a server of the
//! user, that the ntfy app is subscribed to.
//!
//!   POST {server} {topic, title, message} (Authorization: Bearer, when the topic is protected)
//!     → 200, 401 or 403 refused, 413 too long, 429 too many

use breezone_module_sdk::{host, json, module, Error, Result, Service, Value};

const SERVER: &str = "https://ntfy.sh";
/// Over 4096 bytes, ntfy makes a file of the message.
const MAX_BYTES: usize = 4_000;

struct Account {
    server: String,
    topic: String,
    token: Option<String>,
}

fn account() -> Result<Account> {
    let a = host::account("ntfy")?;
    let text = |k: &str| a[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let typed = text("server").unwrap_or_else(|| SERVER.into());
    let server = if typed.contains("://") { typed } else { format!("https://{typed}") };
    if !server.starts_with("https://") && !server.starts_with("http://") {
        return Err(Error::Invalid("l'adresse du serveur ntfy commence par https:// ou http://".into()));
    }
    let topic = text("topic").unwrap_or_default();
    if topic.is_empty() || topic.len() > 64 || !topic.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
        return Err(Error::Invalid("un sujet ntfy n'a que des lettres sans accent, des chiffres, - et _ (64 au plus)".into()));
    }
    Ok(Account { server: server.trim_end_matches('/').to_string(), topic, token: text("token").filter(|t| t.chars().all(|c| c.is_ascii_graphic())) })
}

/// The beginning of a text, in whole characters.
fn cut(text: &str) -> &str {
    let mut end = text.len().min(MAX_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn send(title: &str, message: &str) -> Result<Account> {
    let a = account()?;
    let mut body = json!({"topic": a.topic, "message": cut(message)});
    if !title.is_empty() {
        body["title"] = json!(title);
    }
    let auth = a.token.as_ref().map(|t| format!("Bearer {t}"));
    let mut headers = vec![("Content-Type", "application/json")];
    headers.extend(auth.as_deref().map(|t| ("Authorization", t)));
    let answer = host::request("POST", &a.server, &headers, Some(body.to_string().as_bytes()), 15_000)?;
    match answer.status {
        // The page of another server would answer 200 too.
        200..=299 if answer.json().is_ok_and(|v| v["id"].is_string()) => Ok(a),
        200..=299 | 404 | 405 => Err(Error::Invalid("cette adresse ne répond pas comme un serveur ntfy".into())),
        401 | 403 => Err(Error::Invalid("ntfy refuse ce sujet : il lui faut un jeton d'accès qui a le droit d'y écrire".into())),
        429 => Err(Error::Unreachable("ntfy : trop de messages, réessayez plus tard".into())),
        s => Err(Error::Unreachable(format!("ntfy répond {s}"))),
    }
}

pub struct Ntfy;

impl Service for Ntfy {
    fn check() -> Result<()> {
        let a = send("Breezone", "Les notifications de la maison arriveront ici. ✅")?;
        let host_ = a.server.split("://").nth(1).unwrap_or_default();
        host::account_update(&json!({"shown": {"name": format!("{host_}/{}", a.topic)}}))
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

module!(service: Ntfy);

#[cfg(test)]
mod tests;
