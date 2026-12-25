use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn service() {
    testing::respond("POST", &format!("{API}/OAuth2/token"), |_, body| {
        let (status, v) = match std::str::from_utf8(body).unwrap() {
            "grant_type=password&username=a%40example.org&password=p%26w" => (200, json!({"access_token": "t1", "expires_in": 3600})),
            "grant_type=password&username=b%40example.org&password=pw" => (200, json!({"access_token": "t2", "expires_in": 3600})),
            _ => (400, json!({"error": "invalid_grant"})),
        };
        host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
    });
    testing::respond("GET", &format!("{API}/modules"), |headers, _| {
        let v = if headers.contains(&("Authorization", "Bearer t1")) {
            json!([{"Serial": "AB12", "ModuleType_Id": 1}, {"Serial": "HU34", "ModuleType_Id": 2}, {"Serial": "X", "ModuleType_Id": 9}])
        } else {
            json!([{"Serial": "CD56", "ModuleType_Id": 1}])
        };
        host::Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
    });
    for (serial, t) in [("AB12", 26.5), ("CD56", 18.0)] {
        testing::respond("GET", &format!("{API}/modules/{serial}/NewResume"), move |_, _| {
            let v = json!({"Current": {"DateTime": "2026-07-01T10:00:00Z", "Temperature": t, "PH": {"Value": 7.2}, "Desinfectant": {"Value": 1.1}, "OxydoReductionPotentiel": {"Value": 690}, "Battery": {"Deviation": 0.75}}});
            host::Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
        });
    }
    testing::answer_json("GET", &format!("{API}/hub/HU34/state"), &json!({"stateEquipment": 1, "behavior": "planning"}));
}

fn source(email: &str, password: &str) -> Flipr {
    testing::open(json!({"email": email}), Some(json!({"password": password})))
}

#[test]
fn reads_the_pool_and_its_pump() {
    testing::reset();
    service();
    let s = testing::check(&source("a@example.org", "p&w"), MANIFEST);
    assert_eq!(s["AB12"], json!({"temperature": 26.5, "battery": 75.0}).as_object().unwrap().clone());
    assert_eq!((s["AB12/ph"]["value"].clone(), s["AB12/chlorine"]["unit"].clone(), s["AB12/redox"]["value"].clone()), (json!(7.2), json!("mg/L"), json!(690.0)));
    assert_eq!((s["HU34"]["on"].clone(), s["HU34/mode"]["value"].clone()), (json!(true), json!("Programme")));
}

#[test]
fn the_pump() {
    testing::reset();
    service();
    for (method, path) in [("PUT", "mode/manual"), ("PUT", "mode/auto"), ("POST", "Manual/False")] {
        testing::answer(method, &format!("{API}/hub/HU34/{path}"), 200, "");
    }
    let f = source("a@example.org", "p&w");
    f.act("HU34", "generic.switch", "set", &State::from_iter([("on".to_string(), json!(false))])).unwrap();
    f.act("HU34/mode", "generic.select", "set", &State::from_iter([("value".to_string(), json!("Automatique"))])).unwrap();
    let orders: Vec<_> = testing::requests().into_iter().filter(|r| r.contains("/hub/")).collect();
    assert!(orders[0].contains("mode/manual") && orders[1].contains("Manual/False") && orders[2].contains("mode/auto"), "{orders:?}");
    assert!(f.act("AB12", "generic.switch", "set", &State::from_iter([("on".to_string(), json!(true))])).is_err());
}

#[test]
fn each_installation_has_its_own_account() {
    testing::reset();
    service();
    let (a, b) = (source("a@example.org", "p&w").read().unwrap(), source("b@example.org", "pw").read().unwrap());
    assert_eq!((a[0].0.as_str(), b[0].0.as_str(), b.len()), ("AB12", "CD56", 4));
    assert!(matches!(source("a@example.org", "pw").read(), Err(Error::Invalid(_))));
}
