#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;
use std::collections::HashMap;

const MANIFEST: &str = include_str!("../manifest.json");
const NONE: i64 = -32768;

fn washer(status: i64) -> Value {
    json!({
        "ident": {"type": {"value_raw": 1}, "deviceName": ""},
        "state": {
            "status": {"value_raw": status}, "ProgramID": {"value_raw": 1, "value_localized": "Cottons"}, "programPhase": {"value_raw": 260, "value_localized": "Main wash"},
            "remainingTime": [1, 25], "startTime": [0, 0], "signalDoor": false, "light": null,
            "temperature": [{"value_raw": NONE}], "targetTemperature": [{"value_raw": NONE}],
            "ecoFeedback": {"currentEnergyConsumption": {"value": 0.4, "unit": "kWh"}, "currentWaterConsumption": {"value": 12.5, "unit": "l"}}
        }
    })
}

fn home() -> Value {
    json!({
        "W1": washer(5),
        "F1": {"ident": {"type": {"value_raw": 21}, "deviceName": "Frigo"}, "state": {"status": {"value_raw": 5}, "signalDoor": true, "light": null, "remainingTime": [0, 0], "startTime": [0, 0],
            "temperature": [{"value_raw": 400}, {"value_raw": -1800}, {"value_raw": NONE}], "targetTemperature": [{"value_raw": 400}, {"value_raw": -1800}, {"value_raw": NONE}]}},
        "O1": {"ident": {"type": {"value_raw": 12}, "deviceName": "Four"}, "state": {"status": {"value_raw": 1}, "signalDoor": false, "light": 2, "remainingTime": [0, 0], "startTime": [0, 0], "temperature": [{"value_raw": 2150}]}},
        "R1": {"ident": {"type": {"value_raw": 23}, "deviceName": "Robot"}, "state": {"status": {"value_raw": 2}, "ProgramID": {"value_raw": 3}, "programPhase": {"value_raw": 5889}, "batteryLevel": 65}},
        "H1": {"ident": {"type": {"value_raw": 27}}, "state": {"status": {"value_raw": 255}}}
    })
}

fn cloud(devices: &Value) {
    testing::reset();
    testing::access_token("tok");
    testing::answer_json("GET", "/v1/devices?", devices);
    testing::answer_json("GET", "/v1/devices/F1/actions", &json!({"targetTemperature": [{"zone": 1, "min": 2, "max": 8}]}));
    testing::respond("PUT", "/actions", |_, body| {
        host::log("sent", std::str::from_utf8(body).unwrap());
        host::Answer { status: 204, headers: vec![], body: vec![] }
    });
}

fn open() -> Miele {
    testing::open(json!({}), None)
}

fn sent() -> Vec<String> {
    let puts: Vec<String> =
        testing::requests().into_iter().filter(|r| r.starts_with("PUT")).map(|r| r.split("/devices/").nth(1).unwrap().split('/').next().unwrap().to_string()).collect();
    puts.into_iter().zip(testing::logs().into_iter().filter(|(l, _)| l == "sent")).map(|(id, (_, body))| format!("{id} {body}")).collect()
}

fn one(k: &str, v: Value) -> State {
    State::from_iter([(k.to_string(), v)])
}

#[test]
fn what_each_appliance_says() {
    cloud(&home());
    let m = open();
    let s: HashMap<String, State> = testing::check(&m, MANIFEST);
    assert_eq!((&s["W1"]["text"], &s["W1"]["value"], &s["W1/program"]["text"]), (&json!("En cours"), &json!(85), &json!("Cottons – Main wash")));
    assert_eq!((&s["W1/energy"]["value"], &s["W1/water"]["value"], &s["W1/power"]["on"], &s["W1/door"]["open"]), (&json!(0.4), &json!(12.5), &json!(true), &json!(false)));
    assert_eq!((&s["F1"]["text"], &s["F1/temperature2"]["value"], &s["F1/door"]["open"]), (&json!("En marche"), &json!(-18.0), &json!(true)));
    assert_eq!((&s["F1/target1"]["min"], &s["F1/target2"]["max"]), (&json!(2.0), &json!(-14.0)), "told, else usual");
    assert!(!s.contains_key("F1/temperature3"));
    assert_eq!((&s["O1"]["text"], &s["O1/temperature"]["value"], &s["O1/light"]["on"], &s["O1/program"]["text"]), (&json!("Éteint"), &json!(21.5), &json!(false), &json!("—")));
    assert_eq!((&s["R1"]["status"], &s["R1"]["battery"], &s["R1"]["fan_speed"]), (&json!("cleaning"), &json!(65), &json!("turbo")));
    assert_eq!(s["H1"]["text"], json!("Déconnecté"));
    assert_eq!(m.describe().unwrap().devices.iter().find(|d| d.reference == "W1").unwrap().name, "Lave-linge");
}

#[test]
fn what_may_be_asked() {
    cloud(&home());
    let m = open();
    m.describe().unwrap();
    m.act("W1/start", "generic.button", "press", &State::new()).unwrap();
    m.act("W1/power", "generic.switch", "set", &one("on", json!(false))).unwrap();
    m.act("F1/target1", "generic.number", "set", &one("value", json!(20))).unwrap();
    m.act("F1/superfreezing", "generic.switch", "set", &one("on", json!(true))).unwrap();
    m.act("O1/light", "light", "set", &one("on", json!(true))).unwrap();
    m.act("R1", "vacuum", "set", &one("fan_speed", json!("quiet"))).unwrap();
    assert_eq!(
        sent(),
        [
            r#"W1 {"processAction":1}"#,
            r#"W1 {"powerOff":true}"#,
            r#"F1 {"targetTemperature":[{"value":8,"zone":1}]}"#,
            r#"F1 {"processAction":4}"#,
            r#"O1 {"light":1}"#,
            r#"R1 {"programId":4}"#
        ]
    );
}

#[test]
fn nothing_that_heats_food_is_driven() {
    cloud(&home());
    let m = open();
    m.describe().unwrap();
    for (r, t, a, p) in [
        ("O1/power", "generic.switch", "set", one("on", json!(true))),
        ("O1/start", "generic.button", "press", State::new()),
        ("O1/target1", "generic.number", "set", one("value", json!(200))),
        ("H1/power", "generic.switch", "set", one("on", json!(true))),
        ("H1/start", "generic.button", "press", State::new()),
    ] {
        assert!(matches!(m.act(r, t, a, &p), Err(Error::Unsupported(_))), "{r}");
    }
    assert!(sent().is_empty());
}

#[test]
fn a_program_that_ends_is_told_once() {
    cloud(&json!({"W1": washer(7)}));
    let m = open();
    m.read().unwrap();
    assert!(testing::presses().is_empty(), "ended before Breezone started");
    testing::answer_json("GET", "/v1/devices?", &json!({"W1": washer(5)}));
    m.read().unwrap();
    testing::answer_json("GET", "/v1/devices?", &json!({"W1": washer(7)}));
    m.read().unwrap();
    m.read().unwrap();
    assert_eq!(testing::presses(), [("W1/finished".to_string(), 1, "single".to_string())]);
}

#[test]
fn what_miele_refuses_is_told() {
    cloud(&home());
    let m = open();
    m.describe().unwrap();
    testing::respond("PUT", "/devices/O1/actions", |_, _| host::Answer { status: 400, headers: vec![], body: vec![] });
    testing::answer("GET", "/v1/devices?", 401, "");
    assert!(matches!(m.read(), Err(Error::Invalid(e)) if e.contains("connectez à nouveau")));
}

#[test]
fn the_account_is_linked_with_a_code() {
    testing::reset();
    testing::account("miele", &json!({"client_id": "id 1", "client_secret": "s"}));
    let asked = Account::check().unwrap_err();
    assert!(matches!(&asked, Error::Invalid(m) if m.contains("client_id=id%201&") && m.contains("redirect_uri=https%3A%2F%2Flocalhost%2Fbreezone")));

    cloud(&home());
    testing::account("miele", &json!({"client_id": "id", "client_secret": "s", "code": "https://localhost/breezone?code=FR_abc%3D&state=breezone"}));
    testing::respond("POST", TOKEN_URL, |_, body| {
        assert!(std::str::from_utf8(body).unwrap().contains("code=FR_abc%3D&"));
        host::Answer { status: 200, headers: vec![], body: json!({"access_token": "a", "refresh_token": "r", "expires_in": 100}).to_string().into_bytes() }
    });
    Account::check().unwrap();
    assert_eq!(code_of("https://localhost/breezone"), None);
}

/// Two accounts: an order for an appliance of the other is refused before it leaves.
#[test]
fn nothing_of_another_installation_shows() {
    cloud(&json!({"W1": washer(5)}));
    let m = open();
    let described = format!("{:?}{}", m.describe().unwrap().devices, m.diagnostic().unwrap());
    assert!(!described.contains("F1"));
    assert!(m.act("F1/superfreezing", "generic.switch", "set", &one("on", json!(true))).is_err());
    assert!(sent().is_empty());
}
