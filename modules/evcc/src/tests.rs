use super::*;
use breezone_module_sdk::{testing, Header};

const MANIFEST: &str = include_str!("../manifest.json");

fn site_of(title: &str) -> Value {
    json!({"version": "0.311.1", "siteTitle": "Maison", "pvPower": 4200.4, "pv": [{"power": 4200.4}], "grid": {"power": -1500}, "battery": {"soc": 63.4, "power": -800, "devices": [{}]},
        "loadpoints": [{"title": title, "mode": "smart", "alwaysCharge": "on", "connected": true, "charging": true, "chargePower": 1800, "sessionEnergy": 5230, "chargeDuration": 1800,
            "maxCurrent": 16, "minCurrent": 6, "phasesActive": 1, "limitSoc": 80, "limitEnergy": 0, "chargeTotalImport": 1234.5678}]})
}

fn source(host_: &str, password: Option<&str>) -> Evcc {
    testing::open(json!({"host": host_}), password.map(|p| json!({"password": p})))
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn posts(host_: &str) -> Vec<String> {
    testing::requests().iter().filter_map(|r| r.strip_prefix(&format!("POST http://{host_}/api/"))).map(str::to_string).collect()
}

#[test]
fn the_charger_and_the_site() {
    testing::reset();
    testing::answer_json("GET", "http://10.0.10.1:7070/api/state", &site_of("Garage"));
    let s = testing::check(&source("10.0.10.1", None), MANIFEST);
    assert_eq!(
        s["lp:1"],
        params(
            json!({"status": "charging", "vehicle": true, "paused": false, "locked": false, "session_energy": 5.23, "session_secs": 1800, "limit": 16, "limit_min": 6, "limit_max": 32,
            "phases": 1, "power": 1800.0, "energy_in": 1234.568})
        )
    );
    assert_eq!((s["lp:1:mode"]["value"].clone(), s["lp:1:limit"]["value"].clone()), (json!("minpv"), json!(80.0)));
    assert_eq!((s["solar"]["power"].clone(), s["grid"]["power"].clone()), (json!(4200.0), json!(-1500.0)));
    assert_eq!(s["battery"], params(json!({"soc": 63, "status": "charging", "power": 800.0})));
}

#[test]
fn an_older_version_without_equipment() {
    testing::reset();
    let old = json!({"result": {"pv": [], "battery": [], "gridConfigured": false, "gridPower": 0, "pvPower": 0, "batterySoc": 0, "loadpoints": [{"mode": "off", "connected": false, "chargedEnergy": 0}]}});
    testing::answer_json("GET", "http://10.0.10.2:7070/api/state", &old);
    let s = testing::check(&source("10.0.10.2", None), MANIFEST);
    assert_eq!(s.len(), 2, "a charger and its mode");
    assert_eq!((s["lp:1"]["status"].clone(), s["lp:1"]["paused"].clone()), (json!("available"), json!(true)));
    testing::answer("GET", "http://10.0.10.3:7070/api/state", 200, "{}");
    assert!(matches!(source("10.0.10.3", None).describe(), Err(Error::Invalid(_))));
}

#[test]
fn commands() {
    testing::reset();
    testing::answer_json("POST", "http://10.0.10.4:7070/api/loadpoints/", &json!({}));
    let e = source("10.0.10.4", None);
    e.act("lp:1", "ev.charger", "start", &params(json!({"limit": 10, "energy": 12.5}))).unwrap();
    e.act("lp:1", "ev.charger", "stop", &State::new()).unwrap();
    e.act("lp:2:mode", "generic.select", "set", &params(json!({"value": "pv"}))).unwrap();
    e.act("lp:2:limit", "generic.number", "set", &params(json!({"value": 85}))).unwrap();
    assert!(e.act("grid", "ev.charger", "stop", &State::new()).is_err());
    let expected = ["1/maxcurrent/10", "1/limitenergy/12.5", "1/mode/now", "1/mode/off", "2/mode/pv", "2/limitsoc/85"];
    assert_eq!(posts("10.0.10.4:7070"), expected.map(|p| format!("loadpoints/{p}")));
}

#[test]
fn a_protected_server_and_another_installation() {
    testing::reset();
    testing::answer_json("GET", "http://10.0.10.6:7070/api/state", &site_of("Maison B"));
    testing::respond("GET", "http://10.0.10.5:7070/api/state", |headers, _| {
        let known = headers.contains(&("Cookie", "auth=abc"));
        host::Answer { status: if known { 200 } else { 401 }, headers: vec![], body: if known { site_of("Maison A").to_string().into_bytes() } else { vec![] } }
    });
    testing::respond("POST", "http://10.0.10.5:7070/api/auth/login", |_, body| {
        let right = body == br#"{"password":"secret"}"#;
        host::Answer { status: if right { 200 } else { 401 }, headers: vec![Header { name: "Set-Cookie".into(), value: "auth=abc; Path=/; HttpOnly".into() }], body: vec![] }
    });
    assert_eq!(source("10.0.10.5", Some("secret")).describe().unwrap().devices[0].name, "Maison A");
    assert!(matches!(source("10.0.10.5", Some("wrong")).describe(), Err(Error::Invalid(_))));
    assert!(matches!(source("10.0.10.5", None).describe(), Err(Error::Invalid(_))));
    assert_eq!(source("10.0.10.6", None).describe().unwrap().devices[0].name, "Maison B");
}
