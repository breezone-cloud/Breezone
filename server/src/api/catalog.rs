//! The music of a service, page by page (`GET /api/devices/{id}/browse`): the library device of a
//! module (`media.catalog`), browsed with the rights of that device.

use crate::access::Access;
use crate::auth::AuthUser;
use crate::devices;
use crate::drivers::DriverError;
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub(super) struct Asked {
    #[serde(default)]
    path: String,
    #[serde(default)]
    q: String,
}

pub(super) async fn browse(State(state): State<AppState>, user: AuthUser, Path(id): Path<i64>, Query(asked): Query<Asked>) -> ApiResult<Json<Value>> {
    let access = Access::of(&state.db, &user).await?;
    let view = devices::get(&state, id).await?.ok_or_else(|| ApiError::not_found("device not found"))?;
    if view.installation_id.is_some() || !access.can_view_module(&devices::module_device(&view)) {
        return Err(ApiError::not_found("device not found"));
    }
    if !view.traits.iter().any(|t| t.starts_with("media.catalog@")) {
        return Err(ApiError::not_found("this device has no music to browse"));
    }
    let driver = match view.source_id {
        Some(s) => state.drivers.driver(s).await,
        None => None,
    }
    .ok_or_else(|| ApiError::not_found("this device has no music to browse"))?;
    let (path, query): (String, String) = (asked.path.chars().take(300).collect(), asked.q.trim().chars().take(200).collect());
    let page = driver.browse(&path, &query).await;
    let own = super::media::own_lan_base(&state).await;
    page.map(|mut p| {
        // What the browser fetches comes through Breezone: a page over https shows and plays it,
        // a phone away from home too; the speakers fetch it from Breezone as well.
        let now = crate::db::now();
        for item in p["items"].as_array_mut().into_iter().flatten() {
            for k in ["url", "art"] {
                if let Some(u) = item[k].as_str().map(str::to_string) {
                    item[k] = Value::String(super::relay::shown(&state.data_key, &u, own.as_deref(), now));
                }
            }
        }
        Json(p)
    })
    .map_err(|e| match e {
        DriverError::Unsupported(_) => ApiError::not_found("this device has no music to browse"),
        e => {
            tracing::info!("music of device {id}, page « {path} »: {e}");
            ApiError::new(StatusCode::BAD_GATEWAY, crate::text!("le service de musique ne répond pas", "the music service does not answer", "el servicio de música no responde"))
                .with_detail("code", "unreachable")
        }
    })
}
