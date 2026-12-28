//! The files of the floors of the home, named by their SHA-256; the administrators send them.
//! - Their 3D models (`home_plan::Level::model`): binary glTF files that hold everything they show,
//!   made by the web from the file imported. Everyone who reads the plan reads them.
//! - The images their rooms are traced over (`home_plan::Level::image`): JPEG files, made by the web
//!   from the image or the PDF chosen. Only who draws the plan reads them.

use crate::auth::{AdminUser, AuthUser};
use crate::error::{ApiError, ApiResult};
use crate::home_plan::{file_id, Plan};
use crate::AppState;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tower::ServiceExt;

/// What is kept for a floor.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Model,
    Image,
}

impl Kind {
    const fn max_bytes(self) -> usize {
        match self {
            Kind::Model => 60 * 1024 * 1024,
            Kind::Image => 15 * 1024 * 1024,
        }
    }

    const fn extension(self) -> &'static str {
        match self {
            Kind::Model => "glb",
            Kind::Image => "jpg",
        }
    }

    const fn mime(self) -> &'static str {
        match self {
            Kind::Model => "model/gltf-binary",
            Kind::Image => "image/jpeg",
        }
    }

    fn dir(self, state: &AppState) -> PathBuf {
        state.cfg.data_dir.join(match self {
            Kind::Model => "home-models",
            Kind::Image => "home-images",
        })
    }

    fn file(self, id: &str) -> String {
        format!("{id}.{}", self.extension())
    }

    fn too_big(self) -> ApiError {
        let why = match self {
            Kind::Model => crate::text!("60 Mo au plus par étage", "60 MB at most for each floor", "60 MB como máximo por planta"),
            Kind::Image => crate::text!("15 Mo au plus par image", "15 MB at most for each image", "15 MB como máximo por imagen"),
        };
        ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, why)
    }

    /// Why a file is not one of these.
    async fn refused(self, path: &std::path::Path) -> std::io::Result<Option<&'static str>> {
        match self {
            Kind::Model => refused_model(path).await,
            Kind::Image => refused_image(path).await,
        }
    }
}

/// The description of the model, at the start of the file: read in memory.
const MAX_HEAD: u32 = 8 * 1024 * 1024;
/// A file no floor shows any more stays that long: a change may be undone, an import not saved yet.
const KEPT_FOR: Duration = Duration::from_secs(24 * 3600);

fn internal(e: std::io::Error) -> ApiError {
    ApiError::internal(e.to_string())
}

#[derive(Serialize)]
pub(super) struct Uploaded {
    /// What a floor of the plan refers to.
    pub id: String,
}

/// Why a file is not a model that holds everything it shows.
async fn refused_model(path: &std::path::Path) -> std::io::Result<Option<&'static str>> {
    let mut file = tokio::fs::File::open(path).await?;
    let size = file.metadata().await?.len();
    let mut head = [0u8; 20];
    if size < 20 {
        return Ok(Some("not a binary glTF file"));
    }
    file.read_exact(&mut head).await?;
    let word = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    if &head[..4] != b"glTF" || word(4) != 2 || u64::from(word(8)) != size || &head[16..20] != b"JSON" {
        return Ok(Some("not a binary glTF file"));
    }
    let length = word(12);
    if length > MAX_HEAD || u64::from(length) + 20 > size {
        return Ok(Some("a wrong description"));
    }
    let mut text = vec![0u8; length as usize];
    file.read_exact(&mut text).await?;
    let Ok(described) = serde_json::from_slice::<serde_json::Value>(&text) else { return Ok(Some("a wrong description")) };
    // A model never makes a browser ask another server for something.
    let outside = ["buffers", "images"].iter().filter_map(|k| described[k].as_array()).flatten().any(|x| x.get("uri").is_some());
    Ok(outside.then_some("it refers to other files"))
}

/// A browser shows it as nothing else: not a page, not a drawing with scripts.
async fn refused_image(path: &std::path::Path) -> std::io::Result<Option<&'static str>> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut head = [0u8; 3];
    let jpeg = file.metadata().await?.len() > 3 && file.read_exact(&mut head).await.is_ok() && head == [0xff, 0xd8, 0xff];
    Ok((!jpeg).then_some("not a JPEG file"))
}

pub(super) async fn upload(State(state): State<AppState>, _admin: AdminUser, request: Request) -> ApiResult<(StatusCode, Json<Uploaded>)> {
    keep(Kind::Model, &state, request).await
}

pub(super) async fn upload_image(State(state): State<AppState>, _admin: AdminUser, request: Request) -> ApiResult<(StatusCode, Json<Uploaded>)> {
    keep(Kind::Image, &state, request).await
}

async fn keep(kind: Kind, state: &AppState, request: Request) -> ApiResult<(StatusCode, Json<Uploaded>)> {
    let folder = kind.dir(state);
    tokio::fs::create_dir_all(&folder).await.map_err(internal)?;
    let mut name = [0u8; 12];
    rand::fill(&mut name[..]);
    let coming = folder.join(format!("{}.part", hex::encode(name)));
    let kept = receive(kind, request.into_body(), &coming, &folder).await;
    if kept.is_err() {
        let _ = tokio::fs::remove_file(&coming).await;
    }
    Ok((StatusCode::CREATED, Json(Uploaded { id: kept? })))
}

async fn receive(kind: Kind, body: Body, coming: &std::path::Path, folder: &std::path::Path) -> ApiResult<String> {
    let mut out = tokio::fs::File::create(coming).await.map_err(internal)?;
    let mut stream = body.into_data_stream();
    let mut hash = Sha256::new();
    let mut written = 0usize;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| ApiError::bad_request(e.to_string()))?;
        written += chunk.len();
        if written > kind.max_bytes() {
            return Err(kind.too_big());
        }
        hash.update(&chunk);
        out.write_all(&chunk).await.map_err(internal)?;
    }
    out.flush().await.map_err(internal)?;
    drop(out);
    if let Some(why) = kind.refused(coming).await.map_err(internal)? {
        return Err(ApiError::bad_request(format!("file: {why}")));
    }
    let id = hex::encode(hash.finalize());
    tokio::fs::rename(coming, folder.join(kind.file(&id))).await.map_err(internal)?;
    Ok(id)
}

pub(super) async fn get(State(state): State<AppState>, _user: AuthUser, Path(id): Path<String>, request: Request) -> Response {
    serve(Kind::Model, &state, &id, request).await
}

pub(super) async fn get_image(State(state): State<AppState>, _admin: AdminUser, Path(id): Path<String>, request: Request) -> Response {
    serve(Kind::Image, &state, &id, request).await
}

async fn serve(kind: Kind, state: &AppState, id: &str, request: Request) -> Response {
    if !file_id(id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mime = kind.mime().parse().expect("a media type");
    match tower_http::services::ServeFile::new_with_mime(kind.dir(state).join(kind.file(id)), &mime).oneshot(request).await {
        Ok(mut r) => {
            if r.status().is_success() {
                // Its name changes with what it holds.
                r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=31536000, immutable"));
            }
            r.map(Body::new)
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Whether a model is there.
pub(super) async fn kept(state: &AppState, id: &str) -> bool {
    file_id(id) && tokio::fs::try_exists(Kind::Model.dir(state).join(Kind::Model.file(id))).await.unwrap_or(false)
}

/// Deletes the files nothing has shown for a day: neither those of the plan just saved nor of the
/// one proposed (`shown`), nor the home in one file (`scene`), nor those it no longer shows (`before`).
pub(super) async fn sweep(state: &AppState, shown: &[&Plan], scene: Option<String>, before: Option<&Plan>) {
    let of = |files: fn(&Plan) -> HashSet<String>| -> HashSet<String> { shown.iter().flat_map(|p| files(p)).collect() };
    let models = of(Plan::models).into_iter().chain(scene).collect();
    sweep_kind(Kind::Model, state, &models, &before.map(Plan::models).unwrap_or_default()).await;
    sweep_kind(Kind::Image, state, &of(Plan::images), &before.map(Plan::images).unwrap_or_default()).await;
}

async fn sweep_kind(kind: Kind, state: &AppState, shown: &HashSet<String>, before: &HashSet<String>) {
    let folder = kind.dir(state);
    for id in before.difference(shown) {
        // It is no longer shown from now on.
        let path = folder.join(kind.file(id));
        let _ = tokio::task::spawn_blocking(move || std::fs::File::options().write(true).open(path).and_then(|f| f.set_modified(SystemTime::now()))).await;
    }
    let Ok(mut entries) = tokio::fs::read_dir(&folder).await else { return };
    while let Ok(Some(e)) = entries.next_entry().await {
        let name = e.file_name();
        let id = name.to_str().and_then(|n| n.strip_suffix(kind.extension())?.strip_suffix('.'));
        if id.is_some_and(|id| shown.contains(id)) {
            continue;
        }
        let old = e.metadata().await.ok().and_then(|m| m.modified().ok()).and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|age| age > KEPT_FOR);
        if old {
            let _ = tokio::fs::remove_file(e.path()).await;
        }
    }
}
