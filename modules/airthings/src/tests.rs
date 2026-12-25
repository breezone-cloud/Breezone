use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn given(path: &str, v: Value) {
    testing::respond("GET", &format!("{API}{path}"), move |_, _| host::Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() });
}

/// Two API clients, each with its account: nothing goes to the wrong one.
fn service() {
    testing::respond("POST", TOKEN, |headers, _| {
        let auth = headers.iter().find(|(k, _)| *k == "Authorization").unwrap().1;
        let who = String::from_utf8(base64::engine::general_purpose::STANDARD.decode(auth.trim_start_matches("Basic ")).unwrap()).unwrap();
        let (status, body) = match who.as_str() {
            "one:s1" => (200, json!({"access_token": "t1", "expires_in": 3600})),
            "two:s2" => (200, json!({"access_token": "t2", "expires_in": 3600})),
            _ => (401, json!({"error": "invalid_client"})),
        };
        host::Answer { status, headers: vec![], body: body.to_string().into_bytes() }
    });
    let of = |path: &str, one: Value, two: Value| {
        testing::respond("GET", &format!("{API}{path}"), move |headers, _| {
            let v = if headers.contains(&("Authorization", "Bearer t1")) { &one } else { &two };
            host::Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
        });
    };
    of("/accounts", json!({"accounts": [{"id": "a-1"}]}), json!({"accounts": [{"id": "a-2"}]}));
    let list = |serial: &str| json!({"devices": [{"serialNumber": serial, "name": "Cave", "type": "WAVE_PLUS", "sensors": ["temp", "co2", "radonShortTermAvg"]}, {"serialNumber": "HUB1", "type": "HUB", "sensors": []}]});
    let line = |serial: &str, temp: f64| json!({"serialNumber": serial, "batteryPercentage": 90, "sensors": [{"sensorType": "temp", "value": temp, "unit": "f"}, {"sensorType": "co2", "value": 700, "unit": "ppm"}, {"sensorType": "radonShortTermAvg", "value": 2, "unit": "pci"}]});
    for (account, serial, temp) in [("a-1", "2930001", 68.0), ("a-2", "2930002", 50.0)] {
        given(&format!("/accounts/{account}/devices"), list(serial));
        given(&format!("/accounts/{account}/sensors?unit=metric"), json!({"results": [line(serial, temp)], "hasNext": false, "totalPages": 1}));
    }
}

fn source(id: &str, secret: &str) -> Airthings {
    testing::open(json!({"client_id": id}), Some(json!({"client_secret": secret})))
}

#[test]
fn reads_the_monitors() {
    testing::reset();
    testing::set_now(1_000);
    service();
    let a = source("one", "s1");
    let s = testing::check(&a, MANIFEST);
    assert_eq!(s["2930001"], json!({"temperature": 20.0, "co2": 700.0, "battery": 90.0}).as_object().unwrap().clone());
    assert_eq!(s["2930001/radon"], json!({"value": 74.0, "unit": "Bq/m³"}).as_object().unwrap().clone());
    assert_eq!(s.len(), 2, "the hub measures nothing");
    // The token is kept, then asked again when it ends.
    let tokens = || testing::requests().iter().filter(|r| r.contains("/v1/token")).count();
    a.read().unwrap();
    assert_eq!(tokens(), 1);
    testing::set_now(4_600);
    a.read().unwrap();
    assert_eq!(tokens(), 2);
}

#[test]
fn all_the_pages() {
    testing::reset();
    service();
    let page = |n: i64, more: bool| json!({"results": [{"serialNumber": format!("S{n}"), "sensors": [{"sensorType": "temp", "value": n, "unit": "c"}]}], "hasNext": more, "totalPages": 2});
    given("/accounts/a-1/sensors?unit=metric", page(1, true));
    given("/accounts/a-1/sensors?unit=metric&pageNumber=2", page(2, true));
    assert_eq!(source("one", "s1").read().unwrap().len(), 2);
}

#[test]
fn each_installation_has_its_own_account() {
    testing::reset();
    service();
    let temp = |a: &Airthings| a.read().unwrap()[0].clone();
    let (a, b) = (temp(&source("one", "s1")), temp(&source("two", "s2")));
    assert_eq!((a.0.as_str(), b.0.as_str()), ("2930001", "2930002"));
    assert_eq!((a.1["temperature"].clone(), b.1["temperature"].clone()), (json!(20.0), json!(10.0)));
    assert!(matches!(source("one", "s2").read(), Err(Error::Invalid(m)) if m.contains("Airthings")));
}
