//! Setup, authentication, current user, devices and user management.

use crate::access::Access;
use crate::auth::{self, AdminUser, AuthUser, TokenPair, UserView};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::presence::PhonePresence;
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Deserialize)]
pub(super) struct Credentials {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub device_name: Option<String>,
    /// The app's: the same at each sign-in from the same phone.
    #[serde(default)]
    pub device_id: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct RefreshRequest {
    pub refresh_token: String,
    #[serde(default)]
    pub device_id: Option<String>,
}

pub(super) async fn setup_status(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let needs_setup = db::count_users(&state.db).await? == 0;
    Ok(Json(json!({ "needs_setup": needs_setup })))
}

/// First start: creates the administrator account. Only allowed while no user exists.
pub(super) async fn setup(State(state): State<AppState>, Json(req): Json<Credentials>) -> ApiResult<Json<TokenPair>> {
    if db::count_users(&state.db).await? > 0 {
        return Err(ApiError::conflict("Breezone is already set up"));
    }
    let username = req.username.trim();
    auth::validate_username(username)?;
    auth::validate_password(&req.password)?;
    let hash = auth::hash_password(req.password.clone()).await?;
    let user = db::insert_first_admin(&state.db, username, &hash).await?.ok_or_else(|| ApiError::conflict("Breezone is already set up"))?;
    state
        .hub
        .log("auth", "info", None, Some(&user.username), crate::text!("Compte administrateur créé", "Administrator account created", "Cuenta de administrador creada"), None)
        .await;
    let device = req.device_name.as_deref().unwrap_or("Navigateur");
    Ok(Json(state.auth.open_session(&state.db, &user, device, req.device_id.as_deref()).await?))
}

pub(super) async fn login(
    State(state): State<AppState>,
    connect: Option<axum::Extension<axum::extract::ConnectInfo<std::net::SocketAddr>>>,
    headers: axum::http::HeaderMap,
    Json(req): Json<Credentials>,
) -> ApiResult<Json<TokenPair>> {
    let username = req.username.trim();
    let address = auth::client_ip(&headers, connect.map(|c| c.0 .0.ip()));
    // Counts the attempt before checking the password: parallel attempts cannot bypass the limit.
    state.auth.check_throttle(username, &address)?;
    let user = db::user_by_name(&state.db, username).await?;
    let valid = match &user {
        Some(u) => auth::verify_password(req.password.clone(), u.password_hash.clone()).await,
        None => {
            // Spend the same time as a real verification to avoid user enumeration.
            let _ = auth::hash_password(req.password.clone()).await;
            false
        }
    };
    state.auth.record_login(username, &address, valid);
    let Some(user) = user.filter(|_| valid) else {
        let tried: String = username.chars().take(40).collect();
        state.hub.log("auth", "warn", None, Some(&tried), crate::text!("Échec de connexion", "Failed sign-in", "Inicio de sesión fallido"), None).await;
        return Err(ApiError::unauthorized("invalid username or password"));
    };
    let device = req.device_name.as_deref().unwrap_or("Appareil inconnu");
    let pair = state.auth.open_session(&state.db, &user, device, req.device_id.as_deref()).await?;
    note_address(&state, &pair, &address).await?;
    state.hub.log("auth", "info", None, Some(&user.username), crate::text!("Connexion depuis « {0} »", "Signed in from “{0}”", "Inicio de sesión desde «{0}»", device), None).await;
    Ok(Json(pair))
}

pub(super) async fn refresh(
    State(state): State<AppState>,
    connect: Option<axum::Extension<axum::extract::ConnectInfo<std::net::SocketAddr>>>,
    headers: axum::http::HeaderMap,
    Json(req): Json<RefreshRequest>,
) -> ApiResult<Json<TokenPair>> {
    let pair = state.auth.refresh(&state.db, req.refresh_token.trim(), req.device_id.as_deref()).await?;
    note_address(&state, &pair, &auth::client_ip(&headers, connect.map(|c| c.0 .0.ip()))).await?;
    Ok(Json(pair))
}

/// Keeps where this device is on the home network (see `presence`).
async fn note_address(state: &AppState, pair: &TokenPair, client: &str) -> ApiResult<()> {
    if let Some(ip) = crate::presence::home_address(client) {
        let session = state.auth.verify_access(&pair.access_token)?.sid;
        db::note_session_address(&state.db, session, &ip.to_string()).await?;
    }
    Ok(())
}

pub(super) async fn logout(State(state): State<AppState>, Json(req): Json<RefreshRequest>) -> ApiResult<StatusCode> {
    state.auth.revoke(&state.db, req.refresh_token.trim()).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn me(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Value>> {
    // Installations this user can see and whether they can drive them (null: all, administrator).
    let a = Access::of(&state.db, &user).await?;
    let access = a.entries();
    // What they may change somewhere; each installation also carries its own `rights`.
    let rights = a.any_rights();
    let profile = db::user_by_id(&state.db, user.id).await?;
    let (language, web_theme, news_seen, first_steps_hidden) = profile.map_or((None, None, None, false), |u| (u.language, u.web_theme, u.news_seen, u.first_steps_hidden));
    Ok(Json(json!({
        "id": user.id,
        "username": user.username,
        "role": user.role,
        "session_id": user.session_id,
        "access": access,
        "rights": rights,
        "language": language,
        "web_theme": web_theme,
        "news_seen": news_seen,
        "first_steps_hidden": first_steps_hidden,
    })))
}

#[derive(Deserialize)]
pub(super) struct LanguageChange {
    /// "fr" | "en" | "es", or null to follow the browser.
    pub language: Option<String>,
}

pub(super) async fn change_language(State(state): State<AppState>, user: AuthUser, Json(req): Json<LanguageChange>) -> ApiResult<StatusCode> {
    let language = match req.language.as_deref() {
        None | Some("") => None,
        Some(code) => Some(
            crate::i18n::Lang::parse(code)
                .filter(|l| l.code() == code)
                .ok_or_else(|| ApiError::bad_request(crate::text!("langue attendue : fr, en ou es", "language expected: fr, en or es", "idioma esperado: fr, en o es")))?,
        ),
    };
    db::update_user_language(&state.db, user.id, language.map(|l| l.code())).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(super) struct PasswordChange {
    pub current_password: String,
    pub new_password: String,
}

/// Changes the password and signs out every *other* device.
pub(super) async fn change_password(State(state): State<AppState>, user: AuthUser, Json(req): Json<PasswordChange>) -> ApiResult<StatusCode> {
    if user.token_id.is_some() {
        return Err(ApiError::forbidden("an access token cannot change the password"));
    }
    let current = db::user_by_id(&state.db, user.id).await?.ok_or_else(|| ApiError::not_found("user not found"))?;
    if !auth::verify_password(req.current_password, current.password_hash).await {
        return Err(ApiError::bad_request("current password is incorrect"));
    }
    auth::validate_password(&req.new_password)?;
    let hash = auth::hash_password(req.new_password).await?;
    db::update_user_password(&state.db, user.id, &hash).await?;
    db::delete_user_sessions(&state.db, user.id, Some(user.session_id)).await?;
    state.hub.log("auth", "info", None, Some(&user.username), crate::text!("Mot de passe modifié", "Password changed", "Contraseña cambiada"), None).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub(super) struct SessionView {
    pub id: i64,
    pub device_name: String,
    pub created_at: i64,
    pub last_used_at: i64,
    pub expires_at: i64,
    pub current: bool,
}

pub(super) async fn list_sessions(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Vec<SessionView>>> {
    let sessions = db::list_sessions(&state.db, user.id).await?;
    Ok(Json(
        sessions
            .into_iter()
            .map(|s| SessionView {
                current: s.id == user.session_id,
                id: s.id,
                device_name: s.device_name,
                created_at: s.created_at,
                last_used_at: s.last_used_at,
                expires_at: s.expires_at,
            })
            .collect(),
    ))
}

/// Revokes a device. Its refresh token stops working and it is cut off immediately.
pub(super) async fn delete_session(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    let session = db::session_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("session not found"))?;
    if session.user_id != user.id && !user.is_admin() {
        return Err(ApiError::not_found("session not found"));
    }
    db::delete_session(&state.db, id).await?;
    state
        .hub
        .log(
            "auth",
            "info",
            None,
            Some(&user.username),
            crate::text!("Appareil « {0} » déconnecté", "Device “{0}” signed out", "Dispositivo «{0}» desconectado", session.device_name),
            None,
        )
        .await;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------
// Users (admin)
// ---------------------------------------------------------------------------------------

#[derive(Serialize)]
pub(super) struct UserDetails {
    #[serde(flatten)]
    pub user: UserView,
    pub created_at: i64,
    /// What a user (role "user") is given, home by home; administrators see everything.
    pub grants: Vec<db::DeviceGrant>,
    /// The homes where they may create and change routines and automations.
    pub routines: Vec<i64>,
    /// The Airzone installations they see, as `grants` give them (read only, for the clients up
    /// to 0.17).
    pub access: Vec<crate::access::InstallationEntry>,
    /// It gets the notifications of the home, those about devices it sees.
    pub notifications: bool,
    /// The phones and tablets signed in to it with the app.
    pub phones: Vec<UserPhone>,
    /// At home, as they or their phones last told; `None`: never told.
    pub home: Option<bool>,
}

#[derive(Serialize)]
pub(super) struct UserPhone {
    /// Of its session.
    pub id: i64,
    pub name: String,
    pub last_used_at: i64,
    /// `None`: not turned on in the app, which alone can ask the system for it.
    pub notifications: Option<bool>,
    pub last_error: Option<String>,
    /// It tells whether its owner is home, looked for at this address.
    pub presence: Option<PhonePresence>,
    /// Where it was last seen on the home network.
    pub address: Option<String>,
}

/// The apps name themselves so (`deviceName` of the mobile app); a browser ends with "(web)".
fn is_phone(name: &str) -> bool {
    name.ends_with("(Android)") || name.ends_with("(iOS)")
}

async fn phones_of(state: &AppState, user_id: i64) -> ApiResult<Vec<UserPhone>> {
    let mut registered: HashMap<i64, db::PushPhone> = db::push_phones(&state.db).await?.into_iter().map(|p| (p.session_id, p)).collect();
    let mut out = vec![];
    for s in db::list_sessions(&state.db, user_id).await?.into_iter().filter(|s| s.expires_at > db::now()) {
        let push = registered.remove(&s.id);
        if push.is_some() || is_phone(&s.device_name) {
            let (notifications, last_error) = push.map_or((None, None), |p| (Some(p.enabled), p.last_error));
            out.push(UserPhone {
                presence: db::presence_phone(&state.db, s.id).await?.as_ref().map(PhonePresence::from),
                address: db::session_address(&state.db, s.id).await?,
                id: s.id,
                name: s.device_name,
                last_used_at: s.last_used_at,
                notifications,
                last_error,
            });
        }
    }
    Ok(out)
}

async fn user_details(state: &AppState, u: &db::User) -> ApiResult<UserDetails> {
    let access = Access::for_role(&state.db, u.id, &u.role).await?.entries().unwrap_or_default();
    Ok(UserDetails {
        user: u.into(),
        created_at: u.created_at,
        grants: db::user_grants(&state.db, u.id).await?,
        routines: db::user_routine_homes(&state.db, u.id).await?,
        access,
        notifications: u.receives(),
        phones: phones_of(state, u.id).await?,
        home: db::list_presence(&state.db).await?.into_iter().find(|p| p.user_id == u.id).map(|p| p.home),
    })
}

/// Checks what a user would be given: one grant per home and scope, the most it gives.
async fn checked_grants(state: &AppState, grants: &[db::DeviceGrant], routines: &[i64]) -> ApiResult<(Vec<db::DeviceGrant>, Vec<i64>)> {
    let homes: Vec<i64> = std::iter::once(crate::access::LOCAL_HOME).chain(db::list_nodes(&state.db).await?.into_iter().map(|n| n.id)).collect();
    let devices: HashMap<i64, i64> = db::device_homes(&state.db).await?.into_iter().map(|(id, _, _, _, home)| (id, home)).collect();
    let rooms = db::list_rooms(&state.db).await?;
    let invalid =
        |g: &db::DeviceGrant| ApiError::bad_request(crate::text!("accès invalide : {0} {1}", "invalid access: {0} {1}", "acceso no válido: {0} {1}", g.scope, g.reference));
    let mut clean: Vec<db::DeviceGrant> = vec![];
    for g in grants {
        if !["none", "read", "control", "admin"].contains(&g.permission.as_str()) {
            return Err(ApiError::bad_request("droit attendu : none, read, control ou admin"));
        }
        if !homes.contains(&g.home) {
            return Err(ApiError::bad_request(crate::text!("maison {0} inconnue", "unknown home {0}", "casa {0} desconocida", g.home)));
        }
        let known = match g.scope.as_str() {
            "all" => g.reference.is_empty(),
            "part" => crate::node_devices::PARTS.contains(&g.reference.as_str()) && g.reference != crate::node_devices::ACCOUNTS,
            "room" => rooms.iter().any(|r| r.id.to_string() == g.reference),
            "device" => g.reference.parse::<i64>().ok().and_then(|id| devices.get(&id)) == Some(&g.home),
            _ => false,
        };
        let admin_allowed = g.scope == "all" || (g.scope == "part" && g.reference == "climate");
        if !known || (g.permission == "admin" && !admin_allowed) || (g.permission == "none" && g.scope != "device") {
            return Err(invalid(g));
        }
        let level = |p: &str| ["none", "read", "control", "admin"].iter().position(|x| *x == p);
        match clean.iter_mut().find(|c| c.home == g.home && c.scope == g.scope && c.reference == g.reference) {
            Some(c) if level(&g.permission) > level(&c.permission) => c.permission.clone_from(&g.permission),
            Some(_) => {}
            None => clean.push(g.clone()),
        }
    }
    let mut homes_with_routines: Vec<i64> = vec![];
    for h in routines {
        if !homes.contains(h) {
            return Err(ApiError::bad_request(crate::text!("maison {0} inconnue", "unknown home {0}", "casa {0} desconocida", h)));
        }
        if !homes_with_routines.contains(h) {
            homes_with_routines.push(*h);
        }
    }
    Ok((clean, homes_with_routines))
}

async fn save_grants(state: &AppState, user_id: i64, grants: &[db::DeviceGrant], routines: &[i64]) -> ApiResult<()> {
    let (grants, routines) = checked_grants(state, grants, routines).await?;
    db::set_user_grants(&state.db, user_id, &grants, &routines).await?;
    state.hub.access_changed(user_id);
    Ok(())
}

pub(super) async fn list_users(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<Json<Vec<UserDetails>>> {
    let mut out = vec![];
    for u in db::list_users(&state.db).await? {
        out.push(user_details(&state, &u).await?);
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
pub(super) struct NewUser {
    pub username: String,
    pub password: String,
    #[serde(default = "default_role")]
    pub role: String,
    /// What the user is given, home by home (nothing by default).
    #[serde(default)]
    pub grants: Vec<db::DeviceGrant>,
    /// Homes where they may create and change routines and automations.
    #[serde(default)]
    pub routines: Vec<i64>,
}

fn default_role() -> String {
    "user".into()
}

fn check_role(role: &str) -> ApiResult<()> {
    if role != "admin" && role != "user" {
        return Err(ApiError::bad_request("role must be 'admin' or 'user'"));
    }
    Ok(())
}

pub(super) async fn create_user(State(state): State<AppState>, AdminUser(admin): AdminUser, Json(req): Json<NewUser>) -> ApiResult<(StatusCode, Json<UserDetails>)> {
    let username = req.username.trim();
    auth::validate_username(username)?;
    auth::validate_password(&req.password)?;
    check_role(&req.role)?;
    // Checked before the user exists: a refusal leaves nothing behind.
    checked_grants(&state, &req.grants, &req.routines).await?;
    let hash = auth::hash_password(req.password).await?;
    let user = db::insert_user(&state.db, username, &hash, &req.role).await?;
    save_grants(&state, user.id, &req.grants, &req.routines).await?;
    let user = db::user_by_id(&state.db, user.id).await?.ok_or_else(|| ApiError::not_found("user not found"))?;
    state
        .hub
        .log(
            "auth",
            "info",
            None,
            Some(&admin.username),
            crate::text!("Utilisateur « {0} » créé ({1})", "User “{0}” created ({1})", "Usuario «{0}» creado ({1})", user.username, user.role),
            None,
        )
        .await;
    Ok((StatusCode::CREATED, Json(user_details(&state, &user).await?)))
}

#[derive(Deserialize)]
pub(super) struct UserUpdate {
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    /// Replaces what the user is given (unchanged if absent).
    #[serde(default)]
    pub grants: Option<Vec<db::DeviceGrant>>,
    /// Replaces the homes where they may change routines (unchanged if absent).
    #[serde(default)]
    pub routines: Option<Vec<i64>>,
    /// Whether it gets the notifications of the home (unchanged if absent).
    #[serde(default)]
    pub notifications: Option<bool>,
}

pub(super) async fn update_user(State(state): State<AppState>, AdminUser(admin): AdminUser, Path(id): Path<i64>, Json(req): Json<UserUpdate>) -> ApiResult<Json<UserDetails>> {
    let user = db::user_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("user not found"))?;
    if let Some(role) = &req.role {
        check_role(role)?;
        if !db::update_user_role_keeping_an_admin(&state.db, id, role).await? {
            return Err(ApiError::bad_request("cannot demote the last administrator"));
        }
        state.hub.access_changed(id);
    }
    if req.grants.is_some() || req.routines.is_some() {
        let grants = match req.grants {
            Some(g) => g,
            None => db::user_grants(&state.db, id).await?,
        };
        let routines = match req.routines {
            Some(r) => r,
            None => db::user_routine_homes(&state.db, id).await?,
        };
        save_grants(&state, id, &grants, &routines).await?;
    }
    if let Some(on) = req.notifications {
        db::update_user_notifications(&state.db, id, on).await?;
    }
    if let Some(password) = req.password {
        auth::validate_password(&password)?;
        let hash = auth::hash_password(password).await?;
        db::update_user_password(&state.db, id, &hash).await?;
        // A password reset signs the user out everywhere.
        db::delete_user_sessions(&state.db, id, None).await?;
    }
    state
        .hub
        .log("auth", "info", None, Some(&admin.username), crate::text!("Utilisateur « {0} » modifié", "User “{0}” changed", "Usuario «{0}» modificado", user.username), None)
        .await;
    let updated = db::user_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("user not found"))?;
    Ok(Json(user_details(&state, &updated).await?))
}

#[derive(Deserialize)]
pub(super) struct PhoneUpdate {
    #[serde(default)]
    pub notifications: Option<bool>,
    /// `null`: it no longer tells whether its owner is home.
    #[serde(default, deserialize_with = "given")]
    pub presence: Option<Option<PresenceSetting>>,
}

#[derive(Deserialize)]
pub(super) struct PresenceSetting {
    #[serde(default)]
    pub address: Option<String>,
    /// Minutes.
    #[serde(default)]
    pub away_after: Option<i64>,
}

/// Tells `null` from a field left out.
fn given<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(d).map(Some)
}

/// Switches the notifications of a phone off, or on again, and chooses whether it tells its owner
/// is home (administrators); its owner may change both back on the phone.
pub(super) async fn set_phone(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path((id, session)): Path<(i64, i64)>,
    Json(req): Json<PhoneUpdate>,
) -> ApiResult<Json<UserDetails>> {
    let user = db::user_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("user not found"))?;
    let session = db::session_by_id(&state.db, session).await?.filter(|s| s.user_id == id).ok_or_else(|| ApiError::not_found("phone not found"))?;
    if let Some(on) = req.notifications {
        if !db::enable_push_phone(&state.db, id, session.id, on).await? {
            return Err(ApiError::conflict(crate::text!(
                "les notifications s'activent d'abord sur le téléphone",
                "the notifications are first turned on on the phone",
                "las notificaciones se activan primero en el teléfono"
            )));
        }
    }
    match req.presence {
        Some(Some(p)) => crate::presence::turn_on(&state, &session, &user.username, p.address.as_deref(), p.away_after).await?,
        Some(None) => crate::presence::turn_off(&state, session.id).await?,
        None => {}
    }
    Ok(Json(user_details(&state, &user).await?))
}

/// Whether this phone tells its owner is home, and what it needs to know it.
#[derive(Serialize)]
pub(super) struct PhonePresenceView {
    pub phone: Option<PhonePresence>,
    /// Where this server is on the home network, when known: a phone that reaches it there is home.
    pub lan_url: Option<String>,
    /// What this server answers there at `/media/instance`: another one is not it.
    pub instance: String,
    /// The point chosen on the map for the home, for the phones that watch a zone (if this user
    /// sees the home).
    pub place: Option<HomePlace>,
}

#[derive(Serialize)]
pub(super) struct HomePlace {
    pub latitude: f64,
    pub longitude: f64,
}

async fn home_place(state: &AppState, user: &AuthUser) -> ApiResult<Option<HomePlace>> {
    let Some(id) = db::home_installation(&state.db).await? else { return Ok(None) };
    if Access::of(&state.db, user).await?.view(id).is_err() {
        return Ok(None);
    }
    Ok(db::installation_by_id(&state.db, id).await?.and_then(|i| i.pin()).map(|(latitude, longitude)| HomePlace { latitude, longitude }))
}

async fn presence_view(state: &AppState, user: &AuthUser, session: i64) -> ApiResult<Json<PhonePresenceView>> {
    Ok(Json(PhonePresenceView {
        phone: db::presence_phone(&state.db, session).await?.as_ref().map(PhonePresence::from),
        lan_url: super::media::own_lan_base(state).await,
        instance: super::media::instance().await,
        place: home_place(state, user).await?,
    }))
}

/// The device session of this phone: an access token has none.
async fn own_session(state: &AppState, user: &AuthUser) -> ApiResult<db::Session> {
    if user.token_id.is_some() {
        return Err(ApiError::forbidden("an access token is not a phone"));
    }
    db::session_by_id(&state.db, user.session_id).await?.ok_or_else(|| ApiError::unauthorized("signed out"))
}

pub(super) async fn phone_presence(State(state): State<AppState>, user: AuthUser, headers: axum::http::HeaderMap) -> ApiResult<Json<PhonePresenceView>> {
    let session = own_session(&state, &user).await?;
    super::media::learn(&state, &headers).await;
    presence_view(&state, &user, session.id).await
}

/// Looked for where this request comes from, when it comes from the home network.
pub(super) async fn set_phone_presence(
    State(state): State<AppState>,
    user: AuthUser,
    connect: Option<axum::Extension<axum::extract::ConnectInfo<std::net::SocketAddr>>>,
    headers: axum::http::HeaderMap,
) -> ApiResult<Json<PhonePresenceView>> {
    let session = own_session(&state, &user).await?;
    let here = crate::presence::home_address(&auth::client_ip(&headers, connect.map(|c| c.0 .0.ip()))).map(|ip| ip.to_string());
    crate::presence::turn_on(&state, &session, &user.username, here.as_deref(), None).await?;
    presence_view(&state, &user, session.id).await
}

/// This phone says whether it is home (its app checks it when the network changes).
pub(super) async fn report_phone_presence(State(state): State<AppState>, user: AuthUser, Json(report): Json<crate::presence::Report>) -> ApiResult<Json<PhonePresenceView>> {
    let session = own_session(&state, &user).await?;
    if !crate::presence::report(&state, &session, &user.username, &report).await? {
        return Err(ApiError::not_found("this phone does not tell whether its owner is home"));
    }
    presence_view(&state, &user, session.id).await
}

pub(super) async fn delete_phone_presence(State(state): State<AppState>, user: AuthUser) -> ApiResult<StatusCode> {
    crate::presence::turn_off(&state, own_session(&state, &user).await?.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn delete_user(State(state): State<AppState>, AdminUser(admin): AdminUser, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    let user = db::user_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("user not found"))?;
    if user.id == admin.id {
        return Err(ApiError::bad_request("you cannot delete your own account"));
    }
    if !db::delete_user_keeping_an_admin(&state.db, id).await? {
        return Err(ApiError::bad_request("cannot delete the last administrator"));
    }
    state
        .hub
        .log("auth", "info", None, Some(&admin.username), crate::text!("Utilisateur « {0} » supprimé", "User “{0}” deleted", "Usuario «{0}» eliminado", user.username), None)
        .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(super) struct WebThemeChange {
    /// One of [`db::WEB_THEMES`], or null for the original theme.
    pub theme: Option<String>,
}

pub(super) async fn change_web_theme(State(state): State<AppState>, user: AuthUser, Json(req): Json<WebThemeChange>) -> ApiResult<StatusCode> {
    let theme = match req.theme.as_deref() {
        None | Some("") | Some("original") => None,
        Some(t) if db::WEB_THEMES.contains(&t) => Some(t),
        Some(_) => {
            return Err(ApiError::bad_request(crate::text!(
                "thème attendu : original, classic, breezone, aurora, graphite, laiton, encre, marine ou azur",
                "theme expected: original, classic, breezone, aurora, graphite, laiton, encre, marine or azur",
                "tema esperado: original, classic, breezone, aurora, graphite, laiton, encre, marine o azur"
            )))
        }
    };
    db::update_user_web_theme(&state.db, user.id, theme).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(super) struct NewsQuery {
    /// Every version up to the one running, not only those not seen yet.
    #[serde(default)]
    pub all: bool,
}

/// What is new since the user last looked (`?all=true`: everything up to now). A user who never
/// saw any (one brought by a configuration file) has none to catch up on.
pub(super) async fn news(State(state): State<AppState>, user: AuthUser, axum::extract::Query(q): axum::extract::Query<NewsQuery>) -> ApiResult<Json<Value>> {
    let current = crate::update::current_version();
    let seen = db::user_by_id(&state.db, user.id).await?.and_then(|u| u.news_seen).map(|s| crate::update::Version::parse(&s).unwrap_or(current));
    let releases = if q.all {
        crate::news::between(crate::news::all(), None, &current, crate::i18n::current())
    } else {
        crate::news::between(crate::news::all(), Some(&seen.unwrap_or(current)), &current, crate::i18n::current())
    };
    Ok(Json(json!({ "version": env!("CARGO_PKG_VERSION"), "releases": releases })))
}

/// The news up to the version running have been seen.
pub(super) async fn news_seen(State(state): State<AppState>, user: AuthUser) -> ApiResult<StatusCode> {
    db::update_user_news_seen(&state.db, user.id, env!("CARGO_PKG_VERSION")).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(super) struct FirstStepsChange {
    pub hidden: bool,
}

/// Hides (or shows again) the « Premiers pas » card of the user.
pub(super) async fn change_first_steps(State(state): State<AppState>, user: AuthUser, Json(req): Json<FirstStepsChange>) -> ApiResult<StatusCode> {
    db::update_user_first_steps_hidden(&state.db, user.id, req.hidden).await?;
    Ok(StatusCode::NO_CONTENT)
}
