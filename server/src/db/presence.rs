//! The phones that tell whether their owner is home (`presence_phones`).

use super::{now, Db};
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow)]
pub struct PresencePhone {
    pub session_id: i64,
    /// `None`: its address is not known yet, the network is not asked.
    pub source_id: Option<i64>,
    /// Minutes of silence on the network before it is away.
    pub away_after: i64,
    /// Whether it is home, from what the network and the app say.
    pub there: Option<bool>,
    /// What the network last answered.
    pub net: Option<bool>,
    /// What the app last said, and when.
    pub said: Option<bool>,
    pub said_at: Option<i64>,
    /// The system wakes the app when it leaves the home (iOS).
    pub zone: bool,
    /// The configuration of its source.
    pub config: Option<String>,
    /// `None`: signed out since.
    pub user_id: Option<i64>,
    pub username: Option<String>,
}

const PHONES: &str = "SELECT p.*, c.config, u.id AS user_id, u.username FROM presence_phones p LEFT JOIN sources c ON c.id = p.source_id \
     LEFT JOIN sessions s ON s.id = p.session_id AND s.expires_at > ? LEFT JOIN users u ON u.id = s.user_id";

pub async fn presence_phones(db: &Db) -> sqlx::Result<Vec<PresencePhone>> {
    sqlx::query_as(PHONES).bind(now()).fetch_all(db).await
}

pub async fn presence_phone(db: &Db, session_id: i64) -> sqlx::Result<Option<PresencePhone>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{PHONES} WHERE p.session_id = ?"))).bind(now()).bind(session_id).fetch_optional(db).await
}

/// Makes a phone tell whether its owner is home, or changes where and how long it is looked for.
pub async fn save_presence_phone(db: &Db, session_id: i64, source_id: Option<i64>, away_after: i64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO presence_phones (session_id, source_id, away_after) VALUES (?, ?, ?)
         ON CONFLICT (session_id) DO UPDATE SET source_id = excluded.source_id, away_after = excluded.away_after",
    )
    .bind(session_id)
    .bind(source_id)
    .bind(away_after)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn delete_presence_phone(db: &Db, session_id: i64) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM presence_phones WHERE session_id = ?").bind(session_id).execute(db).await?;
    Ok(())
}

/// What the app says of its phone (`home: None`: it could not tell).
pub async fn note_presence_said(db: &Db, session_id: i64, home: Option<bool>, zone: bool) -> sqlx::Result<()> {
    sqlx::query("UPDATE presence_phones SET zone = ?1, said = COALESCE(?2, said), said_at = CASE WHEN ?2 IS NULL THEN said_at ELSE ?3 END WHERE session_id = ?4")
        .bind(zone)
        .bind(home)
        .bind(now())
        .bind(session_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn note_presence_phone(db: &Db, session_id: i64, there: Option<bool>, net: Option<bool>) -> sqlx::Result<()> {
    sqlx::query("UPDATE presence_phones SET there = ?, net = ? WHERE session_id = ?").bind(there).bind(net).bind(session_id).execute(db).await?;
    Ok(())
}

/// The network saw it come back: what the app said before no longer counts. Not a word said since
/// the row was read (`said_at`).
pub async fn forget_presence_said(db: &Db, session_id: i64, said_at: Option<i64>) -> sqlx::Result<()> {
    sqlx::query("UPDATE presence_phones SET said = NULL, said_at = NULL WHERE session_id = ? AND said_at IS ?").bind(session_id).bind(said_at).execute(db).await?;
    Ok(())
}

pub async fn session_address(db: &Db, session_id: i64) -> sqlx::Result<Option<String>> {
    Ok(sqlx::query_scalar::<_, Option<String>>("SELECT address FROM sessions WHERE id = ?").bind(session_id).fetch_optional(db).await?.flatten())
}

pub async fn note_session_address(db: &Db, session_id: i64, address: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE sessions SET address = ?1 WHERE id = ?2 AND address IS NOT ?1").bind(address).bind(session_id).execute(db).await?;
    Ok(())
}
