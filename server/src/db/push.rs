//! The phones that receive the notifications (`push_phones`).

use super::{now, Db};
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow)]
pub struct PushPhone {
    pub session_id: i64,
    #[sqlx(rename = "ref")]
    pub reference: String,
    pub platform: String,
    pub token: String,
    /// Encrypted with the key of the server.
    pub key: String,
    /// `false`: switched off, by an administrator or on the phone.
    pub enabled: bool,
    pub created_at: i64,
    pub last_sent_at: Option<i64>,
    pub last_error: Option<String>,
    /// The name of the device session.
    pub name: String,
    pub user_id: i64,
}

/// Registers the phone of a session, in place of what it had, switched off as it was unless
/// `enabled` tells; the same phone signed in again
/// leaves its older session without notifications (it would get each one twice).
pub async fn set_push_phone(db: &Db, session_id: i64, reference: &str, platform: &str, token: &str, key: &str, enabled: Option<bool>) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    let was: Option<bool> = sqlx::query_scalar("SELECT enabled FROM push_phones WHERE session_id = ?").bind(session_id).fetch_optional(&mut *tx).await?;
    sqlx::query("DELETE FROM push_phones WHERE token = ? OR session_id = ?").bind(token).bind(session_id).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO push_phones (session_id, ref, platform, token, key, enabled, created_at) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(session_id)
        .bind(reference)
        .bind(platform)
        .bind(token)
        .bind(key)
        .bind(enabled.or(was).unwrap_or(true))
        .bind(now())
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

pub async fn push_phone(db: &Db, session_id: i64) -> sqlx::Result<Option<PushPhone>> {
    sqlx::query_as("SELECT p.*, s.device_name AS name, s.user_id FROM push_phones p JOIN sessions s ON s.id = p.session_id WHERE p.session_id = ?")
        .bind(session_id)
        .fetch_optional(db)
        .await
}

/// Every phone registered; a session past its end no longer receives anything.
pub async fn push_phones(db: &Db) -> sqlx::Result<Vec<PushPhone>> {
    sqlx::query_as("SELECT p.*, s.device_name AS name, s.user_id FROM push_phones p JOIN sessions s ON s.id = p.session_id WHERE s.expires_at > ?").bind(now()).fetch_all(db).await
}

/// `false` when this session of this user has no phone registered.
pub async fn enable_push_phone(db: &Db, user_id: i64, session_id: i64, enabled: bool) -> sqlx::Result<bool> {
    let r = sqlx::query("UPDATE push_phones SET enabled = ?1 WHERE session_id = (SELECT id FROM sessions WHERE id = ?2 AND user_id = ?3)")
        .bind(enabled)
        .bind(session_id)
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

/// `false` when the session had none.
pub async fn delete_push_phone(db: &Db, session_id: i64) -> sqlx::Result<bool> {
    Ok(sqlx::query("DELETE FROM push_phones WHERE session_id = ?").bind(session_id).execute(db).await?.rows_affected() > 0)
}

/// Removes a phone the relay no longer knows, unless it registered again meanwhile.
pub async fn forget_push_token(db: &Db, token: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM push_phones WHERE token = ?").bind(token).execute(db).await?;
    Ok(())
}

pub async fn note_push(db: &Db, session_id: i64, error: Option<&str>) -> sqlx::Result<()> {
    sqlx::query("UPDATE push_phones SET last_sent_at = CASE WHEN ?1 IS NULL THEN ?2 ELSE last_sent_at END, last_error = ?1 WHERE session_id = ?3")
        .bind(error)
        .bind(now())
        .bind(session_id)
        .execute(db)
        .await?;
    Ok(())
}
