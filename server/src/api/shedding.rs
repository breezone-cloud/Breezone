//! Load shedding and open windows, as the pages show them. Load shedding is switched on and set by
//! an administrator; the open window of a room by whoever drives its heaters.

use crate::access::Access;
use crate::auth::AuthUser;
use crate::db;
use crate::devices;
use crate::error::{ApiError, ApiResult};
use crate::shedding::{self, Action, Config, Entry, Event, Reason, UnitKind, WindowRule};
use crate::AppState;
use axum::extract::{Path, State};
use axum::Json;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize)]
pub struct DeviceLine {
    pub device_id: i64,
    pub name: String,
    pub room_id: Option<i64>,
    /// "heater" | "relay".
    pub kind: &'static str,
    /// In the list: what it does when shed.
    pub action: Option<Action>,
    /// "shed", "window", "ready" (would give way), "idle" (nothing to shed), "offline".
    pub state: &'static str,
    /// What it draws now (W), when it says.
    pub power: Option<f64>,
}

#[derive(Serialize)]
pub struct HoldView {
    pub device_id: i64,
    pub reason: Reason,
    /// The mode set back when it is let go.
    pub chosen: String,
    pub since: i64,
}

#[derive(Serialize)]
pub struct WindowView {
    pub room_id: i64,
    pub enabled: bool,
    pub delay_minutes: i64,
    /// A window of the room is open now…
    pub open: bool,
    /// …and its heaters are held in Hors-gel.
    pub held: bool,
}

#[derive(Serialize)]
pub struct SheddingView {
    pub enabled: bool,
    /// Share of the subscribed power not to go over, and the one to come back under (%).
    pub threshold: u8,
    pub restore: u8,
    /// The subscribed power of this server's home (kVA), its installation.
    pub power_kva: Option<f64>,
    pub installation_id: Option<i64>,
    /// The home has a grid meter, and what it draws now (W).
    pub meter: bool,
    pub grid: Option<f64>,
    /// In the order they give way.
    pub devices: Vec<DeviceLine>,
    /// What may be put in the list (administrators).
    pub candidates: Vec<DeviceLine>,
    pub holds: Vec<HoldView>,
    /// Today's events, the last first.
    pub journal: Vec<Event>,
    /// The rooms with a contact sensor and a heater.
    pub windows: Vec<WindowView>,
}

async fn view(state: &AppState, access: &Access) -> ApiResult<SheddingView> {
    let all = devices::list(state).await?;
    let meter = crate::energy::live_of(&state.db, &all).await.map(|l| l.roles.grid).unwrap_or(false);
    // What this user may see.
    let seen = devices::for_user(all, access);
    let units = shedding::units_of(&seen);
    let power = |id: i64| seen.iter().find(|d| d.id == id).and_then(|d| d.state.get("power")).and_then(serde_json::Value::as_f64);
    let config = shedding::config(state).await;
    let engine = state.shedding.engine().await;
    let line = |u: &shedding::Unit, action: Option<Action>| {
        let hold = engine.holds.get(&u.device_id);
        let st = match hold.map(|h| h.reason()) {
            Some(Reason::Window) => "window",
            Some(Reason::Shed) => "shed",
            None if !u.online => "offline",
            None if action.is_some_and(|a| u.draws_over(a)) => "ready",
            None => "idle",
        };
        DeviceLine {
            device_id: u.device_id,
            name: u.name.clone(),
            room_id: u.room_id,
            kind: if matches!(u.kind, UnitKind::Heater { .. }) { "heater" } else { "relay" },
            action,
            state: st,
            power: power(u.device_id),
        }
    };
    let entries = shedding::entries(&config, &units);
    let devices = entries.iter().filter_map(|e| units.iter().find(|u| u.device_id == e.device_id).map(|u| line(u, Some(e.action)))).collect();
    let candidates = if access.is_admin() { units.iter().map(|u| line(u, None)).collect() } else { vec![] };
    let visible: std::collections::HashSet<i64> = units.iter().map(|u| u.device_id).collect();
    let mut holds: Vec<HoldView> = engine
        .holds
        .iter()
        .filter(|(id, _)| visible.contains(id))
        .map(|(id, h)| HoldView { device_id: *id, reason: h.reason(), chosen: h.chosen.clone(), since: h.since })
        .collect();
    holds.sort_by_key(|h| h.device_id);
    let day_start = crate::db::now() - 86_400;
    let journal = engine
        .journal
        .iter()
        .rev()
        .filter(|e| e.at >= day_start && e.device_id.is_none_or(|id| visible.contains(&id)))
        .filter(|e| e.room_id.is_none_or(|r| units.iter().any(|u| u.room_id == Some(r))))
        .cloned()
        .collect();
    let (rooms, open) = shedding::contacts_of(&seen);
    let rules = shedding::windows(state).await;
    let mut windows: Vec<WindowView> = rooms
        .into_iter()
        .filter(|r| units.iter().any(|u| u.room_id == Some(*r) && matches!(u.kind, UnitKind::Heater { .. })))
        .map(|r| {
            let rule = rules.get(&r).copied().unwrap_or_default();
            WindowView { room_id: r, enabled: rule.enabled, delay_minutes: rule.delay_minutes, open: open.contains(&r), held: engine.windowed.contains(&r) }
        })
        .collect();
    windows.sort_by_key(|w| w.room_id);
    Ok(SheddingView {
        enabled: config.enabled,
        threshold: config.threshold,
        restore: shedding::restore_share(config.threshold),
        power_kva: shedding::power_kva(state).await,
        installation_id: db::home_installation(&state.db).await?,
        meter,
        grid: if config.enabled { state.shedding.snapshot().await.grid } else { None },
        devices,
        candidates,
        holds,
        journal,
        windows,
    })
}

pub async fn get(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<SheddingView>> {
    let access = Access::of(&state.db, &user).await?;
    Ok(Json(view(&state, &access).await?))
}

#[derive(serde::Deserialize)]
pub struct SheddingInput {
    pub enabled: bool,
    pub threshold: Option<u8>,
    pub devices: Option<Vec<Entry>>,
}

pub async fn put(State(state): State<AppState>, user: AuthUser, Json(input): Json<SheddingInput>) -> ApiResult<Json<SheddingView>> {
    let access = Access::of(&state.db, &user).await?;
    if !access.is_admin() {
        return Err(ApiError::forbidden("administrators only"));
    }
    let mut config = shedding::config(&state).await;
    if input.enabled && shedding::power_kva(&state).await.is_none() {
        return Err(ApiError::bad_request(crate::text!(
            "indiquez d'abord la puissance souscrite du contrat",
            "set the subscribed power of the contract first",
            "indique primero la potencia contratada"
        )));
    }
    config.enabled = input.enabled;
    if let Some(t) = input.threshold {
        if !(shedding::MIN_THRESHOLD..=shedding::MAX_THRESHOLD).contains(&t) {
            return Err(ApiError::bad_request(crate::text!("seuil entre 70 et 100 %", "threshold between 70 and 100 %", "umbral entre 70 y 100 %")));
        }
        config.threshold = t;
    }
    if let Some(list) = input.devices {
        let units = shedding::units_of(&devices::list(&state).await?);
        let mut seen = std::collections::HashSet::new();
        for e in &list {
            if !units.iter().any(|u| u.device_id == e.device_id) || !seen.insert(e.device_id) {
                return Err(ApiError::bad_request(crate::text!("appareil inconnu ou en double", "unknown or repeated device", "aparato desconocido o repetido")));
            }
        }
        config.devices = list;
    }
    save(&state, &config).await?;
    Ok(Json(view(&state, &access).await?))
}

async fn save(state: &AppState, config: &Config) -> ApiResult<()> {
    db::set_setting(&state.db, shedding::SETTING, &serde_json::to_string(config).unwrap_or_default()).await?;
    Ok(())
}

pub async fn put_window(State(state): State<AppState>, user: AuthUser, Path(room_id): Path<i64>, Json(rule): Json<WindowRule>) -> ApiResult<Json<SheddingView>> {
    let access = Access::of(&state.db, &user).await?;
    if !shedding::WINDOW_DELAYS.contains(&rule.delay_minutes) {
        return Err(ApiError::bad_request(crate::text!("délai inconnu", "unknown delay", "retraso desconocido")));
    }
    // Whoever drives a heater of the room.
    let all = devices::list(&state).await?;
    let heaters: Vec<_> = shedding::units_of(&all).into_iter().filter(|u| u.room_id == Some(room_id) && matches!(u.kind, UnitKind::Heater { .. })).collect();
    let allowed = heaters.iter().any(|u| all.iter().find(|d| d.id == u.device_id).is_some_and(|d| access.can_control_module(&devices::module_device(d))));
    if !allowed {
        return Err(ApiError::not_found("room not found"));
    }
    let mut rules: HashMap<i64, WindowRule> = shedding::windows(&state).await;
    rules.insert(room_id, rule);
    db::set_setting(&state.db, shedding::WINDOWS_SETTING, &serde_json::to_string(&rules).unwrap_or_default()).await?;
    Ok(Json(view(&state, &access).await?))
}
