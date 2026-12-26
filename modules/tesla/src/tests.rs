#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::collections::HashMap;
use std::rc::Rc;

const T0: i64 = 1_800_000_000;
const API: &str = "https://api.teslemetry.com/api/1";
const VIN: &str = "5YJ3E7EB0KF000000";

fn data(state: &str) -> Value {
    json!({"response": {
        "charge_state": {"battery_level": 62, "battery_range": 200.0, "charging_state": state, "charger_power": 11, "charge_limit_soc": 80, "minutes_to_full_charge": 95},
        "climate_state": {"inside_temp": 18.4, "outside_temp": 7.0, "driver_temp_setting": 20.5, "is_climate_on": false},
        "vehicle_state": {"locked": true, "odometer": 10_000.0, "df": 0, "dr": 0, "pf": 0, "pr": 0, "ft": 0, "rt": 0, "fd_window": 0}
    }})
}

fn tesla() -> Tesla {
    testing::reset();
    testing::set_now(T0);
    testing::account(ACCOUNT, &json!({"service": "teslemetry", "token": "tok"}));
    testing::answer_json(
        "GET",
        &format!("{API}/products"),
        &json!({"response": [
            {"vin": VIN, "display_name": "Zoé"},
            {"energy_site_id": 42, "site_name": "Maison", "resource_type": "battery", "components": {"battery": true, "solar": true}},
            {"energy_site_id": 43, "resource_type": "wall_connector", "components": {"battery": false, "solar": false}}
        ]}),
    );
    testing::answer_json("GET", &format!("{API}/vehicles/{VIN}/vehicle_data?endpoints={DATA}"), &data("Charging"));
    testing::answer_json(
        "GET",
        &format!("{API}/energy_sites/42/live_status"),
        &json!({"response": {"percentage_charged": 71.4, "battery_power": -1500, "grid_power": 20, "load_power": 700, "solar_power": 2180}}),
    );
    testing::answer_json(
        "GET",
        &format!("{API}/energy_sites/42/site_info"),
        &json!({"response": {"default_real_mode": "self_consumption", "backup_reserve_percent": 20, "components": {"battery": true, "solar": true}}}),
    );
    Tesla::open(json!({}), None).unwrap()
}

fn set(k: &str, v: Value) -> State {
    state(&[(k, v)])
}

#[test]
fn a_car_and_a_powerwall_are_told() {
    let t = tesla();
    let s = testing::check(&t, include_str!("../manifest.json"));
    assert_eq!((&s[VIN]["soc"], &s[VIN]["status"]), (&json!(62), &json!("charging")));
    let of = |part: &str, k: &str| s[&format!("{VIN}/{part}")][k].clone();
    assert_eq!((of("range", "value"), of("power", "power"), of("limit", "value"), of("lock", "locked")), (json!(322.0), json!(11_000.0), json!(80.0), json!(true)));
    assert_eq!(s["site-42/battery"], state(&[("soc", json!(71)), ("status", json!("charging")), ("power", json!(1500.0))]));
    assert_eq!((&s["site-42/grid"]["power"], &s["site-42/solar"]["power"], &s["site-42/mode"]["value"]), (&json!(20.0), &json!(2180.0), &json!("Autoconsommation")));
    assert!(!s.keys().any(|k| k.starts_with("site-43")));
}

#[test]
fn a_car_that_sleeps_is_not_woken_up_to_be_read() {
    let t = tesla();
    t.read().unwrap();
    testing::answer("GET", &format!("{API}/vehicles/{VIN}/vehicle_data?endpoints={DATA}"), 408, r#"{"error":"vehicle unavailable"}"#);
    testing::set_now(T0 + 1000);
    let s: HashMap<_, _> = t.read().unwrap().into_iter().collect();
    assert_eq!(s[VIN]["soc"], json!(62), "what it said last");
    assert!(!testing::requests().iter().any(|r| r.contains("wake_up")));
    // No more credits: nothing is asked for an hour.
    testing::answer("GET", &format!("{API}/vehicles/{VIN}/vehicle_data?endpoints={DATA}"), 402, r#"{"error":"insufficient_credits"}"#);
    testing::set_now(T0 + 2000);
    t.read().unwrap();
    let asked = testing::requests().len();
    testing::set_now(T0 + 5000);
    t.read().unwrap();
    assert_eq!(testing::requests().len(), asked);
}

#[test]
fn an_order_wakes_the_car_up() {
    let t = tesla();
    t.read().unwrap();
    let tries = Rc::new(Cell::new(0));
    let n = Rc::clone(&tries);
    testing::respond("POST", &format!("{API}/vehicles/{VIN}/command/set_charge_limit"), move |_, body| {
        assert_eq!(serde_json::from_slice::<Value>(body).unwrap(), json!({"percent": 90}));
        n.set(n.get() + 1);
        let (status, said) = if n.get() == 1 { (408, "{}") } else { (200, r#"{"response":{"result":true,"reason":""}}"#) };
        host::Answer { status, headers: vec![], body: said.into() }
    });
    testing::answer_json("POST", &format!("{API}/vehicles/{VIN}/wake_up"), &json!({"response": {"state": "waking"}}));
    t.act(&format!("{VIN}/limit"), "generic.number", "set", &set("value", json!(90))).unwrap();
    assert_eq!(tries.get(), 2);
    let s: HashMap<_, _> = t.read().unwrap().into_iter().collect();
    assert_eq!(s[&format!("{VIN}/limit")]["value"], json!(90.0));
    testing::answer_json("POST", &format!("{API}/vehicles/{VIN}/command/door_unlock"), &json!({"response": {"result": false, "reason": "user_not_present"}}));
    assert!(t.act(&format!("{VIN}/lock"), "lock", "set", &set("locked", json!(false))).is_err());
}

#[test]
fn the_powerwall_takes_its_mode_and_its_reserve() {
    let t = tesla();
    t.read().unwrap();
    testing::answer_json("POST", &format!("{API}/energy_sites/42/operation"), &json!({"response": {"code": 201}}));
    testing::answer_json("POST", &format!("{API}/energy_sites/42/backup"), &json!({"response": {"code": 201}}));
    t.act("site-42/mode", "generic.select", "set", &set("value", json!("Secours seulement"))).unwrap();
    t.act("site-42/reserve", "generic.number", "set", &set("value", json!(35))).unwrap();
    let s: HashMap<_, _> = t.read().unwrap().into_iter().collect();
    assert_eq!((&s["site-42/mode"]["value"], &s["site-42/reserve"]["value"]), (&json!("Secours seulement"), &json!(35.0)));
    assert!(t.act("site-9/mode", "generic.select", "set", &set("value", json!("Secours seulement"))).is_err());
}

#[test]
fn the_account_says_what_is_missing() {
    tesla();
    Account::check().unwrap();
    testing::answer("GET", &format!("{API}/products"), 402, "{}");
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m == "Tesla: this account has no subscription to Teslemetry"));
}
