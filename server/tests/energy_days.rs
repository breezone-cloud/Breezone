//! The days of the energy page: a past day is computed once and kept, then computed again only when
//! what it comes from changed (its history, the measures, the prices).

mod support;

use breezone_server::db::{self, DeviceSample};
use reqwest::StatusCode;
use serde_json::{json, Value};

struct Home {
    base: String,
    token: String,
    state: breezone_server::AppState,
    device: i64,
}

impl Home {
    /// A home whose grid meter drew 1 200 W for the last days, a point every 5 minutes.
    async fn start(name: &str) -> Self {
        let dir = breezone_server::scratch::dir().join(format!("breezone-energy-days-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cfg = support::config(&dir);
        cfg.scan_port = 9;
        cfg.history_interval_secs = 300;
        let state = breezone_server::init_state(cfg).await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let app = breezone_server::app(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let v: Value =
            reqwest::Client::new().post(format!("{base}/api/setup")).json(&json!({"username":"admin","password":"motdepasse1"})).send().await.unwrap().json().await.unwrap();
        let token = v["access_token"].as_str().unwrap().to_string();

        let source = db::insert_source(&state.db, "shelly", "Compteur", "{}").await.unwrap();
        db::ensure_source_device(&state.db, source, "shelly", "em1:0", "energy.power", "Compteur").await.unwrap();
        let device: i64 = sqlx::query_scalar("SELECT id FROM devices WHERE source_id = ?").bind(source).fetch_one(&state.db).await.unwrap();
        db::set_device_role(&state.db, device, Some("grid"), None, None).await.unwrap();
        // Off the round minutes: a span goes across each midnight.
        let now = db::now().div_euclid(300) * 300 - 100;
        let samples: Vec<_> = (0..70 * 288).map(|i| DeviceSample { device_id: device, ts: now - i * 300, field: "power".into(), value: 1200.0 }).collect();
        db::insert_device_samples(&state.db, &samples).await.unwrap();
        Self { base, token, state, device }
    }

    async fn days(&self, n: u32) -> Vec<Value> {
        let r = reqwest::Client::new().get(format!("{}/api/energy/days?days={n}", self.base)).bearer_auth(&self.token).send().await.unwrap();
        assert_eq!(r.status(), StatusCode::OK);
        r.json().await.unwrap()
    }

    /// Marks what is kept, to tell a day read as kept from a day computed again.
    async fn mark(&self) {
        sqlx::query("UPDATE energy_days SET data = json_set(data, '$.imported', 999.0)").execute(&self.state.db).await.unwrap();
    }
}

const MARK: f64 = 999.0;

fn imported(days: &[Value], back: usize) -> f64 {
    days[days.len() - 1 - back]["imported"].as_f64().unwrap()
}

#[tokio::test]
async fn a_past_day_is_computed_once_and_today_each_time() {
    let home = Home::start("once").await;
    let days = home.days(40).await;
    assert_eq!(days.len(), 40, "more than what is computed at once");
    // 1.2 kW all day long (23 or 25 hours when the clocks change), 0.1 kWh a reading: none is lost
    // where a month computed at once ends.
    for d in &days[..39] {
        let kwh = d["imported"].as_f64().unwrap();
        assert!([27.6, 28.8, 30.0].iter().any(|e| (kwh - e).abs() < 0.01), "{d}");
    }
    home.mark().await;
    let again = home.days(40).await;
    assert_eq!(imported(&again, 2), MARK, "read as kept");
    assert_ne!(imported(&again, 0), MARK, "today goes on");
    assert_eq!(again[39]["day"], days[39]["day"]);
}

#[tokio::test]
async fn the_history_starts_with_its_first_reading_however_far_one_asks() {
    let home = Home::start("range").await;
    let oldest: i64 = sqlx::query_scalar("SELECT MIN(ts) FROM device_samples").fetch_one(&home.state.db).await.unwrap();
    let expected = breezone_server::rollup::local_day(oldest, home.state.cfg.timezone).format("%Y-%m-%d").to_string();
    assert_eq!(home.days(365).await.len(), 365);
    let earlier: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM energy_days WHERE day < ?").bind(&expected).fetch_one(&home.state.db).await.unwrap();
    assert!(earlier > 0, "the empty days are kept, not to be read again each time: {earlier}");
    let range: Value = reqwest::Client::new().get(format!("{}/api/energy/range", home.base)).bearer_auth(&home.token).send().await.unwrap().json().await.unwrap();
    assert_eq!(range["first_day"], expected.as_str());
}

#[tokio::test]
async fn a_day_is_computed_again_when_its_history_or_its_measures_change() {
    let home = Home::start("again").await;
    let before = home.days(5).await;
    home.mark().await;
    // Points added to the day before yesterday (what the meter kept, dated values): that day changes.
    let ts = db::now() - 2 * 86_400;
    let late = |ts| DeviceSample { device_id: home.device, ts, field: "power".into(), value: 1200.0 };
    assert_eq!(db::add_device_samples(&home.state.db, &[late(ts.div_euclid(300) * 300 + 7)]).await.unwrap(), 1);
    let after = home.days(5).await;
    assert!((imported(&after, 2) - imported(&before, 2)).abs() < 0.2, "computed again: {}", after[2]);
    assert_eq!(imported(&after, 4), MARK, "the other days are left alone");

    // The meter now measures the sun: every day tells it.
    home.mark().await;
    db::set_device_role(&home.state.db, home.device, Some("solar"), None, None).await.unwrap();
    let solar = home.days(5).await;
    assert!(solar[2]["imported"].is_null() && solar[2]["production"].as_f64().unwrap() > 20.0, "{}", solar[2]);
}

#[tokio::test]
async fn the_past_days_follow_the_tariff_of_the_home() {
    let home = Home::start("tariff").await;
    let id = db::home_installation(&home.state.db).await.unwrap().expect("the home");
    let cost = |days: &[Value]| days[2]["cost"]["energy"].as_f64();
    assert_eq!(cost(&home.days(5).await), None, "no tariff yet");
    for price in [0.2, 0.4] {
        let tariff = json!({
            "subscription": 15.0,
            "profiles": [{"id": "normal", "name": "Normal", "slots": [{"start": "00:00", "name": "Base", "price": price}]}],
            "calendar": {"day_start": "00:00", "weekdays": ["normal", "normal", "normal", "normal", "normal", "normal", "normal"], "colors": {}}
        });
        sqlx::query("INSERT OR REPLACE INTO electricity_prices (installation_id, valid_from, tariff, updated_at) VALUES (?, '2020-01-01', ?, 0)")
            .bind(id)
            .bind(tariff.to_string())
            .execute(&home.state.db)
            .await
            .unwrap();
        let days = home.days(5).await;
        let expected = imported(&days, 2) * price;
        assert!((cost(&days).unwrap() - expected).abs() < 0.1, "at {price}: {}", days[2]);
    }
}

#[tokio::test]
async fn the_catalog_of_traits_is_not_sent_twice() {
    let home = Home::start("traits").await;
    let get = |lang: &str, tag: Option<String>| {
        let r = reqwest::Client::new().get(format!("{}/api/traits", home.base)).bearer_auth(&home.token).header("Accept-Language", lang);
        tag.map_or(r.try_clone().unwrap(), |t| r.header("If-None-Match", t)).send()
    };
    let first = get("fr", None).await.unwrap();
    let tag = first.headers()["etag"].to_str().unwrap().to_string();
    assert!(!first.json::<Vec<Value>>().await.unwrap().is_empty());
    let again = get("fr", Some(tag)).await.unwrap();
    assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
    assert!(again.bytes().await.unwrap().is_empty());
}
