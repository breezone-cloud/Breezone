//! The menus of the installations (see `menu`).

use super::{now, Db};
use crate::menu::Item;

/// Without one, or with one this version cannot read: the menu as it comes.
pub async fn menu(db: &Db, installation_id: i64) -> sqlx::Result<Vec<Item>> {
    let kept: Option<String> = sqlx::query_scalar("SELECT items FROM menus WHERE installation_id = ?").bind(installation_id).fetch_optional(db).await?;
    Ok(kept.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

/// Changes the menu kept, in one go: two changes at once do not lose each other's dashboards.
/// Nothing is written when `change` fails.
pub async fn change_menu<T, E: From<sqlx::Error>>(db: &Db, installation_id: i64, change: impl FnOnce(&mut Vec<Item>) -> Result<T, E>) -> Result<T, E> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let kept: Option<String> = sqlx::query_scalar("SELECT items FROM menus WHERE installation_id = ?").bind(installation_id).fetch_optional(&mut *tx).await?;
    let mut items: Vec<Item> = kept.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let before: Vec<String> = items.iter().filter(|i| i.board.is_some()).map(|i| i.id.clone()).collect();
    let done = change(&mut items)?;
    let text = serde_json::to_string(&items).map_err(|e| sqlx::Error::Encode(e.into()))?;
    sqlx::query(
        "INSERT INTO menus (installation_id, items, updated_at) VALUES (?, ?, ?) \
         ON CONFLICT (installation_id) DO UPDATE SET items = excluded.items, updated_at = excluded.updated_at",
    )
    .bind(installation_id)
    .bind(text)
    .bind(now())
    .execute(&mut *tx)
    .await?;
    // A dashboard that is gone takes everyone's layout of it.
    for id in before.iter().filter(|id| !items.iter().any(|i| &i.id == *id)) {
        sqlx::query("DELETE FROM dashboards WHERE installation_id = ? AND page = ?").bind(installation_id).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(done)
}
