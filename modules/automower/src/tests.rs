use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn bench() -> Rc<RefCell<Vec<Value>>> {
    testing::reset();
    testing::set_now(1_767_225_600);
    testing::account("automower", &json!({"client_id": "key", "client_secret": "secret"}));
    testing::respond("POST", "/oauth2/token", |_, body| {
        let good = body == b"grant_type=client_credentials&client_id=key&client_secret=secret";
        host::Answer {
            status: if good { 200 } else { 400 },
            headers: vec![],
            body: json!({"access_token": "t1", "expires_in": 86399, "scope": "iam:read amc:api"}).to_string().into_bytes(),
        }
    });
    testing::answer_json(
        "GET",
        "/v1/mowers",
        &json!({"data": [{"type": "mower", "id": "0-0", "attributes": {}}, {"type": "mower", "id": "c7233734", "attributes": {
            "system": {"name": "Tondeuse", "model": "HUSQVARNA AUTOMOWER® 430X"},
            "battery": {"batteryPercent": 77},
            "capabilities": {"canConfirmError": true},
            "mower": {"activity": "PARKED_IN_CS", "state": "RESTRICTED", "errorCode": 0},
            "planner": {"nextStartTimestamp": 1_767_258_000_000_i64},
            "metadata": {"connected": true},
            "settings": {"cuttingHeight": 4},
            "statistics": {"totalCuttingTime": 4_464_000}}}]}),
    );
    let sent = Rc::new(RefCell::new(vec![]));
    for path in ["/mowers/c7233734/actions", "/mowers/c7233734/settings", "/mowers/c7233734/errors/confirm"] {
        let log = Rc::clone(&sent);
        testing::respond("POST", path, move |headers, body| {
            assert!(headers.contains(&("X-Api-Key", "key")) && headers.contains(&("Authorization", "Bearer t1")));
            log.borrow_mut().push(serde_json::from_slice::<Value>(body).map_or(Value::Null, |v| v["data"].clone()));
            host::Answer { status: 202, headers: vec![], body: b"{}".to_vec() }
        });
    }
    sent
}

#[test]
fn a_mower_is_read_and_followed() {
    bench();
    let m = testing::open::<Automower>(json!({}), None);
    let s = testing::check(&m, MANIFEST);
    assert_eq!((&s["c7233734"]["on"], &s["c7233734/activity"]["text"], &s["c7233734/battery"]["value"]), (&json!(false), &json!("À sa station"), &json!(77.0)));
    assert_eq!((&s["c7233734/next"]["text"], &s["c7233734/height"]["value"], &s["c7233734/hours"]["value"]), (&json!("01/01 09:00"), &json!(4.0), &json!(1240.0)));
    assert_eq!(testing::subscribed(), [STREAM]);
    let stream = m.garden.borrow().stream.unwrap();
    let say = |v: Value| m.on_message(stream, v.to_string().as_bytes()).unwrap();
    say(json!({"ready": true, "connectionId": "x"}));
    say(json!({"id": "c7233734", "type": "mower-event-v2", "attributes": {"mower": {"activity": "MOWING", "state": "IN_OPERATION", "errorCode": 0}}}));
    say(json!({"id": "c7233734", "type": "battery-event-v2", "attributes": {"battery": {"batteryPercent": 76}}}));
    say(json!({"id": "other", "type": "battery-event-v2", "attributes": {"battery": {"batteryPercent": 1}}}));
    let s = testing::check(&m, MANIFEST);
    assert_eq!((&s["c7233734"]["on"], &s["c7233734/battery"]["value"]), (&json!(true), &json!(76.0)));
    say(json!({"id": "c7233734", "type": "mower-event-v2", "attributes": {"mower": {"activity": "STOPPED_IN_GARDEN", "state": "ERROR", "errorCode": 9}}}));
    let s = testing::check(&m, MANIFEST);
    assert_eq!((&s["c7233734"]["on"], &s["c7233734/problem"]["text"]), (&json!(false), &json!("Coincée")));
    assert_eq!(testing::requests().iter().filter(|r| r.contains("/mowers")).count(), 1);
}

#[test]
fn a_mower_is_commanded() {
    let sent = bench();
    let m = testing::open::<Automower>(json!({}), None);
    let act = |part: &str, action: &str, p: Value| m.act(&format!("c7233734{part}"), "x", action, &p.as_object().unwrap().clone());
    act("/minutes", "set", json!({"value": 90})).unwrap();
    act("", "set", json!({"on": true})).unwrap();
    act("", "set", json!({"on": false})).unwrap();
    act("/schedule", "press", json!({})).unwrap();
    act("/park", "press", json!({})).unwrap();
    act("/pause", "press", json!({})).unwrap();
    act("/confirm", "press", json!({})).unwrap();
    act("/height", "set", json!({"value": 6})).unwrap();
    assert!(act("/other", "press", json!({})).is_err());
    let kind = |k: &str| json!({"type": k});
    assert_eq!(
        *sent.borrow(),
        [
            json!({"type": "Start", "attributes": {"duration": 90}}),
            kind("ParkUntilNextSchedule"),
            kind("ResumeSchedule"),
            kind("ParkUntilFurtherNotice"),
            kind("Pause"),
            Value::Null,
            json!({"type": "settings", "attributes": {"cuttingHeight": 6}}),
        ]
    );
}

#[test]
fn the_application_is_checked() {
    bench();
    Account::check().unwrap();
    assert_eq!(host::account("automower").unwrap()["shown"], json!({"devices": ["Tondeuse"]}));
    testing::answer_json("GET", "/v1/mowers", &json!({"data": []}));
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("no device")));
    testing::account("automower", &json!({"client_id": "key", "client_secret": "other"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("secret")));
}
