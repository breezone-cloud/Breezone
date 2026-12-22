//! The sun and the weather of each installation (roadmap F9).

use crate::access::Access;
use crate::auth::{AdminUser, AuthUser};
use crate::db;
use crate::error::{ApiError, ApiResult};
use crate::places::Found;
use crate::weather::View;
use crate::AppState;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub(super) struct WeatherQuery {
    /// The installation (by default the home: the first installation of this server with a city).
    pub installation_id: Option<i64>,
}

/// The installation asked, if this user sees it.
async fn visible(state: &AppState, user: &AuthUser, id: Option<i64>) -> ApiResult<Option<i64>> {
    if let Some(id) = id {
        Access::of(&state.db, user).await?.view(id)?;
    }
    Ok(id)
}

/// The weather now, today and in the next hours, and the sun of today, at an installation.
/// `weather` is null when it has no city yet, or before the first reading.
pub(super) async fn weather(State(state): State<AppState>, user: AuthUser, Query(q): Query<WeatherQuery>) -> ApiResult<Json<View>> {
    let id = visible(&state, &user, q.installation_id).await?;
    Ok(Json(state.weather.view(id).await))
}

#[derive(Deserialize)]
pub(super) struct HistoryQuery {
    #[serde(default = "crate::api::default_hours")]
    pub hours: i64,
    pub installation_id: Option<i64>,
}

/// The outdoor temperature over the last hours: `[[ts, °C]]`, at most one point per 30 min (per
/// day beyond a month).
pub(super) async fn history(State(state): State<AppState>, user: AuthUser, Query(q): Query<HistoryQuery>) -> ApiResult<Json<Vec<(i64, f64)>>> {
    let id = visible(&state, &user, q.installation_id).await?;
    let hours = q.hours.clamp(1, 24 * 366 * 5);
    let bucket = if hours > 24 * 31 { 86_400 } else { 1800 };
    Ok(Json(state.weather.history(id, db::now() - hours * 3600, bucket).await?))
}

#[derive(Deserialize)]
pub(super) struct PlaceInput {
    /// "Annecy, Haute-Savoie"; empty: the city of the first installation.
    pub place: String,
}

/// Sets the city of the home: that of the first installation of this server (each installation has
/// its own city, set with the installation). Reads its weather at once.
pub(super) async fn set_place(State(state): State<AppState>, _admin: AdminUser, Json(input): Json<PlaceInput>) -> ApiResult<StatusCode> {
    let place = input.place.trim();
    if place.len() > 120 {
        return Err(ApiError::bad_request("place too long"));
    }
    let first = db::list_installations(&state.db).await?.into_iter().find(|i| i.is_local()).ok_or_else(|| ApiError::not_found("installation not found"))?;
    db::set_installation_place(&state.db, first.id, Some(place), first.country.as_deref()).await?;
    state.hub.reload_installations().await?;
    state.weather.refresh().await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, Serialize)]
pub(super) struct Point {
    pub latitude: f64,
    pub longitude: f64,
}

impl From<(f64, f64)> for Point {
    fn from((latitude, longitude): (f64, f64)) -> Self {
        Self { latitude, longitude }
    }
}

/// Where an installation is.
#[derive(Serialize)]
pub(super) struct PositionView {
    /// The point chosen on the map.
    pub pin: Option<Point>,
    /// The centre of its city, once found.
    pub city: Option<Point>,
}

/// An installation of this server, for those who manage it.
async fn managed(state: &AppState, user: &AuthUser, id: i64) -> ApiResult<db::Installation> {
    Access::of(&state.db, user).await?.manage(id)?;
    db::installation_by_id(&state.db, id).await?.filter(|i| i.is_local()).ok_or_else(|| ApiError::not_found("installation not found"))
}

pub(super) async fn position(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>) -> ApiResult<Json<PositionView>> {
    managed(&state, &user, id).await?;
    // Also without any weather: the map starts from the city.
    state.weather.locate().await;
    let i = managed(&state, &user, id).await?;
    Ok(Json(PositionView { pin: i.pin().map(Point::from), city: i.latitude.zip(i.longitude).map(Point::from) }))
}

/// Chooses the point of an installation on the map (`null`: the centre of its city again).
pub(super) async fn set_position(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Json(at): Json<Option<Point>>) -> ApiResult<Json<PositionView>> {
    managed(&state, &user, id).await?;
    if at.as_ref().is_some_and(|p| !(-90.0..=90.0).contains(&p.latitude) || !(-180.0..=180.0).contains(&p.longitude)) {
        return Err(ApiError::bad_request("invalid position"));
    }
    db::set_installation_pin(&state.db, id, at.map(|p| (p.latitude, p.longitude))).await?;
    let weather = std::sync::Arc::clone(&state.weather);
    tokio::spawn(async move { weather.refresh().await });
    position(State(state), user, Path(id)).await
}

#[derive(Deserialize)]
pub(super) struct SearchInput {
    /// An address or a city.
    pub query: String,
    /// ISO 3166-1 alpha-2.
    pub country: String,
}

/// Looks an address up, to place the home there. Nothing is kept: the point chosen then goes to
/// [`set_position`].
pub(super) async fn search_place(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Json(asked): Json<SearchInput>) -> ApiResult<Json<Vec<Found>>> {
    managed(&state, &user, id).await?;
    let (query, country) = (asked.query.trim(), asked.country.trim().to_ascii_uppercase());
    if query.chars().count() < 2 || query.chars().count() > 200 {
        return Err(ApiError::bad_request("query must be 2-200 characters"));
    }
    if country.len() != 2 || !country.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(ApiError::bad_request("country: a two-letter ISO code expected"));
    }
    if !state.cfg.weather {
        return Err(ApiError::conflict(crate::text!(
            "la recherche d'adresses est coupée sur ce serveur (BREEZONE_WEATHER) : placez la maison sur la carte",
            "the search of addresses is off on this server (BREEZONE_WEATHER): place the home on the map",
            "la búsqueda de direcciones está desactivada en este servidor (BREEZONE_WEATHER): coloque la casa en el mapa"
        )));
    }
    // Without the address: an error is logged with its URL.
    crate::places::search(query, &country).await.map(Json).map_err(|e| {
        tracing::warn!("address search: {}", e.without_url());
        ApiError::bad_gateway(crate::text!(
            "le service d'adresses ne répond pas : placez la maison sur la carte",
            "the address service does not answer: place the home on the map",
            "el servicio de direcciones no responde: coloque la casa en el mapa"
        ))
    })
}
