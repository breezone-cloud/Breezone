//! The comfort profiles, and the devices they switched off (see `comfort`).

use super::{now, Db, FromRow};

#[derive(Debug, Clone, FromRow, PartialEq)]
pub struct ComfortProfileRow {
    pub id: i64,
    pub name: String,
    /// A colour for the screens ("#ea580c").
    pub color: Option<String>,
    /// `comfort::Settings`, as JSON.
    pub definition: String,
}

pub async fn list_comfort_profiles(db: &Db) -> sqlx::Result<Vec<ComfortProfileRow>> {
    sqlx::query_as("SELECT id, name, color, definition FROM comfort_profiles ORDER BY id").fetch_all(db).await
}

pub async fn insert_comfort_profile(db: &Db, name: &str, color: Option<&str>, definition: &str) -> sqlx::Result<i64> {
    let at = now();
    let r = sqlx::query("INSERT INTO comfort_profiles (name, color, definition, created_at, updated_at) VALUES (?, ?, ?, ?, ?)")
        .bind(name)
        .bind(color)
        .bind(definition)
        .bind(at)
        .bind(at)
        .execute(db)
        .await?;
    Ok(r.last_insert_rowid())
}

pub async fn update_comfort_profile(db: &Db, id: i64, name: &str, color: Option<&str>, definition: &str) -> sqlx::Result<bool> {
    let r = sqlx::query("UPDATE comfort_profiles SET name = ?, color = ?, definition = ?, updated_at = ? WHERE id = ?")
        .bind(name)
        .bind(color)
        .bind(definition)
        .bind(now())
        .bind(id)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn delete_comfort_profile(db: &Db, id: i64) -> sqlx::Result<bool> {
    Ok(sqlx::query("DELETE FROM comfort_profiles WHERE id = ?").bind(id).execute(db).await?.rows_affected() > 0)
}

/// The devices a profile switched off, and when.
pub async fn comfort_off(db: &Db) -> sqlx::Result<Vec<(i64, i64)>> {
    sqlx::query_as("SELECT device_id, at FROM comfort_off").fetch_all(db).await
}

/// A profile switched a device off, or it is on again.
pub async fn set_comfort_off(db: &Db, device_id: i64, off: bool) -> sqlx::Result<()> {
    if off {
        sqlx::query("INSERT INTO comfort_off (device_id, at) VALUES (?, ?) ON CONFLICT (device_id) DO UPDATE SET at = excluded.at").bind(device_id).bind(now()).execute(db).await?;
    } else {
        sqlx::query("DELETE FROM comfort_off WHERE device_id = ?").bind(device_id).execute(db).await?;
    }
    Ok(())
}
