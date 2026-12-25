use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn ts(s: &str) -> i64 {
    DateTime::parse_from_rfc3339(s).unwrap().timestamp()
}

/// Half hours from `from`, 1 kW from 10:00 to 14:00 (UTC) each day.
fn forecasts(from: &str, count: i64) -> Value {
    let list: Vec<Value> = (1..=count)
        .map(|i| {
            let end = DateTime::from_timestamp(ts(from) + i * 1800, 0).unwrap();
            let start = end - chrono::TimeDelta::minutes(30);
            json!({"period_end": end.format("%Y-%m-%dT%H:%M:%S.0000000Z").to_string(), "period": "PT30M", "pv_estimate": if (10..14).contains(&start.hour()) { 1.0 } else { 0.0 }})
        })
        .collect();
    json!({"forecasts": list})
}

fn source(key: &str) -> Solcast {
    testing::open(json!({"timezone": "UTC"}), Some(json!({"api_key": key})))
}

#[test]
fn two_roofs_added_up() {
    testing::reset();
    testing::set_now(ts("2026-06-01T04:00:00Z"));
    testing::answer_json("GET", "/rooftop_sites?format=json", &json!({"sites": [{"resource_id": "aa-1"}, {"resource_id": "bb-2"}]}));
    testing::answer_json("GET", "/forecasts?format=json", &forecasts("2026-06-01T04:00:00Z", 144));
    let s = source("key");
    let read = testing::check(&s, MANIFEST);
    assert_eq!(read[REFERENCE], json!({"power": 0.0, "energy_today": 8.0, "energy_remaining": 8.0, "energy_tomorrow": 8.0}).as_object().unwrap().clone());
    assert_eq!(testing::requests().len(), 3, "its roofs, then a forecast each");
    // Later in the day: 5 refreshes for 2 roofs over 16 hours, the morning is kept.
    testing::set_now(ts("2026-06-01T07:00:00Z"));
    s.read().unwrap();
    assert_eq!(testing::requests().len(), 3);
    testing::set_now(ts("2026-06-01T12:00:00Z"));
    testing::answer_json("GET", "/forecasts?format=json", &forecasts("2026-06-01T12:00:00Z", 144));
    let read = s.read().unwrap()[0].1.clone();
    assert_eq!((read["power"].clone(), read["energy_today"].clone(), read["energy_remaining"].clone()), (json!(2000.0), json!(8.0), json!(4.0)));
    assert_eq!(testing::requests().len(), 5);
    assert_eq!(Driver::forecast(&s, REFERENCE).unwrap()[0].points.len(), 160);
    // After a restart, from what is kept; nothing at night.
    testing::set_now(ts("2026-06-01T23:00:00Z"));
    source("key").read().unwrap();
    assert_eq!(testing::requests().len(), 5);
}

#[test]
fn the_limit_of_the_day_and_a_refused_key() {
    testing::reset();
    testing::set_now(ts("2026-06-01T08:00:00Z"));
    testing::answer("GET", "/rooftop_sites", 429, "");
    let s = source("key");
    assert!(matches!(s.read(), Err(Error::Unreachable(m)) if m.contains("limite")));
    assert!(s.read().is_err());
    assert_eq!(testing::requests().len(), 1, "not asked again before an hour");
    testing::reset();
    testing::answer("GET", "/rooftop_sites", 403, "");
    assert!(matches!(source("wrong").describe(), Err(Error::Invalid(_))));
    testing::reset();
    testing::answer_json("GET", "/rooftop_sites", &json!({"sites": []}));
    assert!(matches!(source("empty").describe(), Err(Error::Invalid(m)) if m.contains("aucun panneau")));
    assert!(Solcast::open(json!({}), None).is_err());
}

#[test]
fn two_accounts() {
    testing::reset();
    testing::set_now(ts("2026-06-01T10:15:00Z"));
    testing::respond("GET", "/rooftop_sites?", |h, _| {
        let id = if h.contains(&("Authorization", "Bearer A")) { "a" } else { "b" };
        host::Answer { status: 200, headers: vec![], body: json!({"sites": [{"resource_id": id}]}).to_string().into_bytes() }
    });
    testing::answer_json("GET", "/rooftop_sites/a/", &forecasts("2026-06-01T10:00:00Z", 144));
    testing::answer_json("GET", "/rooftop_sites/b/", &json!({"forecasts": [{"period_end": "2026-06-03T00:00:00Z", "period": "PT30M", "pv_estimate": 0}]}));
    assert_eq!(source("A").read().unwrap()[0].1["power"], json!(1000.0));
    let of_a = testing::swap_store(Default::default());
    assert_eq!(source("B").read().unwrap()[0].1["power"], json!(0.0));
    assert!(!testing::swap_store(of_a).is_empty());
}
