//! Discord: the notifications of Breezone (`notify@1`) in a channel, through a webhook its owner
//! makes there. No bot to declare, and it can only write in that channel.
//!
//!   GET  https://discord.com/api/webhooks/{id}/{token} → {name, channel_id}
//!   POST the same {content, allowed_mentions} → 204, 429 {retry_after}

use breezone_module_sdk::{host, json, module, Error, Result, Service, Value};

const API: &str = "https://discord.com/api/webhooks/";
const MAX_TEXT: usize = 2000;

/// The address of the webhook, from the one copied: nothing is sent elsewhere.
fn webhook() -> Result<String> {
    let a = host::account("discord")?;
    let typed = a["webhook"].as_str().unwrap_or_default().trim();
    let path = ["https://discord.com/api/webhooks/", "https://discordapp.com/api/webhooks/", "https://ptb.discord.com/api/webhooks/", "https://canary.discord.com/api/webhooks/"]
        .iter()
        .find_map(|p| typed.strip_prefix(p));
    let parts = path.and_then(|p| p.split(['?', '#']).next()?.trim_end_matches('/').split_once('/'));
    let good = |(id, token): &(&str, &str)| {
        !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) && !token.is_empty() && token.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    };
    let (id, token) = parts.filter(good).ok_or_else(|| Error::Invalid("ce n'est pas l'URL d'un webhook Discord (https://discord.com/api/webhooks/…)".into()))?;
    Ok(format!("{API}{id}/{token}"))
}

fn call(method: &str, url: &str, body: Option<&Value>) -> Result<Value> {
    let body = body.map(Value::to_string);
    // The address is the secret: it must not come out in an error.
    let a = host::request(method, url, &[("Content-Type", "application/json")], body.as_ref().map(|b| b.as_bytes()), 15_000).map_err(|e| match e {
        Error::Unreachable(m) => Error::Unreachable(m.replace(url, "Discord")),
        e => e,
    })?;
    let v = a.json().unwrap_or(Value::Null);
    match a.status {
        200..=299 => Ok(v),
        401 | 403 | 404 => Err(Error::Invalid("ce webhook Discord n'existe plus : créez-en un autre dans les paramètres du salon".into())),
        429 => Err(Error::Unreachable("Discord : trop de messages, réessayez plus tard".into())),
        s if s >= 500 => Err(Error::Unreachable(format!("Discord répond {s}"))),
        _ => Err(Error::Invalid(format!("Discord refuse : {}", v["message"].as_str().unwrap_or("?").chars().take(160).collect::<String>()))),
    }
}

/// Without the marks Discord reads: a name with a star stays as it is.
fn plain(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        if matches!(c, '*' | '_' | '~' | '`' | '|' | '\\' | '>' | '#') {
            out.push('\\');
        }
        out.push(c);
        out
    })
}

fn send(title: &str, message: &str) -> Result<()> {
    let url = webhook()?;
    let text = if title.is_empty() { plain(message) } else { format!("**{}**\n{}", plain(title), plain(message)) };
    let text: String = text.chars().take(MAX_TEXT).collect();
    // Nobody is called by what a message says (« @everyone »).
    call("POST", &url, Some(&json!({"content": text, "allowed_mentions": {"parse": []}}))).map(|_| ())
}

pub struct Discord;

impl Service for Discord {
    fn check() -> Result<()> {
        let name = call("GET", &webhook()?, None)?["name"].as_str().unwrap_or("Discord").to_string();
        send("Breezone", "Les notifications de la maison arriveront ici. ✅")?;
        host::account_update(&json!({"shown": {"name": name}}))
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

module!(service: Discord);

#[cfg(test)]
mod tests;
