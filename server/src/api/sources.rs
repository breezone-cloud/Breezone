//! Sources of devices (ADR 0013), for administrators: a piece of hardware read by a driver (a
//! Shelly at 192.168.1.40…). Its devices show in `/api/devices`.

use crate::auth::AdminUser;
use crate::db;
use crate::drivers::{DriverInfo, SourceStatus};
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The drivers this server has, with their configuration form.
pub(super) async fn drivers(_admin: AdminUser) -> Json<Vec<DriverInfo>> {
    Json(crate::drivers::available())
}

#[derive(Serialize)]
pub(super) struct SourceView {
    pub id: i64,
    pub driver: String,
    pub name: String,
    pub config: Value,
    pub enabled: bool,
    pub created_at: i64,
    pub status: SourceStatus,
    /// Devices it provides now.
    pub devices: usize,
}

async fn view(state: &AppState, s: db::Source) -> SourceView {
    let devices = state.drivers.device_count(s.id).await;
    SourceView {
        status: state.drivers.status(s.id).await.unwrap_or_default(),
        config: serde_json::from_str(&s.config).unwrap_or(Value::Null),
        devices,
        id: s.id,
        driver: s.driver,
        name: s.name,
        enabled: s.enabled,
        created_at: s.created_at,
    }
}

pub(super) async fn list(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<Json<Vec<SourceView>>> {
    let mut out = vec![];
    // The sources holding what other nodes share are set in Settings › Servers; the browsers that
    // play come and go by themselves; the phones that tell who is home are set with their owner,
    // in Settings › Users.
    let phones: Vec<i64> = db::presence_phones(&state.db).await?.into_iter().filter_map(|p| p.source_id).collect();
    let elsewhere = |s: &db::Source| s.driver == crate::node_devices::NODE_DRIVER || s.driver == crate::web_players::PLAYER_DRIVER || phones.contains(&s.id);
    for s in db::list_sources(&state.db).await?.into_iter().filter(|s| !elsewhere(s)) {
        out.push(view(&state, s).await);
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
pub(super) struct SourceInput {
    pub driver: String,
    pub name: String,
    #[serde(default)]
    pub config: Value,
    #[serde(default = "enabled")]
    pub enabled: bool,
}

fn enabled() -> bool {
    true
}

/// The password fields of a driver's form, taken out of its configuration: they go to the
/// source's secret, encrypted (an empty one is not given: the one kept stays).
fn split_secrets(driver: &str, config: &Value) -> (Value, serde_json::Map<String, Value>) {
    let fields: Vec<&str> =
        crate::drivers::available().into_iter().find(|d| d.id == driver).map(|d| d.config.iter().filter(|f| f.kind == "password").map(|f| f.name).collect()).unwrap_or_default();
    let mut config = config.clone();
    let mut secrets = serde_json::Map::new();
    if let Some(o) = config.as_object_mut() {
        for f in fields {
            if let Some(v) = o.remove(f).filter(|v| v.as_str().is_some_and(|s| !s.is_empty())) {
                secrets.insert(f.into(), v);
            }
        }
    }
    (config, secrets)
}

/// The values of the configuration Breezone gives the module itself (`fills` of its manifest): the
/// home's place when the form leaves it empty, this server's time zone.
async fn placed(state: &AppState, driver: &str, mut config: Value) -> Value {
    let Some(fills) = crate::modules::manifest(driver).map(|m| &m.fills).filter(|f| !f.is_empty()) else { return config };
    let Some(o) = config.as_object_mut() else { return config };
    let place = if fills.values().any(|f| f.starts_with("home.")) { state.weather.place(None).await } else { None };
    for (key, from) in fills {
        let missing = o.get(key).is_none_or(|v| v.is_null() || v.as_str().is_some_and(|s| s.trim().is_empty()));
        let value = match from.as_str() {
            "server.timezone" => Some(Value::from(state.cfg.timezone.name())),
            "home.latitude" if missing => place.as_ref().map(|p| Value::from(p.lat)),
            "home.longitude" if missing => place.as_ref().map(|p| Value::from(p.lon)),
            _ => None,
        };
        if let Some(v) = value {
            o.insert(key.clone(), v);
        }
    }
    config
}

/// The secret of a source with the passwords given put in (the others kept).
fn merged_secret(state: &AppState, current: Option<&str>, given: &serde_json::Map<String, Value>) -> Option<String> {
    let mut secret: serde_json::Map<String, Value> =
        current.and_then(|s| crate::crypto::decrypt(&state.data_key, s)).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    secret.extend(given.clone());
    (!secret.is_empty()).then(|| Value::Object(secret).to_string())
}

/// Checks the driver and its configuration (with its secret); returns the trimmed name and the
/// configuration text.
async fn checked(input: &SourceInput, secret: Option<&str>) -> ApiResult<(String, String)> {
    // The Netatmo and EZVIZ modules come with their account: only their name and whether they run
    // change here.
    if !crate::accounts::comes_with_account(&input.driver) || !crate::accounts::is_cloud(&input.driver) {
        crate::modules::open_source(&input.driver, None, &input.config, secret).await.map_err(ApiError::bad_request)?;
    }
    let name: String = input.name.trim().chars().take(60).collect();
    if name.is_empty() {
        return Err(ApiError::bad_request(crate::text!("le nom est vide", "the name is empty", "el nombre está vacío")));
    }
    Ok((name, input.config.to_string()))
}

/// The configuration given, with the choices made on its devices (links, own, ignored) kept when
/// it does not say them: the form of a module only knows its address.
fn with_choices(config: &str, current: &str) -> String {
    let (Ok(Value::Object(mut next)), Ok(Value::Object(before))) = (serde_json::from_str(config), serde_json::from_str::<Value>(current)) else { return config.to_string() };
    for key in ["links", "own", "ignored"] {
        if let (false, Some(v)) = (next.contains_key(key), before.get(key)) {
            next.insert(key.into(), v.clone());
        }
    }
    Value::Object(next).to_string()
}

/// Reads the source at once, so that the answer already tells whether it answers.
async fn polled(state: &AppState, id: i64) -> ApiResult<SourceView> {
    state.drivers.reload().await?;
    state.drivers.poll(id).await;
    crate::companions::add(state, crate::i18n::current()).await?;
    let s = db::source_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("source not found"))?;
    Ok(view(state, s).await)
}

pub(super) async fn create(State(state): State<AppState>, _admin: AdminUser, Json(input): Json<SourceInput>) -> ApiResult<(StatusCode, Json<SourceView>)> {
    if crate::accounts::comes_with_account(&input.driver) {
        return Err(ApiError::bad_request("ce module s'ajoute en connectant son compte (Réglages › Modules)"));
    }
    let signs_in = crate::modules::manifest(&input.driver).is_some_and(|m| m.config.iter().any(|f| f.kind == "password"));
    let id = add(&state, input, None).await?;
    let source = polled(&state, id).await?;
    // It answered and refuses the password, the key or the rights given: nothing is kept, so that
    // the form says why and is sent again. Off or out of reach, it is kept and read later.
    if signs_in && source.status.state == "error" {
        db::delete_source(&state.db, id).await?;
        state.drivers.reload().await?;
        let why = source.status.last_error.unwrap_or_else(|| crate::text!("l'appareil refuse", "the device refuses", "el dispositivo rechaza"));
        return Err(ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, why).with_detail("code", "refused"));
    }
    Ok((StatusCode::CREATED, Json(source)))
}

/// Checks a source and keeps it (not read yet: see `polled`). `paired`: what its pairing gave, for
/// the modules added that way. Gives its id.
pub(super) async fn add(state: &AppState, input: SourceInput, paired: Option<&str>) -> ApiResult<i64> {
    let input = SourceInput { config: placed(state, &input.driver, input.config.clone()).await, ..input };
    let (config, given) = split_secrets(&input.driver, &input.config);
    let secret = paired.map(str::to_string).or_else(|| merged_secret(state, None, &given));
    let driver = input.driver.clone();
    let (name, config) = checked(&SourceInput { config, ..input }, secret.as_deref()).await?;
    let id = db::insert_source(&state.db, &driver, &name, &config).await?;
    if let Some(s) = secret {
        db::set_source_secret(&state.db, id, Some(&crate::crypto::encrypt(&state.data_key, &s))).await?;
    }
    Ok(id)
}

pub(super) async fn update(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>, Json(input): Json<SourceInput>) -> ApiResult<Json<SourceView>> {
    let current = db::source_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("source not found"))?;
    if current.driver != input.driver {
        return Err(ApiError::bad_request("the driver of a source cannot change"));
    }
    let input = SourceInput { config: placed(&state, &input.driver, input.config.clone()).await, ..input };
    let (config, given) = split_secrets(&input.driver, &input.config);
    let secret = if given.is_empty() { None } else { merged_secret(&state, current.secret.as_deref(), &given) };
    let kept = current.secret.as_deref().and_then(|s| crate::crypto::decrypt(&state.data_key, s));
    let (name, config) = checked(&SourceInput { config, ..input }, secret.as_deref().or(kept.as_deref())).await?;
    let config = with_choices(&config, &current.config);
    db::update_source(&state.db, id, &name, &config, input.enabled).await?;
    if let Some(s) = secret {
        db::set_source_secret(&state.db, id, Some(&crate::crypto::encrypt(&state.data_key, &s))).await?;
    }
    Ok(Json(polled(&state, id).await?))
}

/// Removes the source and its devices, after what its module does then (a HomeKit accessory is
/// unpaired from Breezone, so that it can be paired again).
pub(super) async fn delete(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    if let Some(source) = db::source_by_id(&state.db, id).await? {
        let forgets = crate::modules::manifest(&source.driver).is_some_and(|m| m.optional_calls.iter().any(|c| c == "forget"));
        if forgets && crate::modules::installed_dir(&source.driver).is_some() {
            // The module tells its hardware to forget Breezone (its own source, opened for that).
            if let Some(driver) = state.drivers.driver(id).await {
                if let Err(e) = tokio::time::timeout(std::time::Duration::from_secs(20), driver.forget())
                    .await
                    .unwrap_or_else(|_| Err(crate::drivers::DriverError::Unreachable("no answer".into())))
                {
                    tracing::warn!("source {id}: the hardware may still know Breezone: {e}");
                }
            }
        }
    }
    if !db::delete_source(&state.db, id).await? {
        return Err(ApiError::not_found("source not found"));
    }
    state.drivers.reload().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub(super) struct PairingInput {
    pub step: String,
    #[serde(default)]
    pub input: Value,
    /// The name of the source, once added.
    #[serde(default)]
    pub name: String,
}

/// A step of the appairage of a module (its manifest's `pairing`): `204` while it goes on, the
/// source added (`201`) once done.
pub(super) async fn pairing(State(state): State<AppState>, _admin: AdminUser, Path(module): Path<String>, Json(input): Json<PairingInput>) -> ApiResult<axum::response::Response> {
    use axum::response::IntoResponse;
    let (config, secret, default) = match crate::modules::pair(&module, input.step, input.input).await? {
        crate::modules::Paired::Done { config, secret, name } => (config, secret, name),
        crate::modules::Paired::Waiting(message) => return Err(ApiError::new(StatusCode::CONFLICT, message).with_detail("code", "button")),
        crate::modules::Paired::Next => return Ok(StatusCode::NO_CONTENT.into_response()),
    };
    let name: String = input.name.trim().chars().take(60).collect();
    let encrypted = crate::crypto::encrypt(&state.data_key, &secret);
    let stored = async {
        let id = db::insert_source(&state.db, &module, if name.is_empty() { &default } else { &name }, &config.to_string()).await?;
        db::set_source_secret(&state.db, id, Some(&encrypted)).await?;
        Ok::<i64, sqlx::Error>(id)
    }
    .await;
    match stored {
        Ok(id) => Ok((StatusCode::CREATED, Json(polled(&state, id).await?)).into_response()),
        Err(e) => {
            // Paired but not kept: the hardware forgets Breezone, to be paired again.
            #[cfg(feature = "wasm")]
            if let (Some(m), Some(dir)) = (crate::modules::manifest(&module).filter(|m| m.optional_calls.iter().any(|c| c == "forget")), crate::modules::installed_dir(&module)) {
                if let Ok(loaded) = crate::modules::wasm::loaded(m, &dir).await {
                    let _ = loaded.forget(&config, Some(&secret)).await;
                }
            }
            #[cfg(not(feature = "wasm"))]
            let _ = (config, secret);
            Err(e.into())
        }
    }
}

/// Reads the source now (« Tester » / « Actualiser »).
pub(super) async fn refresh(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>) -> ApiResult<Json<SourceView>> {
    db::source_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("source not found"))?;
    Ok(Json(polled(&state, id).await?))
}

#[derive(Serialize)]
pub(super) struct LocateView {
    #[serde(flatten)]
    pub source: SourceView,
    #[serde(flatten)]
    pub located: crate::drivers::Located,
}

/// Looks for the source's hardware on the network by its identity (« Rechercher »), and follows it
/// if its address changed.
pub(super) async fn locate(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>) -> ApiResult<Json<LocateView>> {
    let source = db::source_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("source not found"))?;
    if super::matter::is_driver(&source.driver) {
        let moved = super::matter::relocate(&state, &source).await?;
        let located = crate::drivers::Located { identified: false, seen: None, moved };
        return Ok(Json(LocateView { source: polled(&state, id).await?, located }));
    }
    let located = state.drivers.locate(id, state.cfg.scan_subnet.as_deref(), state.cfg.scan_port).await.map_err(ApiError::bad_request)?;
    Ok(Json(LocateView { source: polled(&state, id).await?, located }))
}

#[derive(Deserialize, Default)]
pub(super) struct ScanInput {
    #[serde(default)]
    pub subnet: Option<String>,
}

#[derive(Serialize)]
pub(super) struct FoundProduct {
    #[serde(flatten)]
    pub product: crate::discovery::Product,
    /// Already in Breezone: an installation (Airzone) or a source with this address or id.
    pub added: bool,
}

/// The modules of the library not installed whose hardware the scan looks for too: those with
/// devices, HTTP or mDNS hints, and a version that works here (the index kept for the day, not read again).
async fn candidates(state: &AppState) -> Vec<crate::discovery::Candidate> {
    let Ok(indexes) = state.library.indexes(&state.db, false).await else { return vec![] };
    let host = crate::capabilities::Host::local();
    let fits = |a: &str| crate::modules::manifest(a).is_some();
    let mut out: Vec<crate::discovery::Candidate> = vec![];
    for (repo, index) in indexes {
        let Ok(index) = index else { continue };
        for entry in &index.modules {
            if crate::modules::manifest(&entry.id).is_some() || out.iter().any(|c| c.id == entry.id) {
                continue;
            }
            let Some(best) = entry.best(&host, env!("CARGO_PKG_VERSION"), &fits) else { continue };
            let m = &best.manifest;
            if !m.has(crate::modules::manifest::Role::Driver) || (m.discovery.http.is_empty() && m.discovery.mdns.is_empty() && m.discovery.udp.is_empty()) {
                continue;
            }
            out.push(crate::discovery::Candidate {
                id: crate::discovery::interned(&m.id),
                name: m.name.fr.clone(),
                hints: m.discovery.http.clone(),
                mdns: m.discovery.mdns.clone(),
                udp: m.discovery.udp.clone(),
                traits: crate::discovery::trait_names(m),
                install: crate::discovery::Install { repository: repo.id, repository_name: repo.name.clone(), official: repo.official, version: m.version.clone() },
            });
        }
    }
    out
}

/// Every supported product on the network (Airzone WebServers, Shelly…), identified down to the
/// model, and whether each one is already added; the hardware of the modules of the library not
/// installed is found too, with where to install its module from.
pub(super) async fn scan(State(state): State<AppState>, _admin: AdminUser, body: Option<Json<ScanInput>>) -> ApiResult<Json<Value>> {
    let req = body.map(|Json(b)| b).unwrap_or_default();
    let subnet = match req.subnet.filter(|s| !s.trim().is_empty()) {
        Some(s) => Some(s),
        None => crate::discovery::global_subnet(&state.db, state.cfg.scan_subnet.as_deref()).await,
    }
    .ok_or_else(|| ApiError::bad_request("indiquez le réseau à analyser, par exemple 192.168.1.0/24"))?;
    let started = std::time::Instant::now();
    let candidates = candidates(&state).await;
    let quiet = state.drivers.quiet_hosts().await;
    let (products, matter) = tokio::join!(crate::discovery::scan_products(&subnet, state.cfg.scan_port, &quiet, &candidates), super::matter::product());
    let mut products = products.map_err(ApiError::bad_request)?;
    // The Matter server of the installation does not listen on the local network. Open to it, it
    // was found there already.
    products.extend(matter.filter(|m| !products.iter().any(|p| p.driver == m.driver)));
    let installations = db::list_installations(&state.db).await?;
    let sources = db::list_sources(&state.db).await?;
    let mac = |m: &Option<String>| m.as_deref().map(crate::cloud::normalize_mac);
    let found: Vec<FoundProduct> = products
        .into_iter()
        .map(|p| {
            let added = match p.driver {
                "airzone" => installations.iter().any(|i| i.host == p.host || (p.mac.is_some() && mac(&i.mac) == mac(&p.mac))),
                driver => sources.iter().any(|s| {
                    let config: Value = serde_json::from_str(&s.config).unwrap_or(Value::Null);
                    s.driver == driver
                        && (config["host"] == p.host.as_str()
                            || (super::matter::is_driver(driver) && [config["host"].as_str().unwrap_or_default(), &p.host].into_iter().all(super::matter::is_here))
                            || p.device_id.as_deref().zip(config["device_id"].as_str()).is_some_and(|(a, b)| crate::drivers::same_hardware(driver, a, b)))
                }),
            };
            FoundProduct { product: p, added }
        })
        .collect();
    Ok(Json(serde_json::json!({ "subnet": subnet, "duration_ms": started.elapsed().as_millis() as u64, "products": once(found) })))
}

/// A WebServer reached at two addresses (Wi-Fi and cable) is told once: the one already added, else
/// the first. Only by the MAC it gives itself: behind a repeater, the network gives the same one to
/// several devices.
fn once(found: Vec<FoundProduct>) -> Vec<FoundProduct> {
    let mac = |f: &FoundProduct| f.product.mac.as_deref().filter(|_| f.product.driver == "airzone").map(crate::cloud::normalize_mac);
    let mut out: Vec<FoundProduct> = vec![];
    for f in found {
        match out.iter_mut().find(|o| mac(o).is_some() && mac(o) == mac(&f)) {
            Some(kept) if f.added && !kept.added => *kept = f,
            Some(_) => {}
            None => out.push(f),
        }
    }
    out
}

#[derive(Debug, Serialize)]
pub(super) struct SceneView {
    pub source_id: i64,
    pub id: String,
    pub name: String,
    /// The room of the module's app it belongs to.
    pub room: Option<String>,
    /// The devices it sets.
    pub device_ids: Vec<i64>,
}

/// The scenes of the modules that have some (Hue), with the devices they set. A module that does
/// not answer is left out.
pub(super) async fn scenes(State(state): State<AppState>, _user: crate::auth::AuthUser) -> ApiResult<Json<Vec<SceneView>>> {
    let ids = db::source_device_ids(&state.db).await?;
    let mut out = vec![];
    for source in db::list_sources(&state.db).await?.into_iter().filter(|s| s.enabled) {
        let Some(driver) = state.drivers.driver(source.id).await else { continue };
        let Ok(scenes) = driver.scenes().await else { continue };
        out.extend(scenes.into_iter().map(|s| SceneView {
            source_id: source.id,
            device_ids: s.references.iter().filter_map(|r| ids.get(&format!("{}/{r}", source.id)).copied()).collect(),
            id: s.id,
            name: s.name,
            room: s.room,
        }));
    }
    Ok(Json(out))
}

/// Activates a scene of a module (administrators, as for the other devices of modules).
pub(super) async fn activate_scene(State(state): State<AppState>, _admin: AdminUser, Path((source_id, scene)): Path<(i64, String)>) -> ApiResult<StatusCode> {
    state.drivers.activate_scene(source_id, &scene).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Serialize)]
pub(super) struct RoomsTaken {
    /// Rooms created in Breezone.
    pub created: Vec<String>,
    /// Devices put in a room (those already in one stay where they are).
    pub placed: usize,
}

/// Takes the rooms of the module's own app (Hue): the missing ones are created, by name, and the
/// devices not in a room yet go in theirs.
pub(super) async fn take_rooms(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>) -> ApiResult<Json<RoomsTaken>> {
    let driver = state.drivers.driver(id).await.ok_or_else(|| ApiError::not_found("source not found"))?;
    let rooms = driver.rooms().await?;
    let ids = db::source_device_ids(&state.db).await?;
    let mut existing = db::list_rooms(&state.db).await?;
    let mut taken = RoomsTaken { created: vec![], placed: 0 };
    for room in rooms {
        let mut devices = vec![];
        for r in &room.references {
            if let Some(device) = match ids.get(&format!("{id}/{r}")) {
                Some(d) => db::device_by_id(&state.db, *d).await?,
                None => None,
            } {
                devices.push(device);
            }
        }
        if devices.is_empty() {
            continue;
        }
        let name = room.name.trim();
        let room_id = match existing.iter().find(|e| e.name.trim().to_lowercase() == name.to_lowercase()) {
            Some(e) => e.id,
            None => {
                let created = db::insert_room(&state.db, name, existing.len() as i64).await?;
                taken.created.push(created.name.clone());
                let id = created.id;
                existing.push(created);
                id
            }
        };
        for d in devices.into_iter().filter(|d| d.room_id.is_none()) {
            db::update_device(&state.db, d.id, d.name.as_deref(), Some(room_id), d.position).await?;
            taken.placed += 1;
        }
    }
    Ok(Json(taken))
}

#[derive(Deserialize)]
pub(super) struct KeyInput {
    pub key: String,
}

#[derive(Serialize)]
pub(super) struct KeyView {
    /// The hardware accepts the key: its extra data shows from now on.
    pub accepted: bool,
}

/// Gives a module the key of its maker that unlocks more data (the measures of each room of a
/// Renson Healthbox). The hardware keeps the key; it is not stored nor logged here.
pub(super) async fn unlock(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>, Json(input): Json<KeyInput>) -> ApiResult<Json<KeyView>> {
    let key = input.key.trim();
    if key.is_empty() || key.len() > 200 {
        return Err(ApiError::bad_request("clé invalide"));
    }
    let driver = state.drivers.driver(id).await.ok_or_else(|| ApiError::not_found("source not found"))?;
    let accepted = driver.unlock(key).await?;
    if accepted {
        state.drivers.poll(id).await;
    }
    Ok(Json(KeyView { accepted }))
}

/// What a module's hardware says about itself, raw (the database of a HomeKit accessory…), with
/// what Breezone reads of it: to understand how a model behaves. No secret is in it.
pub(super) async fn diagnostic(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let source = db::source_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("source not found"))?;
    let driver = state.drivers.driver(id).await.ok_or_else(|| ApiError::not_found("source not configured"))?;
    let hardware = driver.diagnostic().await?;
    let read = driver.read().await?;
    let described = driver.describe().await?;
    Ok(Json(serde_json::json!({
        "breezone": env!("CARGO_PKG_VERSION"),
        "driver": source.driver,
        "model": described.model,
        "firmware": described.firmware,
        "devices": described.devices,
        "states": read,
        "hardware": hardware,
    })))
}

/// A device of a local module a device of the cloud can be the twin of.
#[derive(Serialize)]
pub(super) struct LocalChoice {
    pub source_id: i64,
    pub reference: String,
    /// Its name in Breezone.
    pub name: String,
    pub kind: String,
    /// Its module.
    pub source: String,
}

#[derive(Serialize)]
pub(super) struct TwinsView {
    pub devices: Vec<crate::drivers::CloudDevice>,
    pub locals: Vec<LocalChoice>,
}

/// What became of each device of a module (its own, the twin of a local one, ignored) with its
/// last reading, and for a cloud module the local devices it may be linked to.
pub(super) async fn twins(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>) -> ApiResult<Json<TwinsView>> {
    let source = db::source_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("source not found"))?;
    if !crate::accounts::is_cloud(&source.driver) {
        return Ok(Json(TwinsView { devices: state.drivers.cloud_view(id).await, locals: vec![] }));
    }
    let names: std::collections::HashMap<String, String> = db::list_devices(&state.db).await?.into_iter().filter_map(|d| Some((d.source_ref, d.name?))).collect();
    let sources: std::collections::HashMap<i64, String> = db::list_sources(&state.db).await?.into_iter().map(|s| (s.id, s.name)).collect();
    // The devices another node shares belong to another home: never offered.
    let locals = state
        .drivers
        .twin_choices(id)
        .await
        .into_iter()
        .map(|(source_id, d)| LocalChoice {
            name: names.get(&format!("{source_id}/{}", d.reference)).cloned().unwrap_or_else(|| d.name.clone()),
            source: sources.get(&source_id).cloned().unwrap_or_default(),
            source_id,
            reference: d.reference,
            kind: d.kind,
        })
        .collect();
    Ok(Json(TwinsView { devices: state.drivers.cloud_view(id).await, locals }))
}

#[derive(Deserialize)]
pub(super) struct TwinInput {
    /// The device of the cloud module.
    pub reference: String,
    /// "auto" (found by its name) | "link" | "own" | "ignore"
    pub choice: String,
    /// For "link": the local device it is.
    pub source_id: Option<i64>,
    pub local: Option<String>,
}

/// Chooses what a device of a module is: ignored or not; for a cloud module, also the twin of a
/// local device, a device of its own, or back to what its name finds.
pub(super) async fn set_twin(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>, Json(input): Json<TwinInput>) -> ApiResult<Json<TwinsView>> {
    let source = db::source_by_id(&state.db, id).await?.ok_or_else(|| ApiError::not_found("source not found"))?;
    if !crate::accounts::is_cloud(&source.driver) && !matches!(input.choice.as_str(), "auto" | "ignore") {
        return Err(ApiError::bad_request("choice: auto or ignore"));
    }
    let mut config: serde_json::Map<String, Value> = serde_json::from_str(&source.config).unwrap_or_default();
    let r = input.reference.as_str();
    let list = |config: &mut serde_json::Map<String, Value>, key: &str, add: bool| {
        let mut items: Vec<Value> = config.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
        items.retain(|v| v.as_str() != Some(r));
        if add {
            items.push(Value::from(r));
        }
        config.insert(key.into(), Value::Array(items));
    };
    let mut links = config.get("links").and_then(Value::as_object).cloned().unwrap_or_default();
    links.remove(r);
    list(&mut config, "own", input.choice == "own");
    list(&mut config, "ignored", input.choice == "ignore");
    match input.choice.as_str() {
        "link" => {
            let (Some(source_id), Some(local)) = (input.source_id, input.local.clone()) else {
                return Err(ApiError::bad_request("l'appareil local à relier est requis"));
            };
            if !state.drivers.twin_choices(id).await.iter().any(|(sid, d)| *sid == source_id && d.reference == local) {
                return Err(ApiError::bad_request("cet appareil n'est pas un appareil local de cette maison"));
            }
            links.insert(r.into(), serde_json::json!({ "source_id": source_id, "reference": local }));
        }
        "auto" | "own" | "ignore" => {}
        _ => return Err(ApiError::bad_request("choice: auto, link, own or ignore")),
    }
    config.insert("links".into(), Value::Object(links));
    db::update_source(&state.db, id, &source.name, &Value::Object(config).to_string(), source.enabled).await?;
    state.drivers.reload().await?;
    state.drivers.poll(id).await;
    twins(State(state), AdminUser(_admin.0), Path(id)).await
}

#[cfg(test)]
mod tests {
    use super::{once, FoundProduct};

    #[test]
    fn a_webserver_at_two_addresses_is_told_once() {
        let at = |driver: &'static str, host: &str, mac: Option<&str>, added: bool| FoundProduct {
            product: crate::discovery::Product {
                brand: driver,
                driver,
                model: String::new(),
                host: host.into(),
                port: 1,
                mac: mac.map(String::from),
                device_id: None,
                firmware: None,
                note: None,
                supported: true,
                flags: 0,
                install: None,
            },
            added,
        };
        let hosts = |l: Vec<FoundProduct>| once(l).into_iter().map(|f| f.product.host).collect::<Vec<_>>();
        let (one, other) = (Some("AA:BB:CC:00:00:01"), Some("aabbcc000002"));
        assert_eq!(hosts(vec![at("airzone", "a", one, false), at("airzone", "b", other, false), at("airzone", "c", Some("aabbcc000001"), false)]), ["a", "b"]);
        assert_eq!(hosts(vec![at("airzone", "a", one, false), at("airzone", "c", one, true)]), ["c"], "the one already added is kept");
        assert_eq!(hosts(vec![at("airzone", "a", None, false), at("airzone", "b", None, false)]), ["a", "b"], "nothing tells they are the same");
        assert_eq!(hosts(vec![at("shelly", "a", one, false), at("shelly", "b", one, false)]), ["a", "b"], "behind a repeater");
    }

    #[test]
    fn the_form_of_a_module_keeps_the_choices_made_on_its_devices() {
        let kept = super::with_choices(r#"{"host":"10.0.0.2"}"#, r#"{"host":"10.0.0.1","ignored":["gas"]}"#);
        assert_eq!(serde_json::from_str::<serde_json::Value>(&kept).unwrap(), serde_json::json!({"host": "10.0.0.2", "ignored": ["gas"]}));
    }
}

// ---------------------------------------------------------------------------------------
// Schedules of the hardware (`schedule.hardware`)
// ---------------------------------------------------------------------------------------

/// "HH:MM"
fn valid_time(t: &str) -> bool {
    t.split_once(':').is_some_and(|(h, m)| h.len() == 2 && m.len() == 2 && h.parse::<u8>().is_ok_and(|h| h < 24) && m.parse::<u8>().is_ok_and(|m| m < 60))
}

/// A schedule as the hardware will get it: a name, days, a time, devices of the source that have
/// the trait, an action of it with its parameters (and those of its end) as the catalog says.
async fn check_schedule(state: &AppState, source_id: i64, s: &mut crate::drivers::Schedule) -> ApiResult<()> {
    s.name = s.name.trim().chars().take(40).collect();
    if s.name.is_empty() {
        return Err(ApiError::bad_request("le nom est requis"));
    }
    s.days.sort_unstable();
    s.days.dedup();
    if s.days.is_empty() || s.days.iter().any(|d| !(1..=7).contains(d)) {
        return Err(ApiError::bad_request("jours de 1 (lundi) à 7 (dimanche)"));
    }
    if !valid_time(&s.time) || s.end.as_ref().is_some_and(|e| !valid_time(&e.time)) {
        return Err(ApiError::bad_request("heure HH:MM attendue"));
    }
    if s.references.is_empty() {
        return Err(ApiError::bad_request("au moins un appareil"));
    }
    let devices = crate::devices::list(state).await?;
    for reference in &s.references {
        let device = devices
            .iter()
            .find(|d| d.source_id == Some(source_id) && d.reference.as_str() == Some(reference.as_str()))
            .ok_or_else(|| ApiError::bad_request(format!("{reference}: not a device of this source")))?;
        let action = |params: &serde_json::Map<String, Value>| crate::devices::ActionInput { trait_name: s.trait_name.clone(), action: s.action.clone(), params: params.clone() };
        crate::devices::check_action(device, &action(&s.params))?;
        if let Some(end) = &s.end {
            crate::devices::check_action(device, &action(&end.params))?;
        }
    }
    Ok(())
}

/// The schedules the hardware of a source keeps.
pub(super) async fn schedules(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>) -> ApiResult<Json<Vec<crate::drivers::Schedule>>> {
    let driver = state.drivers.driver(id).await.ok_or_else(|| ApiError::not_found("source not found"))?;
    Ok(Json(driver.schedules().await?))
}

async fn save_schedule(state: &AppState, id: i64, mut schedule: crate::drivers::Schedule) -> ApiResult<Json<Vec<crate::drivers::Schedule>>> {
    let driver = state.drivers.driver(id).await.ok_or_else(|| ApiError::not_found("source not found"))?;
    check_schedule(state, id, &mut schedule).await?;
    driver.save_schedule(&schedule).await?;
    Ok(Json(driver.schedules().await?))
}

/// Adds a schedule to the hardware; the schedules it keeps then.
pub(super) async fn create_schedule(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path(id): Path<i64>,
    Json(mut schedule): Json<crate::drivers::Schedule>,
) -> ApiResult<Json<Vec<crate::drivers::Schedule>>> {
    schedule.id.clear();
    save_schedule(&state, id, schedule).await
}

/// Changes a schedule of the hardware (one it lets Breezone change).
pub(super) async fn update_schedule(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path((id, schedule_id)): Path<(i64, String)>,
    Json(mut schedule): Json<crate::drivers::Schedule>,
) -> ApiResult<Json<Vec<crate::drivers::Schedule>>> {
    let driver = state.drivers.driver(id).await.ok_or_else(|| ApiError::not_found("source not found"))?;
    let current = driver.schedules().await?.into_iter().find(|s| s.id == schedule_id).ok_or_else(|| ApiError::not_found("schedule not found"))?;
    if !current.editable {
        return Err(ApiError::new(StatusCode::CONFLICT, current.note.unwrap_or_else(|| "this schedule is changed in the hardware's app".into())));
    }
    schedule.id = schedule_id;
    save_schedule(&state, id, schedule).await
}

pub(super) async fn delete_schedule(
    State(state): State<AppState>,
    _admin: AdminUser,
    Path((id, schedule_id)): Path<(i64, String)>,
) -> ApiResult<Json<Vec<crate::drivers::Schedule>>> {
    let driver = state.drivers.driver(id).await.ok_or_else(|| ApiError::not_found("source not found"))?;
    driver.delete_schedule(&schedule_id).await?;
    Ok(Json(driver.schedules().await?))
}

#[cfg(test)]
mod schedule_tests {
    #[test]
    fn times_are_checked() {
        assert!(super::valid_time("07:30") && super::valid_time("23:59"));
        assert!(!super::valid_time("24:00") && !super::valid_time("7:30") && !super::valid_time("07h30"));
    }
}
