//! The overview of an installation (see `dashboard`).

use crate::access::Access;
use crate::auth::AuthUser;
use crate::dashboard::{self, Layout, Source};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::{menu, AppState};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub(super) struct DashboardView {
    /// `None`: no layout yet, the clients compose one.
    pub layout: Option<Layout>,
    pub source: Source,
    /// There is a default of the installation to go back to.
    pub has_default: bool,
    /// This user may set the default of the installation.
    pub can_set_default: bool,
}

/// A stored layout this version reads; one it cannot (a newer one wrote it) counts as none.
fn read(stored: Option<String>) -> Option<Layout> {
    stored.and_then(|s| serde_json::from_str::<Layout>(&s).ok()).filter(|l| l.version == dashboard::VERSION)
}

/// Which page: the overview when not given.
#[derive(Deserialize)]
pub(super) struct PageQuery {
    #[serde(default = "overview")]
    pub page: String,
}

fn overview() -> String {
    "overview".into()
}

impl PageQuery {
    /// A page of every installation, or a dashboard added to the menu of this one: for everyone, or
    /// by this user for themselves.
    async fn checked(self, state: &AppState, user: &AuthUser, id: i64) -> ApiResult<Page> {
        if menu::is_board(&self.page) {
            for user in [Some(user.id), None] {
                if db::menu(&state.db, id, user).await?.iter().any(|i| i.id == self.page) {
                    return Ok(Page { id: self.page, mine: user.is_some() });
                }
            }
        }
        dashboard::check_page(&self.page)?;
        Ok(Page { id: self.page, mine: false })
    }
}

struct Page {
    id: String,
    /// A dashboard of the user's own: it has no layout for everyone.
    mine: bool,
}

impl Page {
    fn for_everyone(self) -> ApiResult<Self> {
        if self.mine {
            return Err(ApiError::bad_request("a dashboard of one's own has no default"));
        }
        Ok(self)
    }
}

async fn view_of(state: &AppState, access: &Access, user: &AuthUser, id: i64, page: &Page) -> ApiResult<DashboardView> {
    let mine = read(db::dashboard(&state.db, id, &page.id, Some(user.id)).await?);
    let default = read(db::dashboard(&state.db, id, &page.id, None).await?);
    let has_default = default.is_some();
    let (layout, source) = match (mine, default) {
        (Some(l), _) => (Some(l), Source::Mine),
        (None, Some(l)) => (Some(l), Source::Installation),
        (None, None) => (None, Source::Generated),
    };
    Ok(DashboardView { layout, source, has_default, can_set_default: access.manages(id) && !page.mine })
}

pub(super) async fn get(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Query(q): Query<PageQuery>) -> ApiResult<Json<DashboardView>> {
    let access = Access::of(&state.db, &user).await?;
    access.view(id)?;
    let page = q.checked(&state, &user, id).await?;
    Ok(Json(view_of(&state, &access, &user, id, &page).await?))
}

/// The user's own overview of this installation.
pub(super) async fn save_mine(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
    Json(layout): Json<Layout>,
) -> ApiResult<Json<DashboardView>> {
    let access = Access::of(&state.db, &user).await?;
    access.view(id)?;
    let page = q.checked(&state, &user, id).await?;
    db::set_dashboard(&state.db, id, &page.id, Some(user.id), &dashboard::validate(&layout)?).await?;
    Ok(Json(view_of(&state, &access, &user, id, &page).await?))
}

/// Back to the installation's default.
pub(super) async fn delete_mine(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Query(q): Query<PageQuery>) -> ApiResult<Json<DashboardView>> {
    let access = Access::of(&state.db, &user).await?;
    access.view(id)?;
    let page = q.checked(&state, &user, id).await?;
    db::delete_dashboard(&state.db, id, &page.id, Some(user.id)).await?;
    Ok(Json(view_of(&state, &access, &user, id, &page).await?))
}

/// The overview everyone sees (who has none of their own): the installation's administrators.
pub(super) async fn save_default(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Query(q): Query<PageQuery>,
    Json(layout): Json<Layout>,
) -> ApiResult<Json<DashboardView>> {
    let access = Access::of(&state.db, &user).await?;
    access.manage(id)?;
    let page = q.checked(&state, &user, id).await?.for_everyone()?;
    db::set_dashboard(&state.db, id, &page.id, None, &dashboard::validate(&layout)?).await?;
    // The one just set is what this user sees from now on.
    db::delete_dashboard(&state.db, id, &page.id, Some(user.id)).await?;
    Ok(Json(view_of(&state, &access, &user, id, &page).await?))
}

pub(super) async fn delete_default(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Query(q): Query<PageQuery>) -> ApiResult<StatusCode> {
    let access = Access::of(&state.db, &user).await?;
    access.manage(id)?;
    let page = q.checked(&state, &user, id).await?.for_everyone()?;
    if !db::delete_dashboard(&state.db, id, &page.id, None).await? {
        return Err(ApiError::not_found("no default overview"));
    }
    Ok(StatusCode::NO_CONTENT)
}
