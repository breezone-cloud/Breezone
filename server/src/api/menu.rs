//! The menu of an installation (see `menu`): who sees the installation reads it, its
//! administrators arrange it.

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

pub(super) async fn get(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>) -> ApiResult<Json<MenuView>> {
    let access = Access::of(&state.db, &user).await?;
    access.view(id)?;
    Ok(Json(MenuView { items: db::menu(&state.db, id).await?, can_edit: access.manages(id) }))
}

async fn change<T>(state: &AppState, user: &AuthUser, id: i64, change: impl FnOnce(&mut Vec<Item>) -> ApiResult<T>) -> ApiResult<T> {
    Access::of(&state.db, user).await?.manage(id)?;
    db::change_menu(&state.db, id, change).await
}

pub(super) async fn save(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Json(input): Json<MenuInput>) -> ApiResult<Json<MenuView>> {
    let items = change(&state, &user, id, |items| {
        *items = menu::arrange(items, input.items)?;
        Ok(items.clone())
    })
    .await?;
    Ok(Json(MenuView { items, can_edit: true }))
}

pub(super) async fn add_board(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Json(board): Json<Board>) -> ApiResult<(StatusCode, Json<Item>)> {
    let item = change(&state, &user, id, |items| menu::add_board(items, board)).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

fn missing() -> ApiError {
    ApiError::not_found("no such dashboard")
}

pub(super) async fn update_board(State(state): State<AppState>, user: AuthUser, Path((id, board_id)): Path<(i64, String)>, Json(board): Json<Board>) -> ApiResult<Json<Item>> {
    let board = menu::check_board(board)?;
    let item = change(&state, &user, id, |items| {
        let item = items.iter_mut().find(|i| i.id == board_id && i.board.is_some()).ok_or_else(missing)?;
        item.board = Some(board);
        Ok(item.clone())
    })
    .await?;
    Ok(Json(item))
}

pub(super) async fn delete_board(State(state): State<AppState>, user: AuthUser, Path((id, board_id)): Path<(i64, String)>) -> ApiResult<StatusCode> {
    change(&state, &user, id, |items| {
        let at = items.iter().position(|i| i.id == board_id && i.board.is_some()).ok_or_else(missing)?;
        items.remove(at);
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
