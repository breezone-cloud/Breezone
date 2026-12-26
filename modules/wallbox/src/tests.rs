use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn reply(status: u16, v: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

type Told = Rc<RefCell<Vec<(String, Value)>>>;

fn bench(status: i64) -> Told {
    testing::reset();
    testing::set_now(1_767_225_600);
    testing::account("wallbox", &json!({"email": "someone@example.org", "password": "secret"}));
    testing::respond("GET", "user-api.wall-box.com/users/signin", |headers, _| {
        // someone@example.org:secret
        if headers.contains(&("Authorization", "Basic c29tZW9uZUBleGFtcGxlLm9yZzpzZWNyZXQ=")) {
            reply(200, &json!({"data": {"attributes": {"token": "t-1", "refresh_token": "r-1", "ttl": 1_767_312_000_000_i64, "refresh_token_ttl": 1_769_000_000_000_i64}}}))
        } else {
            reply(403, &json!({"error": "forbidden"}))
        }
    });
    testing::answer_json("GET", "/v3/chargers/groups", &json!({"result": {"groups": [{"id": 1, "chargers": [{"id": 4567, "name": "Pulsar"}]}]}}));
    testing::answer_json(
        "GET",
        "/chargers/status/4567",
        &json!({"status_id": status, "name": "Garage", "charging_power": 7.36, "max_available_power": 32, "added_energy": 3.21, "added_green_energy": 1.5, "charging_time": 1800, "state_of_charge": null,
            "config_data": {"locked": 0, "max_charging_current": 16, "ecosmart": {"enabled": true, "mode": 1}, "serial_number": "123"}}),
    );
    let told: Told = Rc::default();
    for (method, path) in [("PUT", "/v2/charger/4567"), ("POST", "/v3/chargers/4567/remote-action"), ("PUT", "/v4/chargers/4567/eco-smart")] {
        let t = Rc::clone(&told);
        testing::respond(method, path, move |_, body| {
            t.borrow_mut().push((path.rsplit('/').next().unwrap().into(), serde_json::from_slice(body).unwrap()));
            reply(200, &json!({}))
        });
    }
    told
}

fn open() -> Wallbox {
    testing::open(json!({}), None)
}

#[test]
fn a_station_is_read() {
    bench(194);
    let s = testing::check(&open(), MANIFEST);
    assert_eq!(
        s["4567"],
        json!({"status": "charging", "vehicle": true, "paused": false, "locked": false, "session_energy": 3.21, "session_secs": 1800, "limit": 16, "limit_min": 6, "limit_max": 32})
            .as_object()
            .unwrap()
            .clone()
    );
    assert_eq!(s["4567/power"]["power"], 7360.0);
    assert_eq!(s["4567/solar"]["value"], "Solaire seulement");
    assert!(!s.contains_key("4567/car"));
    bench(182);
    let w = open();
    let s = testing::check(&w, MANIFEST);
    assert_eq!((&s["4567"]["paused"], &s["4567/state"]["text"]), (&json!(true), &json!("En pause")));
    assert!(!w.diagnostic().unwrap().to_string().contains("123"));
}

#[test]
fn a_station_is_commanded() {
    let told = bench(182);
    let w = open();
    let act = |r: &str, t: &str, action: &str, p: Value| w.act(r, t, action, &p.as_object().unwrap().clone());
    act("4567", "ev.charger", "start", json!({"limit": 10})).unwrap();
    act("4567", "ev.charger", "stop", json!({})).unwrap();
    act("4567", "ev.charger", "lock", json!({"locked": true})).unwrap();
    act("4567/solar", "generic.select", "set", json!({"value": "Arrêtée"})).unwrap();
    assert!(act("9", "ev.charger", "stop", json!({})).is_err());
    let eco = json!({"data": {"attributes": {"enabled": 0, "mode": 0}, "type": "eco_smart"}});
    let want = [
        ("4567", json!({"maxChargingCurrent": 10})),
        ("remote-action", json!({"action": 1})),
        ("remote-action", json!({"action": 2})),
        ("4567", json!({"locked": 1})),
        ("eco-smart", eco),
    ];
    assert_eq!(*told.borrow(), want.map(|(k, v)| (k.to_string(), v)));
    testing::respond("POST", "/v3/chargers/4567/remote-action", |_, _| reply(403, &json!({})));
    assert!(matches!(act("4567", "ev.charger", "stop", json!({})), Err(Error::Invalid(e)) if e.contains("administrator")));
}

#[test]
fn the_account_is_checked() {
    bench(161);
    Account::check().unwrap();
    assert_eq!(host::account("wallbox").unwrap()["shown"], json!({"devices": ["Pulsar"]}));
    testing::account("wallbox", &json!({"email": "someone@example.org", "password": "other"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("password")));
    // A refusal is said again without insisting, until the account is checked again.
    let refused = || matches!(testing::open::<Wallbox>(json!({}), None).read(), Err(Error::Invalid(e)) if e.contains("password"));
    assert!(refused());
    let asked = testing::requests().len();
    assert!(refused());
    assert_eq!(testing::requests().len(), asked);
    assert!(Account::check().is_err());
    assert!(testing::requests().len() > asked);
}
