use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn service() {
    testing::respond("GET", API, |headers, _| {
        let pool = |id: &str, title: &str, t: f64| json!([{"id": id, "title": title, "mode": "STANDARD", "hasAnActionRequired": true, "latestMeasure": {"temperature": t, "ph": 7.253, "orp": 712, "measuredAt": "2026-07-01T10:00:00Z"}, "advice": {"filtrationDuration": 9.5}}]);
        let (status, v) = match headers.iter().find(|(k, _)| *k == "x-api-key").unwrap().1 {
            "k1" => (200, pool("p-1", "Piscine", 26.44)),
            "k2" => (200, pool("p-2", "Spa", 36.0)),
            "winter" => (200, json!([{"id": "p-3", "title": "", "latestMeasure": null, "advice": {}}])),
            _ => (403, Value::Null),
        };
        host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
    });
}

fn source(key: &str) -> Iopool {
    testing::open(json!({}), Some(json!({"api_key": key})))
}

#[test]
fn reads_the_pool() {
    testing::reset();
    service();
    let s = testing::check(&source("k1"), MANIFEST);
    assert_eq!(s["p-1"]["temperature"], 26.4);
    assert_eq!(s["p-1/ph"], json!({"value": 7.25, "unit": "pH"}).as_object().unwrap().clone());
    assert_eq!((s["p-1/orp"]["value"].clone(), s["p-1/filtration"]["value"].clone(), s["p-1/action"]["code"].clone()), (json!(712.0), json!(9.5), json!("yes")));
    assert!(source("winter").read().unwrap().is_empty(), "nothing measured");
}

#[test]
fn each_installation_has_its_own_pools() {
    testing::reset();
    service();
    let name = |k: &str| source(k).describe().unwrap().devices[0].name.clone();
    assert_eq!((name("k1"), name("k2")), ("Piscine".into(), "Spa".into()));
    assert!(source("k2").read().unwrap().iter().all(|(r, _)| r.starts_with("p-2")));
    assert!(matches!(source("no").describe(), Err(Error::Invalid(_))));
}
