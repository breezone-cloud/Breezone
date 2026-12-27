//! The plan of the home (see `home_plan`).

use super::{now, Db};
use sqlx::Executor;

/// The plan and its revision.
pub async fn home_plan(db: &Db) -> sqlx::Result<Option<(String, i64)>> {
    sqlx::query_as("SELECT plan, revision FROM home_plan WHERE id = 1").fetch_optional(db).await
}

/// Keeps the plan over the one of this revision (0: none yet). `false` when another came between.
pub async fn set_home_plan(db: &Db, plan: &str, over: i64) -> sqlx::Result<bool> {
    let done = if over == 0 {
        sqlx::query("INSERT INTO home_plan (id, plan, revision, updated_at) VALUES (1, ?, 1, ?) ON CONFLICT (id) DO NOTHING").bind(plan).bind(now()).execute(db).await?
    } else {
        sqlx::query("UPDATE home_plan SET plan = ?, revision = revision + 1, updated_at = ? WHERE id = 1 AND revision = ?").bind(plan).bind(now()).bind(over).execute(db).await?
    };
    Ok(done.rows_affected() > 0)
}

pub async fn delete_home_plan(db: &Db) -> sqlx::Result<bool> {
    Ok(sqlx::query("DELETE FROM home_plan").execute(db).await?.rows_affected() > 0)
}

/// Changes the plan kept, when `change` says it did.
async fn edit(db: &Db, change: impl Fn(&mut serde_json::Value) -> bool) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    let kept: Option<String> = sqlx::query_scalar("SELECT plan FROM home_plan WHERE id = 1").fetch_optional(&mut *tx).await?;
    let Some(mut plan) = kept.and_then(|p| serde_json::from_str::<serde_json::Value>(&p).ok()) else { return Ok(()) };
    if change(&mut plan) {
        tx.execute(sqlx::query("UPDATE home_plan SET plan = ?, revision = revision + 1, updated_at = ? WHERE id = 1").bind(plan.to_string()).bind(now())).await?;
        tx.commit().await?;
    }
    Ok(())
}

/// Takes devices that are gone out of the plan.
pub async fn drop_placed_devices(db: &Db, devices: &[i64]) -> sqlx::Result<()> {
    if devices.is_empty() {
        return Ok(());
    }
    edit(db, |plan| {
        let Some(placed) = plan["devices"].as_array_mut() else { return false };
        let before = placed.len();
        placed.retain(|p| !p["device_id"].as_i64().is_some_and(|d| devices.contains(&d)));
        placed.len() != before
    })
    .await
}

/// The rooms of the plan that were this one keep their outline, without it.
pub async fn drop_plan_room(db: &Db, room_id: i64) -> sqlx::Result<()> {
    edit(db, |plan| {
        let mut changed = false;
        for b in plan["buildings"].as_array_mut().into_iter().flatten() {
            for l in b["levels"].as_array_mut().into_iter().flatten() {
                for r in l["rooms"].as_array_mut().into_iter().flatten() {
                    if r["room_id"].as_i64() == Some(room_id) {
                        r.as_object_mut().map(|r| r.remove("room_id"));
                        changed = true;
                    }
                }
            }
        }
        changed
    })
    .await
}
