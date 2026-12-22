//! The phones that tell whether their owner is home (`presence_phones`).

use super::{now, Db};
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow)]
pub struct PresencePhone {
    pub session_id: i64,
    pub source_id: i64,
    pub there: Option<bool>,
    /// The configuration of its source.
    pub config: String,
    /// `None`: signed out since.
    pub user_id: Option<i64>,
    pub username: Option<String>,
}

const PHONES: &str = "SELECT p.*, c.config, u.id AS user_id, u.username FROM presence_phones p JOIN sources c ON c.id = p.source_id \
     LEFT JOIN sessions s ON s.id = p.session_id AND s.expires_at > ? LEFT JOIN users u ON u.id = s.user_id";

pub async fn presence_phones(db: &Db) -> sqlx::Result<Vec<PresencePhone>> {
    sqlx::query_as(PHONES).bind(now()).fetch_all(db).await
}

pub async fn presence_phone(db: &Db, session_id: i64) -> sqlx::Result<Option<PresencePhone>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{PHONES} WHERE p.session_id = ?"))).bind(now()).bind(session_id).fetch_optional(db).await
}

pub async fn insert_presence_phone(db: &Db, session_id: i64, source_id: i64) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO presence_phones (session_id, source_id) VALUES (?, ?)").bind(session_id).bind(source_id).execute(db).await?;
    Ok(())
}

pub async fn note_presence_phone(db: &Db, session_id: i64, there: Option<bool>) -> sqlx::Result<()> {
    sqlx::query("UPDATE presence_phones SET there = ? WHERE session_id = ?").bind(there).bind(session_id).execute(db).await?;
    Ok(())
}

pub async fn session_address(db: &Db, session_id: i64) -> sqlx::Result<Option<String>> {
    Ok(sqlx::query_scalar::<_, Option<String>>("SELECT address FROM sessions WHERE id = ?").bind(session_id).fetch_optional(db).await?.flatten())
}

pub async fn note_session_address(db: &Db, session_id: i64, address: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE sessions SET address = ?1 WHERE id = ?2 AND address IS NOT ?1").bind(address).bind(session_id).execute(db).await?;
    Ok(())
}
