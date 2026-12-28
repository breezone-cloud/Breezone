//! The plan of the home, for its 3D view (see `home_plan`): everyone reads it, without the devices
//! they may not see; the administrators draw it, or accept the one an assistant proposes.

use super::home_models;
use crate::access::Access;
use crate::auth::{AdminUser, AuthUser};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::home_plan::{self, Note, Plan};
use crate::{devices, AppState};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize)]
pub(super) struct PlanView {
    /// `None`: not drawn yet, or `unreadable`.
    pub plan: Option<Plan>,
    /// There is one, that this version cannot read (drawn by a newer one): it is not replaced.
    pub unreadable: bool,
    /// To send back with a change; 0 without a plan.
    pub revision: i64,
    /// This user may change it.
    pub can_edit: bool,
    /// The home in one 3D file, once the web has made it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene: Option<Scene>,
}

/// The home in one file, that the mobile app draws. It says neither the names nor the devices: whoever
/// reads the plan reads it.
#[derive(Serialize, Deserialize)]
pub(super) struct Scene {
    /// A model of `/api/home/models`.
    pub model: String,
    /// What it shows, told by the web: it makes the file again when the plan gives another key.
    pub key: String,
}

#[derive(Deserialize)]
pub(super) struct PlanInput {
    pub plan: Plan,
    /// The one the change was made over.
    #[serde(default)]
    pub revision: i64,
    /// The proposal it comes from, answered by this change.
    #[serde(default)]
    pub proposal: Option<i64>,
}

fn read(stored: &str) -> Option<Plan> {
    serde_json::from_str::<Plan>(stored).ok().filter(|p| p.version == home_plan::VERSION)
}

async fn view_of(state: &AppState, access: &Access) -> ApiResult<PlanView> {
    let (stored, revision) = db::home_plan(&state.db).await?.map_or((None, 0), |(plan, revision)| (Some(plan), revision));
    let mut plan = stored.as_deref().and_then(read);
    let unreadable = stored.is_some() && plan.is_none();
    if let Some(plan) = plan.as_mut().filter(|_| !access.is_admin()) {
        let seen: HashSet<i64> = devices::for_user(devices::list(state).await?, access).into_iter().map(|d| d.id).collect();
        plan.devices.retain(|p| seen.contains(&p.device_id));
        for i in plan.items_mut() {
            i.device_id = i.device_id.filter(|d| seen.contains(d));
        }
    }
    let scene = match db::home_scene(&state.db).await? {
        Some((model, key)) if plan.is_some() && home_models::kept(state, &model).await => Some(Scene { model, key }),
        _ => None,
    };
    Ok(PlanView { plan, unreadable, revision, can_edit: access.is_admin(), scene })
}

pub(super) async fn get(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<PlanView>> {
    let access = Access::of(&state.db, &user).await?;
    Ok(Json(view_of(&state, &access).await?))
}

pub(super) async fn save(State(state): State<AppState>, AdminUser(user): AdminUser, Json(input): Json<PlanInput>) -> ApiResult<Json<PlanView>> {
    let plan = home_plan::validate(input.plan)?;
    let before = db::home_plan(&state.db).await?.map(|(stored, _)| read(&stored));
    if before.as_ref().is_some_and(Option::is_none) {
        return Err(ApiError::bad_request(crate::text!(
            "ce plan a été dessiné par une version plus récente de Breezone",
            "this plan was drawn by a newer version of Breezone",
            "este plano fue dibujado por una versión más reciente de Breezone"
        )));
    }
    let text = serde_json::to_string(&plan).map_err(|e| ApiError::bad_request(e.to_string()))?;
    if !db::set_home_plan(&state.db, &text, input.revision).await? {
        return Err(ApiError::conflict(crate::text!(
            "le plan a été modifié entre-temps : rechargez la page",
            "the plan was changed in the meantime: reload the page",
            "el plano se ha modificado entretanto: recargue la página"
        )));
    }
    if let Some(id) = input.proposal {
        db::delete_home_proposal(&state.db, id).await?;
    }
    sweep(&state, Some(&plan), before.flatten().as_ref()).await?;
    let access = Access::of(&state.db, &user).await?;
    Ok(Json(view_of(&state, &access).await?))
}

async fn sweep(state: &AppState, plan: Option<&Plan>, before: Option<&Plan>) -> ApiResult<()> {
    let proposed = db::home_proposal(&state.db).await?.and_then(|p| read(&p.plan));
    let scene = db::home_scene(&state.db).await?.map(|(model, _)| model);
    let shown: Vec<&Plan> = plan.into_iter().chain(&proposed).collect();
    home_models::sweep(state, &shown, scene, before).await;
    Ok(())
}

pub(super) async fn set_scene(State(state): State<AppState>, _admin: AdminUser, Json(scene): Json<Scene>) -> ApiResult<StatusCode> {
    if scene.key.is_empty() || scene.key.len() > 80 || !home_models::kept(&state, &scene.model).await {
        return Err(ApiError::bad_request("scene: unknown model or wrong key"));
    }
    if !db::set_home_scene(&state.db, &scene.model, &scene.key).await? {
        return Err(ApiError::not_found("no plan"));
    }
    // The one before goes.
    if let Some(plan) = db::home_plan(&state.db).await?.and_then(|(stored, _)| read(&stored)) {
        sweep(&state, Some(&plan), None).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn delete(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<StatusCode> {
    if !db::delete_home_plan(&state.db).await? {
        return Err(ApiError::not_found("no plan"));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// A plan an assistant sent: nothing of it is in the plan before an administrator accepts it.
#[derive(Serialize)]
pub(super) struct Proposal {
    pub id: i64,
    pub plan: Plan,
    pub notes: Vec<Note>,
    pub from: String,
    pub sent_at: i64,
    /// The plan was changed since it was made.
    pub outdated: bool,
}

#[derive(Serialize)]
pub(super) struct ProposalView {
    pub proposal: Option<Proposal>,
}

#[derive(Deserialize)]
pub(super) struct ProposalInput {
    pub plan: Plan,
    #[serde(default)]
    pub notes: Vec<Note>,
    /// Who sends it ("Claude"…).
    #[serde(default)]
    pub from: String,
}

#[derive(Serialize)]
pub(super) struct Proposed {
    pub id: i64,
    /// What is likely wrong in it, for the assistant to correct.
    pub warnings: Vec<String>,
}

pub(super) async fn proposal(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<Json<ProposalView>> {
    let Some(p) = db::home_proposal(&state.db).await? else { return Ok(Json(ProposalView { proposal: None })) };
    let revision = db::home_plan(&state.db).await?.map_or(0, |(_, revision)| revision);
    let proposal = read(&p.plan).map(|plan| Proposal {
        id: p.id,
        notes: serde_json::from_str(&p.notes).unwrap_or_default(),
        from: p.author,
        sent_at: p.created_at,
        outdated: revision != p.revision,
        plan,
    });
    Ok(Json(ProposalView { proposal }))
}

fn unknown(what: &str, ids: &[i64], tool: &str) -> ApiError {
    ApiError::bad_request(format!("plan: unknown {what} {ids:?} (see {tool})"))
}

pub(super) async fn propose(State(state): State<AppState>, _admin: AdminUser, Json(input): Json<ProposalInput>) -> ApiResult<(StatusCode, Json<Proposed>)> {
    let plan = home_plan::rounded(home_plan::validate(input.plan)?);
    if plan.buildings.is_empty() {
        return Err(ApiError::bad_request("plan: no building"));
    }
    let notes = home_plan::validate_notes(input.notes, &plan)?;
    // An assistant may make up an id.
    let devices: HashSet<i64> = devices::list(&state).await?.into_iter().map(|d| d.id).collect();
    let wrong: Vec<i64> = plan.devices.iter().map(|p| p.device_id).chain(plan.items().filter_map(|i| i.device_id)).filter(|d| !devices.contains(d)).collect();
    if !wrong.is_empty() {
        return Err(unknown("device_id", &wrong, "/api/devices"));
    }
    let rooms: HashSet<i64> = db::list_rooms(&state.db).await?.into_iter().map(|r| r.id).collect();
    let wrong: Vec<i64> = plan.rooms().filter_map(|r| r.room_id).filter(|r| !rooms.contains(r)).collect();
    if !wrong.is_empty() {
        return Err(unknown("room_id", &wrong, "/api/rooms"));
    }
    let from: String = input.from.trim().chars().filter(|c| !c.is_control()).take(40).collect();
    let text = |e: serde_json::Error| ApiError::bad_request(e.to_string());
    let id = db::set_home_proposal(&state.db, &serde_json::to_string(&plan).map_err(text)?, &serde_json::to_string(&notes).map_err(text)?, &from).await?;
    Ok((StatusCode::CREATED, Json(Proposed { id, warnings: home_plan::doubtful(&plan) })))
}

pub(super) async fn refuse(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    if !db::delete_home_proposal(&state.db, id).await? {
        return Err(ApiError::not_found("no such proposal"));
    }
    Ok(StatusCode::NO_CONTENT)
}
