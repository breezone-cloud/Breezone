//! Moving a home from another box: a backup is sent as it is, read on the way and kept in memory
//! for the report. Nothing is written in Breezone at this step.

use super::radio_state::{self, Containers};
use crate::auth::AdminUser;
use crate::error::{ApiError, ApiResult};
use crate::import::model::Source;
use crate::import::report::{self, Report};
use crate::import::{self as imp, sqlite, ChannelReader, ReadError};
use crate::AppState;
use axum::extract::{Path, Query, Request, State};
use axum::http::StatusCode;
use axum::Json;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// The header that carries the key of an encrypted backup (never in the address, which is logged).
pub const KEY_HEADER: &str = "breezone-backup-key";

#[derive(Deserialize)]
pub struct AnalyzeQuery {
    source: Source,
}

/// The report, and whether the radio containers it calls for are there.
#[derive(Serialize)]
pub struct Told {
    #[serde(flatten)]
    report: Report,
    containers: Containers,
}

async fn told(state: &AppState, report: Report) -> ApiResult<Json<Told>> {
    let containers = radio_state::of(state, (&report.radios).into()).await?;
    Ok(Json(Told { report, containers }))
}

fn read_error(e: ReadError, source: Source) -> ApiError {
    match e {
        ReadError::NotABackup => {
            let expected = match source {
                Source::HomeAssistant => ".tar",
                Source::Jeedom => ".tar.gz",
                Source::OpenHab => ".zip",
                Source::Gladys | Source::Domoticz => ".db",
            };
            ApiError::bad_request(crate::text!(
                "Ce fichier n'est pas une sauvegarde de cette box (un fichier {0} est attendu)",
                "This file is not a backup of this box (a {0} file is expected)",
                "Este archivo no es una copia de seguridad de este sistema (se espera un archivo {0})",
                expected
            ))
        }
        ReadError::NoConfiguration => ApiError::bad_request(crate::text!(
            "Cette sauvegarde ne contient pas la configuration de la box : choisissez une sauvegarde complète",
            "This backup does not hold the configuration of the box: choose a full backup",
            "Esta copia no contiene la configuración del sistema: elija una copia completa"
        )),
        ReadError::KeyNeeded => ApiError::bad_request(crate::text!(
            "Cette sauvegarde est chiffrée : saisissez sa clé",
            "This backup is encrypted: enter its key",
            "Esta copia está cifrada: introduzca su clave"
        ))
        .with_detail("reason", "key_needed"),
        ReadError::WrongKey => {
            ApiError::bad_request(crate::text!("Cette clé ne déchiffre pas la sauvegarde", "This key does not decrypt the backup", "Esta clave no descifra la copia"))
                .with_detail("reason", "wrong_key")
        }
        ReadError::TooOld => ApiError::bad_request(crate::text!(
            "Cette sauvegarde est chiffrée d'une façon trop ancienne : faites-en une nouvelle",
            "This backup is encrypted in a way too old: make a new one",
            "Esta copia está cifrada de una forma demasiado antigua: haga una nueva"
        )),
        ReadError::TooBig(name) => ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            crate::text!("Un fichier de la sauvegarde est trop gros : {0}", "A file of the backup is too large: {0}", "Un archivo de la copia es demasiado grande: {0}", name),
        ),
        ReadError::Broken(cause) => {
            ApiError::bad_request(crate::text!("Cette sauvegarde est incomplète ou abîmée", "This backup is incomplete or damaged", "Esta copia está incompleta o dañada"))
                .with_cause(cause)
        }
    }
}

/// `POST /api/import/analyze?source=homeassistant|gladys|jeedom|domoticz|openhab`: the backup as the body, its key (if any) in
/// `Breezone-Backup-Key`. Reads it and gives the report.
pub async fn analyze(State(state): State<AppState>, AdminUser(admin): AdminUser, Query(q): Query<AnalyzeQuery>, request: Request) -> ApiResult<Json<Told>> {
    let key = request.headers().get(KEY_HEADER).map(|v| Zeroizing::new(String::from_utf8_lossy(v.as_bytes()).trim().to_string())).filter(|k| !k.is_empty());
    let (tx, rx) = tokio::sync::mpsc::channel::<std::io::Result<axum::body::Bytes>>(8);
    let aside = sqlite::aside(&state.cfg.data_dir);
    let reading = tokio::task::spawn_blocking(move || imp::read(q.source, ChannelReader::new(rx), key.as_deref().map(String::as_str), &aside));

    let mut body = request.into_body().into_data_stream();
    let mut sent = 0u64;
    let mut too_large = false;
    let mut wanted = true;
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(|e| std::io::Error::other(e.to_string()));
        if let Ok(c) = &chunk {
            sent += c.len() as u64;
            if sent > imp::MAX_BACKUP {
                too_large = true;
                let _ = tx.send(Err(std::io::Error::other("too large"))).await;
                break;
            }
        }
        // The reader gave up (a wrong key): the rest is let go by. A browser cut while it sends
        // tells of a lost connection, never of the answer.
        if chunk.is_err() || !wanted {
            if chunk.is_err() {
                let _ = tx.send(chunk).await;
                break;
            }
            continue;
        }
        wanted = tx.send(chunk).await.is_ok();
    }
    drop(tx);

    let home = reading.await.map_err(|e| ApiError::internal(e.to_string()))?;
    if too_large {
        return Err(ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, crate::text!("64 Go au plus", "64 GB at most", "64 GB como máximo")));
    }
    let home = home.map_err(|e| read_error(e, q.source))?;
    let report = report::build(String::new(), q.source, &home);
    let id = imp::keep(admin.id, q.source, home);
    told(&state, Report { id, ..report }).await
}

pub(super) fn gone() -> ApiError {
    ApiError::not_found(crate::text!(
        "Cette lecture a expiré : envoyez la sauvegarde à nouveau",
        "This reading has expired: send the backup again",
        "Esta lectura ha caducado: envíe la copia de nuevo"
    ))
}

/// `GET /api/import/{id}`: the report again.
pub async fn report(State(state): State<AppState>, AdminUser(admin): AdminUser, Path(id): Path<String>) -> ApiResult<Json<Told>> {
    let report = imp::with(admin.id, &id, |s| report::build(id.clone(), s.source, &s.home)).ok_or_else(gone)?;
    told(&state, report).await
}

/// `DELETE /api/import/{id}`: forgets what was read (its secrets with it).
pub async fn forget(AdminUser(admin): AdminUser, Path(id): Path<String>) -> ApiResult<StatusCode> {
    if imp::forget(admin.id, &id) {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(gone())
    }
}
