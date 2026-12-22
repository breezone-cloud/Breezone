//! The notifications on the phone of a device session.

use crate::auth::{random_bytes, AuthUser};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::{crypto, push, AppState};
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub(super) struct PushView {
    /// This server may send notifications to phones.
    pub available: bool,
    /// This account gets the messages of the home, those about devices it sees.
    pub receives: bool,
    /// This phone, when it is registered.
    pub phone: Option<PhoneView>,
}

#[derive(Serialize)]
pub(super) struct PhoneView {
    #[serde(rename = "ref")]
    pub reference: String,
    /// `false`: switched off, by an administrator or here.
    pub enabled: bool,
    pub created_at: i64,
    pub last_sent_at: Option<i64>,
    pub last_error: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Register {
    /// "android" | "ios"
    pub platform: String,
    /// What Firebase gave the app.
    pub token: String,
    /// The key drawn by the app for this server: base64 of 32 bytes.
    pub key: String,
    /// Switches it on or off; as it was when absent (a renewed token).
    #[serde(default)]
    pub enabled: Option<bool>,
}

/// The phone of this session: an access token has none.
fn session(user: &AuthUser) -> ApiResult<i64> {
    if user.token_id.is_some() {
        return Err(ApiError::forbidden("an access token receives no notification"));
    }
    Ok(user.session_id)
}

async fn view(state: &AppState, user: &AuthUser) -> ApiResult<Json<PushView>> {
    let phone = db::push_phone(&state.db, session(user)?).await?;
    let account = db::user_by_id(&state.db, user.id).await?;
    Ok(Json(PushView {
        available: state.cfg.push_relay.is_some(),
        receives: account.is_some_and(|u| u.receives()),
        phone: phone.map(|p| PhoneView { reference: p.reference, enabled: p.enabled, created_at: p.created_at, last_sent_at: p.last_sent_at, last_error: p.last_error }),
    }))
}

pub(super) async fn get(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<PushView>> {
    view(&state, &user).await
}

/// Registers this phone, or changes its token (Firebase renews it) or its key.
pub(super) async fn put(State(state): State<AppState>, user: AuthUser, Json(req): Json<Register>) -> ApiResult<Json<PushView>> {
    let session = session(&user)?;
    if state.cfg.push_relay.is_none() {
        return Err(ApiError::conflict("the notifications on the phones are turned off on this server"));
    }
    if !matches!(req.platform.as_str(), "android" | "ios") {
        return Err(ApiError::bad_request("platform: android or ios"));
    }
    if !(32..=1024).contains(&req.token.len()) || !req.token.chars().all(|c| c.is_ascii_graphic()) {
        return Err(ApiError::bad_request("token: 32 to 1024 characters"));
    }
    if push::key_of(&req.key).is_none() {
        return Err(ApiError::bad_request("key: the base64 of 32 bytes"));
    }
    let reference = match db::push_phone(&state.db, session).await? {
        Some(p) => p.reference,
        None => hex::encode(random_bytes::<12>()),
    };
    db::set_push_phone(&state.db, session, &reference, &req.platform, &req.token, &crypto::encrypt(&state.data_key, &req.key), req.enabled).await?;
    view(&state, &user).await
}

pub(super) async fn delete(State(state): State<AppState>, user: AuthUser) -> ApiResult<StatusCode> {
    db::delete_push_phone(&state.db, session(&user)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sends a notification to this phone now.
pub(super) async fn test(State(state): State<AppState>, user: AuthUser) -> ApiResult<StatusCode> {
    let phone = db::push_phone(&state.db, session(&user)?).await?.ok_or_else(|| ApiError::not_found("this phone is not registered"))?;
    let body = crate::text!("Les notifications de Breezone arrivent bien.", "Breezone notifications get through.", "Las notificaciones de Breezone llegan bien.");
    push::send(&state, &phone, &push::Message { title: "Breezone".into(), body: body.current().to_string() }).await?;
    Ok(StatusCode::NO_CONTENT)
}
