//! Device history.

use super::{Db, FromRow, HashMap};
use sqlx::AssertSqlSafe;

/// A number of a device's state at a point of its history.
#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct DeviceSample {
    pub device_id: i64,
    pub ts: i64,
    pub field: String,
    pub value: f64,
}

/// Held while days of the energy are computed from the history and kept, and while points are added
/// to its past: a day is never kept as computed from a history that has just changed.
pub static ENERGY_DAYS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Id of each device of the configured sources, by `source_id/reference`.
pub async fn source_device_ids(db: &Db) -> sqlx::Result<HashMap<String, i64>> {
    let rows: Vec<(String, i64)> = sqlx::query_as("SELECT source_ref, id FROM devices WHERE source_id IS NOT NULL").fetch_all(db).await?;
    Ok(rows.into_iter().collect())
}

pub async fn insert_device_samples(db: &Db, samples: &[DeviceSample]) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    for s in samples {
        sqlx::query("INSERT OR REPLACE INTO device_samples (device_id, ts, field, value) VALUES (?, ?, ?, ?)")
            .bind(s.device_id)
            .bind(s.ts)
            .bind(&s.field)
            .bind(s.value)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

/// Adds history points where there is none yet (what the hardware kept of a gap): a point
/// Breezone recorded is never replaced. The days of the energy they belong to are computed again.
pub async fn add_device_samples(db: &Db, samples: &[DeviceSample]) -> sqlx::Result<u64> {
    let _settling = ENERGY_DAYS.lock().await;
    let mut tx = db.begin().await?;
    let mut added = 0;
    for s in samples {
        added += sqlx::query("INSERT OR IGNORE INTO device_samples (device_id, ts, field, value) VALUES (?, ?, ?, ?)")
            .bind(s.device_id)
            .bind(s.ts)
            .bind(&s.field)
            .bind(s.value)
            .execute(&mut *tx)
            .await?
            .rows_affected();
    }
    if let (true, Some(from), Some(until)) = (added > 0, samples.iter().map(|s| s.ts).min(), samples.iter().map(|s| s.ts).max()) {
        // A day more on each side: the days are local ones, and a point also ends the span before it.
        sqlx::query("UPDATE energy_days SET basis = NULL WHERE day BETWEEN date(?, 'unixepoch', '-1 day') AND date(?, 'unixepoch', '+1 day')")
            .bind(from)
            .bind(until)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(added)
}

/// History of some devices from `since` to `until` (excluded), sorted by device then time; every
/// field when `fields` is empty.
pub async fn device_samples(db: &Db, devices: &[i64], fields: &[&str], since: i64, until: i64) -> sqlx::Result<Vec<DeviceSample>> {
    // The fields are asked of the base: its key is (device, field, time), without them it reads the
    // whole history of the device, however short the period.
    let only = if fields.is_empty() { String::new() } else { format!("AND field IN ({}) ", vec!["?"; fields.len()].join(", ")) };
    let sql = format!("SELECT device_id, ts, field, value FROM device_samples WHERE device_id = ? {only}AND ts >= ? AND ts < ? ORDER BY ts");
    let mut out = vec![];
    for d in devices {
        let mut query = sqlx::query_as::<_, DeviceSample>(AssertSqlSafe(sql.as_str())).bind(d);
        for f in fields {
            query = query.bind(*f);
        }
        out.extend(query.bind(since).bind(until).fetch_all(db).await?);
    }
    Ok(out)
}

/// The fields of the devices of the modules that have a history: those summed up by the hour, and
/// those read since `since` (not summed up yet).
pub async fn charted_fields(db: &Db, since: i64) -> sqlx::Result<Vec<(i64, String)>> {
    sqlx::query_as(
        "SELECT device_id, field FROM device_hourly GROUP BY device_id, field \
         UNION SELECT device_id, field FROM device_samples WHERE ts >= ? GROUP BY device_id, field",
    )
    .bind(since)
    .fetch_all(db)
    .await
}

/// A period a heater stayed in a mode.
#[derive(Debug, Clone, PartialEq, FromRow, serde::Serialize)]
pub struct ModePeriod {
    pub since: i64,
    pub until: i64,
    pub mode: String,
}

/// The mode of a heater read at `ts`: extends its last period, or starts one where that one ended.
/// Further than `gap` seconds from the last reading, the time between the two is unknown.
pub async fn record_heater_mode(db: &Db, device_id: i64, mode: &str, ts: i64, gap: i64) -> sqlx::Result<()> {
    let last: Option<ModePeriod> =
        sqlx::query_as("SELECT since, until, mode FROM heater_modes WHERE device_id = ? ORDER BY since DESC LIMIT 1").bind(device_id).fetch_optional(db).await?;
    let known = last.filter(|p| ts - p.until <= gap);
    if let Some(p) = known.as_ref().filter(|p| p.mode == mode) {
        sqlx::query("UPDATE heater_modes SET until = MAX(until, ?) WHERE device_id = ? AND since = ?").bind(ts).bind(device_id).bind(p.since).execute(db).await?;
        return Ok(());
    }
    let since = known.map_or(ts, |p| p.until);
    sqlx::query("INSERT OR REPLACE INTO heater_modes (device_id, since, until, mode) VALUES (?, ?, ?, ?)")
        .bind(device_id)
        .bind(since)
        .bind(ts.max(since))
        .bind(mode)
        .execute(db)
        .await?;
    Ok(())
}

/// The modes of a heater from `from` to `until`, cut to that time.
pub async fn heater_modes(db: &Db, device_id: i64, from: i64, until: i64) -> sqlx::Result<Vec<ModePeriod>> {
    sqlx::query_as(
        "SELECT MAX(since, ?2) AS since, MIN(until, ?3) AS until, mode FROM heater_modes \
         WHERE device_id = ?1 AND until > ?2 AND since < ?3 ORDER BY since",
    )
    .bind(device_id)
    .bind(from)
    .bind(until)
    .fetch_all(db)
    .await
}
