//! The notifications on the phones: a message is encrypted with the key of each phone and given to
//! the relay (`relay/` of the repository), which only passes it on to Google (Android) or Apple
//! (iOS). Apple and Google take notifications from the publisher of an app only, hence the relay;
//! it reads neither the message nor the name of the rule, and knows no server.
//!
//! To the relay: `POST <relay>/v1/send {token, platform, ref, data}`, `data` being the base64 of
//! a 12-byte nonce then of AES-256-GCM (the `ref` authenticated with it) over
//! `{"title", "body", "at"}`. 204: passed on; 410: this phone no longer has the app.

use crate::access::Access;
use crate::auth::random_bytes;
use crate::automations::{Automation, Context};
use crate::db::{self, PushPhone};
use crate::error::{ApiError, ApiResult};
use crate::{crypto, AppState};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use serde_json::json;
use std::collections::HashSet;
use std::time::Duration;

/// The relay of the official apps.
pub const RELAY: &str = "https://breezone-push.breezone.workers.dev";

/// Longer texts are cut: a notification holds 4 KB in all, encrypted and in base64.
const TITLE_MAX: usize = 100;
const BODY_MAX: usize = 400;

/// What a phone is told.
#[derive(Debug, Clone)]
pub struct Message {
    pub title: String,
    pub body: String,
}

/// Reads the key a phone gives (base64 of 32 bytes).
pub fn key_of(given: &str) -> Option<[u8; 32]> {
    STANDARD.decode(given).ok()?.try_into().ok()
}

fn seal(key: &[u8; 32], reference: &str, plain: &[u8]) -> String {
    let nonce = random_bytes::<12>();
    let cipher = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).expect("32-byte key"));
    let mut sealed = plain.to_vec();
    cipher.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(reference), &mut sealed).expect("encryption");
    let mut out = nonce.to_vec();
    out.extend(sealed);
    STANDARD.encode(out)
}

enum Refusal {
    /// The app was removed from this phone.
    Gone,
    Other(String),
}

async fn post(relay: &str, phone: &PushPhone, key: &[u8; 32], message: &Message) -> Result<(), Refusal> {
    let cut = |s: &str, max: usize| s.chars().take(max).collect::<String>();
    let plain = json!({"title": cut(&message.title, TITLE_MAX), "body": cut(&message.body, BODY_MAX), "at": db::now()}).to_string();
    let body = json!({"token": phone.token, "platform": phone.platform, "ref": phone.reference, "data": seal(key, &phone.reference, plain.as_bytes())});
    let answer = reqwest::Client::new()
        .post(format!("{}/v1/send", relay.trim_end_matches('/')))
        .timeout(Duration::from_secs(10))
        .json(&body)
        .send()
        .await
        .map_err(|e| Refusal::Other(e.without_url().to_string()))?;
    match answer.status().as_u16() {
        200..=299 => Ok(()),
        410 => Err(Refusal::Gone),
        status => Err(Refusal::Other(format!("HTTP {status}"))),
    }
}

/// Sends to one phone, and keeps how it went.
pub async fn send(state: &AppState, phone: &PushPhone, message: &Message) -> ApiResult<()> {
    let relay = state.cfg.push_relay.as_deref().ok_or_else(|| ApiError::conflict("the notifications on the phones are turned off on this server"))?;
    let Some(key) = crypto::decrypt(&state.data_key, &phone.key).and_then(|k| key_of(&k)) else {
        return Err(ApiError::conflict("the key of this phone is unreadable: turn its notifications off and on again"));
    };
    match post(relay, phone, &key, message).await {
        Ok(()) => Ok(db::note_push(&state.db, phone.session_id, None).await?),
        Err(Refusal::Gone) => {
            db::forget_push_token(&state.db, &phone.token).await?;
            Err(ApiError::not_found("this phone no longer receives the notifications: turn them on again in its app"))
        }
        Err(Refusal::Other(e)) => {
            db::note_push(&state.db, phone.session_id, Some(&e)).await?;
            Err(ApiError::bad_gateway(crate::text!("relais des notifications : {0}", "notification relay: {0}", "servidor de notificaciones: {0}", e)))
        }
    }
}

/// The phones a message goes to: those of the accounts that get the notifications and, for the
/// message of a rule, that see every device it reads or drives.
async fn recipients(state: &AppState, about: Option<(&Automation, &Context)>) -> ApiResult<Vec<PushPhone>> {
    let mut phones = db::push_phones(&state.db).await?;
    phones.retain(|p| p.enabled);
    let mut told = HashSet::new();
    for user in db::list_users(&state.db).await?.into_iter().filter(|u| u.receives() && phones.iter().any(|p| p.user_id == u.id)) {
        let sees = match about {
            Some((rule, ctx)) if !user.is_admin() => {
                // A device no longer there: nobody can tell whether they saw it.
                let known = rule.read_devices().into_iter().chain(rule.driven_devices()).all(|id| ctx.device(id).is_some());
                known && crate::api::sees_rule(state, &Access::for_role(&state.db, user.id, &user.role).await?, rule, ctx).await?
            }
            _ => true,
        };
        if sees {
            told.insert(user.id);
        }
    }
    phones.retain(|p| told.contains(&p.user_id));
    Ok(phones)
}

/// Sends to every phone it is for at once (`recipients`). The first failure is told; a phone
/// without the app any more is not one.
pub async fn send_all(state: &AppState, message: &Message, about: Option<(&Automation, &Context)>) -> ApiResult<()> {
    if state.cfg.push_relay.is_none() {
        return Ok(());
    }
    let mut sending = tokio::task::JoinSet::new();
    for phone in recipients(state, about).await? {
        let (state, message) = (state.clone(), message.clone());
        sending.spawn(async move { send(&state, &phone, &message).await });
    }
    let mut failed = None;
    while let Some(sent) = sending.join_next().await {
        match sent {
            Ok(Err(e)) if e.status != axum::http::StatusCode::NOT_FOUND => failed = failed.or(Some(e)),
            _ => {}
        }
    }
    failed.map_or(Ok(()), Err)
}
