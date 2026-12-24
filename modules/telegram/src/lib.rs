//! Telegram: the notifications of Breezone (`notify@1`), sent by a bot the user made with
//! @BotFather. Its token and the conversations it writes to are the module's account.
//!
//!   POST https://api.telegram.org/bot{token}/{method}, JSON
//!     → {ok: true, result} or {ok: false, error_code, description, parameters?}
//!   getMe → {username} · getUpdates → [{message: {chat: {id, type, title | first_name, last_name}}}]
//!   sendMessage {chat_id, text, entities}
//!
//! A bot can write only to who wrote to it first. Anyone may write to a bot: the conversation is
//! taken by itself only when it is the only one, else the user says which. Breezone only sends:
//! what is written to the bot does nothing.

use breezone_module_sdk::{host, json, module, serde_json, Error, Result, Service, Value};

/// Characters of a message Telegram takes (4096), a margin kept.
const MAX_TEXT: usize = 4000;
const MAX_CHATS: usize = 20;

/// A refusal of Telegram.
struct Refused {
    code: i64,
    said: String,
    /// The group became a supergroup: its new id.
    moved_to: Option<i64>,
}

enum Failure {
    Refused(Refused),
    Away(String),
}

impl From<Failure> for Error {
    fn from(f: Failure) -> Self {
        match f {
            Failure::Away(m) => Error::Unreachable(format!("Telegram ne répond pas ({m})")),
            Failure::Refused(r) => match r.code {
                401 | 404 => Error::Invalid("Telegram ne reconnaît pas ce jeton : copiez celui que donne @BotFather".into()),
                409 => Error::Invalid("un autre programme lit déjà les messages de ce bot : indiquez l'identifiant de la conversation, ou créez un bot pour Breezone".into()),
                429 => Error::Unreachable("Telegram : trop de messages, réessayez plus tard".into()),
                c if c >= 500 => Error::Unreachable(format!("Telegram répond {c}")),
                _ => Error::Invalid(format!("Telegram refuse : {}", r.said)),
            },
        }
    }
}

/// The token is in the address: only its own characters.
fn token_ok(token: &str) -> bool {
    token.split_once(':').is_some_and(|(id, key)| {
        !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) && key.len() >= 20 && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
}

fn call(token: &str, method: &str, params: &Value) -> std::result::Result<Value, Failure> {
    let body = params.to_string();
    let url = format!("https://api.telegram.org/bot{token}/{method}");
    let a = host::request("POST", &url, &[("Content-Type", "application/json")], Some(body.as_bytes()), 15_000).map_err(|e| match e {
        Error::Unreachable(m) | Error::Invalid(m) | Error::Unsupported(m) => Failure::Away(m.replace(token, "…")),
    })?;
    let mut v: Value = serde_json::from_slice(&a.body).unwrap_or(Value::Null);
    if v["ok"] == true {
        return Ok(v["result"].take());
    }
    Err(Failure::Refused(Refused {
        code: v["error_code"].as_i64().unwrap_or_else(|| i64::from(a.status)),
        said: v["description"].as_str().unwrap_or("?").chars().take(160).collect(),
        moved_to: v["parameters"]["migrate_to_chat_id"].as_i64(),
    }))
}

/// Ids of conversations ("123456", "-100987"), or public channels ("@maison").
fn chats(typed: &str) -> Result<Vec<String>> {
    let mut out: Vec<String> = vec![];
    for c in typed.split([',', ';', ' ']).map(str::trim).filter(|c| !c.is_empty()) {
        let channel = c.strip_prefix('@').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        if !channel && c.parse::<i64>().is_err() {
            return Err(Error::Invalid(format!("« {c} » n'est pas un identifiant de conversation (un nombre)")));
        }
        if !out.iter().any(|x| x == c) {
            out.push(c.to_string());
        }
    }
    if out.len() > MAX_CHATS {
        return Err(Error::Invalid(format!("{MAX_CHATS} conversations au plus")));
    }
    Ok(out)
}

/// The conversations that wrote to the bot lately: id and name.
fn wrote(updates: &Value) -> Vec<(i64, String)> {
    let mut out: Vec<(i64, String)> = vec![];
    for u in updates.as_array().into_iter().flatten() {
        let Some(chat) = ["message", "my_chat_member", "channel_post"].iter().map(|k| &u[*k]["chat"]).find(|c| c.is_object()) else { continue };
        let Some(id) = chat["id"].as_i64().filter(|id| !out.iter().any(|(x, _)| x == id)) else { continue };
        let name = ["title", "first_name", "last_name"].iter().filter_map(|k| chat[*k].as_str()).collect::<Vec<_>>().join(" ");
        out.push((id, if name.trim().is_empty() { id.to_string() } else { name.trim().chars().take(60).collect() }));
    }
    out
}

fn send(token: &str, chat: &str, title: &str, message: &str) -> std::result::Result<(), Failure> {
    let text: String = if title.is_empty() { message.to_string() } else { format!("{title}\n{message}") }.chars().take(MAX_TEXT).collect();
    let mut params = json!({"chat_id": chat, "text": text, "link_preview_options": {"is_disabled": true}});
    if !title.is_empty() {
        // The title in bold, told by its place: nothing of the text is read as markup.
        params["entities"] = json!([{"type": "bold", "offset": 0, "length": title.encode_utf16().count()}]);
    }
    match call(token, "sendMessage", &params) {
        Err(Failure::Refused(Refused { moved_to: Some(id), .. })) => {
            params["chat_id"] = json!(id);
            call(token, "sendMessage", &params).map(|_| ())
        }
        r => r.map(|_| ()),
    }
}

/// Sends to every conversation, whatever happens with the others.
fn send_all(token: &str, chats: &[String], title: &str, message: &str) -> Result<usize> {
    let mut failed: Option<Error> = None;
    for c in chats {
        if let Err(f) = send(token, c, title, message) {
            failed.get_or_insert(match f {
                Failure::Refused(r) if r.code == 403 || (r.code == 400 && r.said.contains("chat not found")) => {
                    Error::Invalid(format!("Telegram : la conversation {c} n'accepte pas les messages du bot ; écrivez-lui d'abord un message"))
                }
                f => f.into(),
            });
        }
    }
    failed.map_or(Ok(chats.len()), Err)
}

/// The account: the token and the conversations.
fn account() -> Result<(String, Vec<String>)> {
    let a = host::account("telegram")?;
    let token = a["token"].as_str().unwrap_or_default().trim().to_string();
    if !token_ok(&token) {
        return Err(Error::Invalid("ce n'est pas un jeton de bot Telegram (123456:ABC…)".into()));
    }
    let typed = a["chats"].as_str().map(str::to_string).or_else(|| a["chats"].as_i64().map(|n| n.to_string())).unwrap_or_default();
    Ok((token, chats(&typed)?))
}

pub struct Telegram;

impl Service for Telegram {
    /// The bot exists and a message gets through, once its conversation is known.
    fn check() -> Result<()> {
        let (token, mut chats) = account()?;
        let bot = call(&token, "getMe", &json!({}))?["username"].as_str().unwrap_or_default().to_string();
        if chats.is_empty() {
            let found = wrote(&call(&token, "getUpdates", &json!({"timeout": 0, "allowed_updates": ["message", "my_chat_member", "channel_post"]}))?);
            match found.as_slice() {
                [] => return Err(Error::Invalid(format!("ouvrez @{bot} dans Telegram, envoyez-lui un message, puis réessayez"))),
                [(id, _)] => chats.push(id.to_string()),
                several => {
                    let list = several.iter().take(8).map(|(id, name)| format!("{name} : {id}")).collect::<Vec<_>>().join(", ");
                    return Err(Error::Invalid(format!("plusieurs conversations ont écrit au bot, indiquez laquelle ({list})")));
                }
            }
        }
        send_all(&token, &chats, "Breezone", "Les notifications de la maison arriveront ici. ✅")?;
        host::account_update(&json!({"chats": chats.join(", "), "shown": {"name": format!("@{bot}")}}))
    }

    fn query(contract: &str, query: &str, params: Value) -> Result<Value> {
        match (contract, query) {
            ("notify@1", "send") => {
                let (token, chats) = account()?;
                let said = |k: &str| params[k].as_str().unwrap_or_default().trim().to_string();
                Ok(json!({"sent": send_all(&token, &chats, &said("title"), &said("message"))?}))
            }
            _ => Err(Error::Unsupported(format!("{contract} {query}"))),
        }
    }
}

module!(service: Telegram);

#[cfg(test)]
mod tests;
