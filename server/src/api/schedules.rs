//! Schedules of the Airzone app (mirror of Airzone Cloud, edited there).

use crate::access::Access;
use crate::airzone_schedules::{self, ScheduleInput, ScheduleOp, ScheduleView, SchedulesState, ZoneRef};
use crate::auth::{AdminUser, AuthUser};
use crate::automations::{self, AutomationInput, Context};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::i18n::Text;
use crate::AppState;
use axum::extract::{Path, State};
use axum::Json;
use serde::{Deserialize, Serialize};

/// Only the schedules of the zones the user can see, without the others they drive (one with no
/// zone, for the hot water: who sees the installation).
pub(super) fn visible(mut list: SchedulesState, access: &Access) -> SchedulesState {
    if !access.is_admin() {
        list.schedules.retain_mut(|s| {
            let Some(id) = s.installation_id.filter(|id| access.can_view(*id)) else { return false };
            let whole = s.zones.is_empty();
            s.zones.retain(|z| access.can_view_zone(id, z.system_id, z.zone_id));
            whole || !s.zones.is_empty()
        });
    }
    list
}

/// Switching a schedule on or off needs control over the Breezone installation linked to it;
/// creating, changing or deleting one (`edit`) also needs the right to edit schedules. Returns the
/// linked installation.
async fn may_change(state: &AppState, user: &AuthUser, cloud_id: &str, edit: bool) -> ApiResult<(Access, Option<db::Installation>)> {
    let access = Access::of(&state.db, user).await?;
    let linked = db::list_installations(&state.db).await?.into_iter().find(|i| i.cloud_id.as_deref() == Some(cloud_id));
    if !access.is_admin() {
        let Some(i) = &linked else { return Err(ApiError::not_found("installation not found")) };
        access.control(i.id)?;
        if edit {
            access.edit_schedules(i.id)?;
        }
    }
    Ok((access, linked))
}

/// Applies the change here, or has the node owning the installation apply it with its Airzone
/// account (this server's account may not be allowed to write its schedules), then reads them back.
async fn change(state: &AppState, linked: Option<db::Installation>, cloud_id: &str, op: ScheduleOp, actor: &str, access: &Access) -> ApiResult<Json<SchedulesState>> {
    let schedules = match linked.and_then(|i| Some((i.node_id?, i.remote_id?))) {
        Some((node_id, remote_id)) => {
            state.hub.schedule_remote(node_id, remote_id, &op, actor).await?;
            airzone_schedules::sync(state).await?
        }
        None => airzone_schedules::apply(state, cloud_id, &op, actor).await?,
    };
    Ok(Json(visible(schedules, access)))
}

pub(super) async fn list(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<SchedulesState>> {
    let access = Access::of(&state.db, &user).await?;
    Ok(Json(visible(airzone_schedules::list(&state).await?, &access)))
}

pub(super) async fn sync(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<SchedulesState>> {
    let access = Access::of(&state.db, &user).await?;
    Ok(Json(visible(airzone_schedules::sync(&state).await?, &access)))
}

pub(super) async fn create(State(state): State<AppState>, user: AuthUser, Json(input): Json<ScheduleInput>) -> ApiResult<Json<SchedulesState>> {
    let cloud_id = input.cloud_id.clone().unwrap_or_default();
    let (access, linked) = may_change(&state, &user, &cloud_id, true).await?;
    change(&state, linked, &cloud_id, ScheduleOp::Create { input }, &user.username, &access).await
}

pub(super) async fn update(
    State(state): State<AppState>,
    user: AuthUser,
    Path((cloud_id, id)): Path<(String, String)>,
    Json(input): Json<ScheduleInput>,
) -> ApiResult<Json<SchedulesState>> {
    let (access, linked) = may_change(&state, &user, &cloud_id, true).await?;
    change(&state, linked, &cloud_id, ScheduleOp::Update { schedule_id: id, input }, &user.username, &access).await
}

#[derive(Deserialize)]
pub(super) struct EnabledInput {
    pub enabled: bool,
}

pub(super) async fn set_enabled(
    State(state): State<AppState>,
    user: AuthUser,
    Path((cloud_id, id)): Path<(String, String)>,
    Json(input): Json<EnabledInput>,
) -> ApiResult<Json<SchedulesState>> {
    let (access, linked) = may_change(&state, &user, &cloud_id, false).await?;
    change(&state, linked, &cloud_id, ScheduleOp::Enable { schedule_id: id, enabled: input.enabled }, &user.username, &access).await
}

pub(super) async fn delete(State(state): State<AppState>, user: AuthUser, Path((cloud_id, id)): Path<(String, String)>) -> ApiResult<Json<SchedulesState>> {
    let (access, linked) = may_change(&state, &user, &cloud_id, true).await?;
    change(&state, linked, &cloud_id, ScheduleOp::Delete { schedule_id: id }, &user.username, &access).await
}

/// Switches all the Airzone schedules off, so that Breezone's own do not compete with them, or on
/// again: only those it switched off, as they were (one switched off in the Airzone app stays off).
pub(super) async fn set_all_enabled(State(state): State<AppState>, AdminUser(user): AdminUser, Json(input): Json<EnabledInput>) -> ApiResult<Json<SchedulesState>> {
    let access = Access::of(&state.db, &user).await?;
    let installations = db::list_installations(&state.db).await?;
    let linked = |cloud_id: &str| installations.iter().find(|i| i.cloud_id.as_deref() == Some(cloud_id)).cloned();
    let already = airzone_schedules::paused(&state).await?;
    let mut failed = None;
    if input.enabled {
        for key in already.unwrap_or_default() {
            let Some((cloud_id, id)) = key.split_once('/') else { continue };
            let op = ScheduleOp::Enable { schedule_id: id.to_string(), enabled: true };
            if let Err(e) = change(&state, linked(cloud_id), cloud_id, op, &user.username, &access).await {
                failed = Some(e);
            }
        }
        db::delete_setting(&state.db, airzone_schedules::KEY_PAUSED).await?;
    } else {
        let mut off = already.unwrap_or_default();
        for s in airzone_schedules::list(&state).await?.schedules.into_iter().filter(|s| s.enabled) {
            let op = ScheduleOp::Enable { schedule_id: s.id.clone(), enabled: false };
            match change(&state, linked(&s.cloud_id), &s.cloud_id, op, &user.username, &access).await {
                Ok(_) => off.push(format!("{}/{}", s.cloud_id, s.id)),
                Err(e) => failed = Some(e),
            }
        }
        db::set_setting(&state.db, airzone_schedules::KEY_PAUSED, &serde_json::to_string(&off).unwrap_or_default()).await?;
    }
    // Those that could be changed are: the list says where things stand, the error what failed.
    if let Some(e) = failed {
        return Err(e);
    }
    Ok(Json(visible(airzone_schedules::list(&state).await?, &access)))
}

// ---------------------------------------------------------------------------------------
// Copied into automations
// ---------------------------------------------------------------------------------------

#[derive(Serialize)]
pub(super) struct CopyRef {
    pub id: i64,
    pub name: String,
    pub enabled: bool,
}

#[derive(Serialize)]
pub(super) struct CopyRow {
    /// "cloud_id/id", what `copy` and `restore` take.
    pub key: String,
    #[serde(flatten)]
    pub schedule: ScheduleView,
    /// It runs in Airzone, or did until Breezone switched them all off.
    pub was_on: bool,
    /// Why it cannot be copied (`null`: it can).
    pub blocked: Option<Text>,
    /// The automations it was copied into, those still there.
    pub copies: Vec<CopyRef>,
}

#[derive(Serialize)]
pub(super) struct CopiesView {
    pub last_sync: Option<i64>,
    pub last_error: Option<Text>,
    pub account: bool,
    pub schedules: Vec<CopyRow>,
}

async fn copy_rows(state: &AppState) -> ApiResult<CopiesView> {
    let list = airzone_schedules::list(state).await?;
    let ctx = Context::load(state).await?;
    let paused = airzone_schedules::paused(state).await?.unwrap_or_default();
    let copied = airzone_schedules::copied(state).await?;
    let rules = db::list_automations(&state.db).await?;
    let schedules = list
        .schedules
        .into_iter()
        // Those of a home reached through another Breezone are that one's to copy: not shown here.
        .filter(|s| !s.installation_id.is_some_and(|i| ctx.elsewhere.contains(&i)))
        .map(|s| {
            let key = airzone_schedules::key(&s);
            let ids = copied.get(&key).cloned().unwrap_or_default();
            CopyRow {
                was_on: s.enabled || paused.contains(&key),
                blocked: airzone_schedules::not_copyable(&s, &|z| device_of(&ctx, &s, z)),
                copies: rules.iter().filter(|r| ids.contains(&r.id)).map(|r| CopyRef { id: r.id, name: r.name.clone(), enabled: r.enabled }).collect(),
                key,
                schedule: s,
            }
        })
        .collect();
    Ok(CopiesView { last_sync: list.last_sync, last_error: list.last_error, account: list.account, schedules })
}

/// The device of a zone of the schedule.
fn device_of(ctx: &Context, s: &ScheduleView, z: &ZoneRef) -> Option<i64> {
    ctx.devices
        .iter()
        .find(|d| s.installation_id.is_some() && d.installation_id == s.installation_id && d.reference["system_id"] == z.system_id && d.reference["zone_id"] == z.zone_id)
        .map(|d| d.id)
}

/// The Airzone schedules, and the automations they were copied into.
pub(super) async fn copies(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<Json<CopiesView>> {
    Ok(Json(copy_rows(&state).await?))
}

#[derive(Deserialize)]
pub(super) struct KeysInput {
    /// "cloud_id/id".
    pub keys: Vec<String>,
}

#[derive(Serialize)]
pub(super) struct CopyFailure {
    pub name: String,
    pub error: Text,
}

#[derive(Serialize)]
pub(super) struct CopyResult {
    #[serde(flatten)]
    pub view: CopiesView,
    pub failed: Vec<CopyFailure>,
}

/// The linked installation of an Airzone one.
async fn linked(state: &AppState, cloud_id: &str) -> ApiResult<Option<db::Installation>> {
    Ok(db::list_installations(&state.db).await?.into_iter().find(|i| i.cloud_id.as_deref() == Some(cloud_id)))
}

async fn switch(state: &AppState, s: &ScheduleView, enabled: bool, user: &AuthUser, access: &Access) -> ApiResult<()> {
    let op = ScheduleOp::Enable { schedule_id: s.id.clone(), enabled };
    change(state, linked(state, &s.cloud_id).await?, &s.cloud_id, op, &user.username, access).await.map(|_| ())
}

/// Copies one schedule, then switches it off in Airzone; not switched off, it is not copied:
/// nothing runs twice.
async fn copy_one(state: &AppState, row: &CopyRow, user: &AuthUser, access: &Access) -> ApiResult<()> {
    if let Some(why) = &row.blocked {
        return Err(ApiError::bad_request(why.clone()));
    }
    if !row.copies.is_empty() {
        return Err(ApiError::conflict(crate::text!("déjà recopiée", "already copied", "ya copiada")));
    }
    let ctx = Context::load(state).await?;
    let mut checked = vec![];
    for rule in airzone_schedules::to_automations(&row.schedule, row.was_on, &|z| device_of(&ctx, &row.schedule, z)) {
        let input: AutomationInput = serde_json::from_value(rule).map_err(|e| ApiError::internal(e.to_string()))?;
        let enabled = input.enabled;
        let (name, rule) = automations::validate(input, &ctx)?;
        checked.push((name, enabled, rule));
    }
    let mut ids = vec![];
    for (name, enabled, rule) in &checked {
        ids.push(super::automations::store(state, name, *enabled, rule).await?.id);
    }
    if row.schedule.enabled {
        if let Err(e) = switch(state, &row.schedule, false, user, access).await {
            for id in ids {
                db::delete_automation(&state.db, id).await?;
            }
            return Err(e);
        }
    }
    let mut copied = airzone_schedules::copied(state).await?;
    copied.insert(row.key.clone(), ids);
    airzone_schedules::set_copied(state, &copied).await?;
    forget_paused(state, &row.key).await?;
    state
        .hub
        .log(
            "automation",
            "info",
            row.schedule.installation_id,
            Some(&user.username),
            crate::text!(
                "Programmation Airzone « {0} » recopiée en automatisme",
                "Airzone schedule “{0}” copied into an automation",
                "Programación Airzone «{0}» copiada en un automatismo",
                row.schedule.name
            ),
            None,
        )
        .await;
    Ok(())
}

/// It is no longer among those switched on again together.
async fn forget_paused(state: &AppState, key: &str) -> ApiResult<()> {
    if let Some(mut paused) = airzone_schedules::paused(state).await? {
        paused.retain(|k| k != key);
        if paused.is_empty() {
            db::delete_setting(&state.db, airzone_schedules::KEY_PAUSED).await?;
        } else {
            db::set_setting(&state.db, airzone_schedules::KEY_PAUSED, &serde_json::to_string(&paused).unwrap_or_default()).await?;
        }
    }
    Ok(())
}

async fn for_each(state: &AppState, user: &AuthUser, keys: &[String], restore: bool) -> ApiResult<Json<CopyResult>> {
    let access = Access::of(&state.db, user).await?;
    let mut failed = vec![];
    let rows = copy_rows(state).await?.schedules;
    for key in keys {
        let Some(row) = rows.iter().find(|r| &r.key == key) else {
            failed.push(CopyFailure {
                name: key.clone(),
                error: crate::text!("programmation introuvable : actualisez", "schedule not found: refresh", "programación no encontrada: actualice"),
            });
            continue;
        };
        let r = if restore { restore_one(state, row, user, &access).await } else { copy_one(state, row, user, &access).await };
        if let Err(e) = r {
            failed.push(CopyFailure { name: row.schedule.name.clone(), error: e.message });
        }
    }
    state.hub.routines_changed();
    Ok(Json(CopyResult { view: copy_rows(state).await?, failed }))
}

/// Copies schedules of Airzone into automations, and switches them off in Airzone.
pub(super) async fn copy(State(state): State<AppState>, AdminUser(user): AdminUser, Json(input): Json<KeysInput>) -> ApiResult<Json<CopyResult>> {
    for_each(&state, &user, &input.keys, false).await
}

/// Gives a schedule back to Airzone: its copies are switched off (not deleted), then it is
/// switched on again.
async fn restore_one(state: &AppState, row: &CopyRow, user: &AuthUser, access: &Access) -> ApiResult<()> {
    let on: Vec<i64> = row.copies.iter().filter(|c| c.enabled).map(|c| c.id).collect();
    for id in &on {
        db::set_automation_enabled(&state.db, *id, false).await?;
        state.automations.cancel(&state.db, *id).await;
    }
    if !row.schedule.enabled {
        if let Err(e) = switch(state, &row.schedule, true, user, access).await {
            for id in on {
                db::set_automation_enabled(&state.db, id, true).await?;
            }
            return Err(e);
        }
    }
    let mut copied = airzone_schedules::copied(state).await?;
    copied.remove(&row.key);
    airzone_schedules::set_copied(state, &copied).await?;
    forget_paused(state, &row.key).await
}

pub(super) async fn restore(State(state): State<AppState>, AdminUser(user): AdminUser, Json(input): Json<KeysInput>) -> ApiResult<Json<CopyResult>> {
    for_each(&state, &user, &input.keys, true).await
}
