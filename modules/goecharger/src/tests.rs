use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn charger(host_: &str, serial: &str, change: &Value) {
    let mut v = json!({"sse": serial, "typ": "go-eCharger_V4", "var": 11, "fna": "Garage", "fwv": "56.1", "car": 2, "alw": true,
        "nrg": [231, 232, 230, 0, 15.9, 16.0, 15.8, 3670, 3700, 3630, 0, 11000, 99, 99, 99, 0], "wh": 5230.4, "eto": 1234567, "amp": 16, "ama": 16, "frc": 0, "err": 0,
        "cdi": {"type": 1, "value": 1_800_000}, "dwo": null});
    for (k, x) in change.as_object().unwrap() {
        v[k.as_str()] = x.clone();
    }
    testing::answer_json("GET", &format!("http://{host_}/api/status?"), &v);
    testing::answer_json("GET", &format!("http://{host_}/api/set?"), &json!({"frc": true}));
}

fn source(host_: &str) -> GoE {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn given(host_: &str) -> Vec<String> {
    testing::requests().iter().filter_map(|r| r.strip_prefix(&format!("GET http://{host_}/api/set?"))).map(str::to_string).collect()
}

#[test]
fn a_charge_on_three_phases() {
    testing::reset();
    charger("10.0.8.1", "123456", &json!({}));
    let s = testing::check(&source("10.0.8.1"), MANIFEST);
    assert_eq!(
        s[REFERENCE],
        params(
            json!({"status": "charging", "vehicle": true, "paused": false, "locked": false, "session_energy": 5.23, "session_secs": 1800, "limit": 16, "limit_min": 6, "limit_max": 16,
            "power": 11000.0, "power_a": 3670.0, "power_b": 3700.0, "power_c": 3630.0, "voltage": 231.0, "phases": 3, "energy_in": 1234.567})
        )
    );
}

#[test]
fn states_and_commands() {
    testing::reset();
    for (change, status, paused) in [
        (json!({"car": 1}), "available", false),
        (json!({"car": 3, "frc": 1}), "plugged", true),
        (json!({"car": 4}), "plugged", false),
        (json!({"car": 5}), "fault", false),
        (json!({"car": 2, "err": 3}), "fault", false),
    ] {
        charger("10.0.8.2", "2", &change);
        let s = testing::check(&source("10.0.8.2"), MANIFEST);
        assert_eq!((s[REFERENCE]["status"].as_str(), s[REFERENCE]["paused"].as_bool()), (Some(status), Some(paused)));
    }
    let g = source("10.0.8.2");
    g.act(REFERENCE, "ev.charger", "set_limit", &params(json!({"limit": 10}))).unwrap();
    g.act(REFERENCE, "ev.charger", "start", &params(json!({"limit": 8, "energy": 7.5}))).unwrap();
    g.act(REFERENCE, "ev.charger", "start", &State::new()).unwrap();
    g.act(REFERENCE, "ev.charger", "stop", &State::new()).unwrap();
    assert!(g.act(REFERENCE, "ev.charger", "lock", &params(json!({"locked": true}))).is_err());
    assert_eq!(given("10.0.8.2"), ["amp=10", "dwo=7500&amp=8&frc=2", "dwo=null&frc=2", "frc=1"]);
}

#[test]
fn the_api_turned_off_found_and_two_installations() {
    testing::reset();
    charger("10.0.8.3", "A", &json!({}));
    charger("10.0.8.4", "B", &json!({}));
    testing::answer("GET", "http://10.0.8.5/api/status", 404, "");
    assert!(matches!(source("10.0.8.5").read(), Err(Error::Invalid(m)) if m.contains("HTTP API v2")));
    assert_eq!(GoE::identify("10.0.8.3", None).unwrap().device_id.as_deref(), Some("A"));
    assert!(GoE::identify("10.0.8.5", None).is_none());
    let moved: GoE = testing::open(json!({"host": "10.0.8.4", "device_id": "A"}), None);
    assert!(matches!(moved.read(), Err(Error::Unreachable(m)) if m.contains("another charger")));
    source("10.0.8.3").act(REFERENCE, "ev.charger", "stop", &State::new()).unwrap();
    assert_eq!((given("10.0.8.3").len(), given("10.0.8.4").len()), (1, 0));
}
