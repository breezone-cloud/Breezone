//! The plan of the home, for its 3D view (see `home_plan`): everyone reads it, without the devices
//! they may not see; the administrators draw it.

use super::home_models;
use crate::access::Access;
use crate::auth::{AdminUser, AuthUser};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::home_plan::{self, Plan};
use crate::{devices, AppState};
use axum::extract::State;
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
}

#[derive(Deserialize)]
pub(super) struct PlanInput {
    pub plan: Plan,
    /// The one the change was made over.
    #[serde(default)]
    pub revision: i64,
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
    }
    Ok(PlanView { plan, unreadable, revision, can_edit: access.is_admin() })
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
    home_models::sweep(&state, &plan, before.flatten().as_ref()).await;
    let access = Access::of(&state.db, &user).await?;
    Ok(Json(view_of(&state, &access).await?))
}

pub(super) async fn delete(State(state): State<AppState>, _admin: AdminUser) -> ApiResult<StatusCode> {
    if !db::delete_home_plan(&state.db).await? {
        return Err(ApiError::not_found("no plan"));
    }
    Ok(StatusCode::NO_CONTENT)
}
