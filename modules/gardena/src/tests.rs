#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const T0: i64 = 1_800_000_000;

fn service(kind: &str, id: &str, attributes: Value) -> Value {
    let a: Attributes = attributes.as_object().unwrap().iter().map(|(k, v)| (k.clone(), json!({"value": v}))).collect();
    json!({"type": kind, "id": id, "attributes": a})
}

fn garden() -> Gardena {
    testing::reset();
    testing::set_now(T0);
    testing::account(ACCOUNT, &json!({"client_id": "key", "client_secret": "s"}));
    testing::answer_json("POST", AUTH, &json!({"access_token": "t1", "expires_in": 86_399}));
    testing::answer_json("GET", &format!("{API}/locations"), &json!({"data": [{"id": "loc-1", "type": "LOCATION", "attributes": {"name": "Mon jardin"}}]}));
    testing::answer_json(
        "GET",
        &format!("{API}/locations/loc-1"),
        &json!({"data": {}, "included": [
            {"type": "DEVICE", "id": "w1", "relationships": {}},
            service("COMMON", "w1", json!({"name": "Arrosage", "batteryState": "NO_BATTERY"})),
            service("VALVE", "w1:1", json!({"name": "Pelouse", "activity": "CLOSED", "state": "OK"})),
            service("VALVE", "w1:2", json!({"name": "Potager", "activity": "SCHEDULED_WATERING", "state": "OK"})),
            service("COMMON", "m1", json!({"name": "SILENO", "batteryLevel": 90, "batteryState": "OK"})),
            service("MOWER", "m1", json!({"activity": "PARKED_PARK_SELECTED", "state": "OK", "operatingHours": 40})),
            service("COMMON", "s1", json!({"name": "Sonde", "batteryLevel": 93, "batteryState": "OK"})),
            service("SENSOR", "s1", json!({"ambientTemperature": 21, "lightIntensity": 15, "soilHumidity": 35, "soilTemperature": 18}))
        ]}),
    );
    testing::answer_json("POST", &format!("{API}/websocket"), &json!({"data": {"attributes": {"url": "wss://ws.gardena.dev/v2?token=x"}}}));
    Gardena::open(json!({}), None).unwrap()
}

fn all(g: &Gardena) -> std::collections::HashMap<String, State> {
    g.read().unwrap().into_iter().collect()
}

#[test]
fn a_garden_is_told() {
    let g = garden();
    let s = testing::check(&g, include_str!("../manifest.json"));
    assert_eq!((&s["w1:1"]["on"], &s["w1:2"]["on"], &s["w1:1/minutes"]["value"]), (&json!(false), &json!(true), &json!(30.0)));
    assert_eq!((&s["m1/activity"]["text"], &s["m1/battery"]["value"], &s["m1/problem"]["code"]), (&json!("À la base"), &json!(90.0), &json!("no")));
    assert_eq!(s["s1"], state(&[("temperature", json!(21.0)), ("illuminance", json!(15.0)), ("battery", json!(93.0))]));
    assert_eq!(s["s1/soilHumidity"]["value"], json!(35.0));
    let names: Vec<String> = g.describe().unwrap().devices.into_iter().map(|d| d.name).collect();
    assert!(names.contains(&"Arrosage – Pelouse".to_string()), "{names:?}");
}

#[test]
fn the_changes_come_by_the_stream_without_a_call() {
    let g = garden();
    g.read().unwrap();
    let asked = testing::requests().len();
    assert_eq!(testing::subscribed(), ["wss://ws.gardena.dev/v2?token=x"]);
    let stream = g.garden.borrow().streams[0];
    g.on_message(stream, service("VALVE", "w1:1", json!({"activity": "MANUAL_WATERING"})).to_string().as_bytes()).unwrap();
    g.on_message(stream + 7, service("VALVE", "w1:2", json!({"activity": "CLOSED"})).to_string().as_bytes()).unwrap();
    assert_eq!(testing::changed_count(), 1);
    testing::set_now(T0 + 3600);
    let s = all(&g);
    assert_eq!((&s["w1:1"]["on"], &s["w1:2"]["on"]), (&json!(true), &json!(true)));
    assert_eq!(testing::requests().len(), asked);
    // Every two hours: the garden, then a new stream.
    testing::set_now(T0 + AGAIN_S);
    g.read().unwrap();
    assert_eq!(testing::requests().len(), asked + 2);
}

#[test]
fn a_valve_waters_for_the_time_chosen_and_a_mower_goes_home() {
    let g = garden();
    let sent = Rc::new(RefCell::new(vec![]));
    for id in ["w1:1", "m1"] {
        let kept = Rc::clone(&sent);
        testing::respond("PUT", &format!("{API}/command/{id}"), move |_, body| {
            let v: Value = serde_json::from_slice(body).unwrap();
            kept.borrow_mut().push((v["data"]["type"].clone(), v["data"]["attributes"].clone()));
            host::Answer { status: 202, headers: vec![], body: vec![] }
        });
    }
    let set = |k: &str, v: Value| state(&[(k, v)]);
    g.act("w1:1/minutes", "generic.number", "set", &set("value", json!(10))).unwrap();
    g.act("w1:1", "generic.switch", "set", &set("on", json!(true))).unwrap();
    g.act("m1/park", "generic.button", "press", &State::new()).unwrap();
    assert_eq!(
        *sent.borrow(),
        [(json!("VALVE_CONTROL"), json!({"command": "START_SECONDS_TO_OVERRIDE", "seconds": 600})), (json!("MOWER_CONTROL"), json!({"command": "PARK_UNTIL_FURTHER_NOTICE"}))]
    );
    assert_eq!(all(&g)["w1:1"]["on"], json!(true));
    assert!(g.act("s1", "generic.switch", "set", &set("on", json!(true))).is_err());
}

#[test]
fn the_account_says_what_is_missing() {
    garden();
    Account::check().unwrap();
    testing::answer("GET", &format!("{API}/locations"), 403, "{}");
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m == NO_API));
    testing::answer("POST", AUTH, 400, "{}");
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m == REFUSED));
}

#[test]
fn what_is_refused_or_empty_does_not_take_the_calls_of_the_week() {
    let refused = |said: &'static str| matches!(Gardena::open(json!({}), None).unwrap().read(), Err(Error::Invalid(m)) if m == said);
    garden();
    testing::answer("POST", AUTH, 400, "{}");
    assert!(refused(REFUSED));
    let asked = testing::requests().len();
    assert!(refused(REFUSED));
    assert_eq!(testing::requests().len(), asked);
    testing::set_now(T0 + AGAIN_S);
    assert!(refused(REFUSED));
    assert_eq!(testing::requests().len(), asked + 1);
    // Checked again by the user: asked at once.
    testing::answer_json("POST", AUTH, &json!({"access_token": "t1", "expires_in": 86_399}));
    Account::check().unwrap();
    // A garden without a device.
    testing::answer_json("GET", &format!("{API}/locations/loc-1"), &json!({"data": {}, "included": []}));
    let g = Gardena::open(json!({}), None).unwrap();
    assert!(g.read().unwrap().is_empty());
    let asked = testing::requests().len();
    g.read().unwrap();
    assert_eq!(testing::requests().len(), asked);
}
