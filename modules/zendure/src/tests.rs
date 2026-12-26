#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn battery_at(ip: &str, sn: &str, level: i64, scale: i64) -> Rc<RefCell<Vec<Value>>> {
    testing::answer_json(
        "GET",
        &format!("http://{ip}/properties/report"),
        &json!({"timestamp": 1, "sn": sn, "product": "solarFlow2400AC", "properties": {
            "electricLevel": level, "packInputPower": 640, "outputPackPower": 0, "outputHomePower": 600, "solarInputPower": 0, "gridInputPower": 0,
            "acMode": 2, "inputLimit": 0, "outputLimit": 600, "chargeMaxLimit": 2400, "inverseMaxPower": 2400, "socSet": 100 * scale, "minSoc": 10 * scale, "smartMode": 1},
            "packData": [{"sn": "PACK1", "socLevel": level}]}),
    );
    let told = Rc::new(RefCell::new(vec![]));
    let kept = Rc::clone(&told);
    testing::respond("POST", &format!("http://{ip}/properties/write"), move |_, body| {
        kept.borrow_mut().push(breezone_module_sdk::serde_json::from_slice(body).unwrap());
        host::Answer { status: 200, headers: vec![], body: br#"{"success": true}"#.to_vec() }
    });
    told
}

fn source(ip: &str) -> Zendure {
    testing::open(json!({"host": ip}), None)
}

#[test]
fn a_battery_and_its_settings() {
    testing::reset();
    let told = battery_at("192.168.1.60", "SN1", 63, 10);
    let z = source("192.168.1.60");
    let s = testing::check(&z, MANIFEST);
    assert_eq!(Value::Object(s["battery"].clone()), json!({"soc": 63, "status": "discharging", "power": -640.0, "output_power": 600.0, "solar_power": 0.0}));
    assert_eq!((&s["mode"]["value"], &s["min_soc"]["value"], &s["max_soc"]["value"], &s["charge"]["max"]), (&json!("Décharge"), &json!(10.0), &json!(100.0), &json!(2400.0)));
    let set = |r: &str, t: &str, v: Value| z.act(r, t, "set", &State::from_iter([("value".to_string(), v)]));
    set("charge", "generic.number", json!(1200)).unwrap();
    set("min_soc", "generic.number", json!(15)).unwrap();
    set("mode", "generic.select", json!("Décharge")).unwrap();
    assert!(set("output", "generic.number", json!(5000)).is_err());
    let sent: Vec<Value> = told.borrow().iter().map(|v| v["properties"].clone()).collect();
    assert_eq!(sent, [json!({"smartMode": 1, "acMode": 1, "inputLimit": 1200}), json!({"minSoc": 150}), json!({"smartMode": 1, "acMode": 2})]);
    assert!(told.borrow().iter().all(|v| v["sn"] == "SN1"));
    assert!(!z.diagnostic().unwrap().to_string().contains("SN1"));
}

#[test]
fn whole_percents_too() {
    testing::reset();
    battery_at("192.168.1.61", "SN2", 20, 1);
    assert_eq!(testing::check(&source("192.168.1.61"), MANIFEST)["min_soc"]["value"], 10.0);
    assert_eq!(Zendure::identify("192.168.1.61", None).unwrap().device_id.as_deref(), Some("SN2"));
}

#[test]
fn nothing_of_another_installation() {
    testing::reset();
    let (a, b) = (battery_at("192.168.1.60", "SN1", 63, 1), battery_at("192.168.7.60", "SN9", 5, 1));
    let one = source("192.168.1.60");
    let two = source("192.168.7.60");
    assert_eq!((testing::check(&one, MANIFEST)["battery"]["soc"].clone(), testing::check(&two, MANIFEST)["battery"]["soc"].clone()), (json!(63), json!(5)));
    two.act("max_soc", "generic.number", "set", &State::from_iter([("value".to_string(), json!(90))])).unwrap();
    assert_eq!((a.borrow().len(), b.borrow()[0]["sn"].clone()), (0, json!("SN9")));
    let wrong: Zendure = testing::open(json!({"host": "192.168.7.60", "device_id": "SN1"}), None);
    assert!(wrong.read().is_err());
}
