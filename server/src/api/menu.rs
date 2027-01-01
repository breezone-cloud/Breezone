//! The menu of an installation (see `menu`): who sees the installation reads it, its
//! administrators arrange it. Each user has the dashboards they added for themselves as well.

use crate::access::Access;
use crate::auth::AuthUser;
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::menu::{self, Board, Item, Place};
use crate::AppState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub(super) struct MenuView {
    pub items: Vec<Item>,
    /// This user may change it.
    pub can_edit: bool,
}

#[derive(Deserialize)]
pub(super) struct MenuInput {
    pub items: Vec<Place>,
}

/// Whose: everyone's, arranged by the administrators of the installation, or the user's own.
#[derive(Clone, Copy)]
enum Whose {
    Everyone,
    Mine,
}

async fn view_of(state: &AppState, access: &Access, user: &AuthUser, id: i64) -> ApiResult<Json<MenuView>> {
    let mut items = db::menu(&state.db, id, None).await?;
    items.extend(db::menu(&state.db, id, Some(user.id)).await?);
    Ok(Json(MenuView { items, can_edit: access.manages(id) }))
}

pub(super) async fn get(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>) -> ApiResult<Json<MenuView>> {
    let access = Access::of(&state.db, &user).await?;
    access.view(id)?;
    view_of(&state, &access, &user, id).await
}

async fn change<T>(state: &AppState, user: &AuthUser, id: i64, whose: Whose, change: impl FnOnce(&mut Vec<Item>) -> ApiResult<T>) -> ApiResult<T> {
    let access = Access::of(&state.db, user).await?;
    let owner = match whose {
        Whose::Everyone => access.manage(id).map(|_| None)?,
        Whose::Mine => access.view(id).map(|_| Some(user.id))?,
    };
    db::change_menu(&state.db, id, owner, change).await
}

pub(super) async fn save(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Json(input): Json<MenuInput>) -> ApiResult<Json<MenuView>> {
    change(&state, &user, id, Whose::Everyone, |items| {
        *items = menu::arrange(items, input.items)?;
        Ok(())
    })
    .await?;
    view_of(&state, &Access::of(&state.db, &user).await?, &user, id).await
}

/// The user's own dashboards, in the order asked.
pub(super) async fn save_mine(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Json(input): Json<MenuInput>) -> ApiResult<Json<MenuView>> {
    change(&state, &user, id, Whose::Mine, |items| {
        *items = menu::arrange(items, input.items)?;
        items.retain(|i| i.mine);
        Ok(())
    })
    .await?;
    view_of(&state, &Access::of(&state.db, &user).await?, &user, id).await
}

async fn add(state: &AppState, user: &AuthUser, id: i64, whose: Whose, board: Board) -> ApiResult<(StatusCode, Json<Item>)> {
    let item = change(state, user, id, whose, |items| menu::add_board(items, board, matches!(whose, Whose::Mine))).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

fn missing() -> ApiError {
    ApiError::not_found("no such dashboard")
}

async fn update(state: &AppState, user: &AuthUser, id: i64, whose: Whose, board_id: &str, board: Board) -> ApiResult<Json<Item>> {
    let board = menu::check_board(board)?;
    let item = change(state, user, id, whose, |items| {
        let item = items.iter_mut().find(|i| i.id == board_id && i.board.is_some()).ok_or_else(missing)?;
        item.board = Some(board);
        Ok(item.clone())
    })
    .await?;
    Ok(Json(item))
}

async fn delete(state: &AppState, user: &AuthUser, id: i64, whose: Whose, board_id: &str) -> ApiResult<StatusCode> {
    change(state, user, id, whose, |items| {
        let at = items.iter().position(|i| i.id == board_id && i.board.is_some()).ok_or_else(missing)?;
        items.remove(at);
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn add_board(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Json(board): Json<Board>) -> ApiResult<(StatusCode, Json<Item>)> {
    add(&state, &user, id, Whose::Everyone, board).await
}

pub(super) async fn add_my_board(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Json(board): Json<Board>) -> ApiResult<(StatusCode, Json<Item>)> {
    add(&state, &user, id, Whose::Mine, board).await
}

pub(super) async fn update_board(State(state): State<AppState>, user: AuthUser, Path((id, board_id)): Path<(i64, String)>, Json(board): Json<Board>) -> ApiResult<Json<Item>> {
    update(&state, &user, id, Whose::Everyone, &board_id, board).await
}

pub(super) async fn update_my_board(State(state): State<AppState>, user: AuthUser, Path((id, board_id)): Path<(i64, String)>, Json(board): Json<Board>) -> ApiResult<Json<Item>> {
    update(&state, &user, id, Whose::Mine, &board_id, board).await
}

pub(super) async fn delete_board(State(state): State<AppState>, user: AuthUser, Path((id, board_id)): Path<(i64, String)>) -> ApiResult<StatusCode> {
    delete(&state, &user, id, Whose::Everyone, &board_id).await
}

pub(super) async fn delete_my_board(State(state): State<AppState>, user: AuthUser, Path((id, board_id)): Path<(i64, String)>) -> ApiResult<StatusCode> {
    delete(&state, &user, id, Whose::Mine, &board_id).await
}
