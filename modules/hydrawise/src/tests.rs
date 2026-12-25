use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn account(key: &str, customer: i64, controllers: Value, zones: &[(i64, Value)]) {
    let of = |path: String, v: Value| testing::answer_json("GET", &format!("{API}/{path}&api_key={key}"), &v);
    of("customerdetails.php?type=controllers".into(), json!({"customer_id": customer, "controllers": controllers}));
    for (id, relays) in zones {
        of(format!("statusschedule.php?controller_id={id}"), json!({"nextpoll": 60, "relays": relays}));
    }
}

fn source(key: &str) -> Hydrawise {
    testing::open(json!({"minutes": 20}), Some(json!({"api_key": key})))
}

#[test]
fn reads_and_waters() {
    testing::reset();
    let zones = json!([{"relay_id": 11, "relay": 1, "name": "Pelouse", "time": 1, "run": 300}, {"relay_id": 12, "relay": 2, "name": "", "time": 40000, "run": 600}]);
    account("AAA-1", 7, json!([{"controller_id": 5, "name": "Jardin"}]), &[(5, zones)]);
    let h = source("AAA-1");
    let s = testing::check(&h, MANIFEST);
    assert_eq!((s["zone-11"]["on"].clone(), s["zone-12"]["on"].clone()), (json!(true), json!(false)));
    let d = h.describe().unwrap();
    assert_eq!(d.devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Pelouse", "Arrosage zone 2"]);
    testing::answer_json("GET", "setzone.php?action=run&relay_id=12&period_id=999&custom=1200&api_key=AAA-1", &json!({"message_type": "info", "message": "ok"}));
    testing::answer_json("GET", "setzone.php?action=stop&relay_id=11&api_key=AAA-1", &json!({"message_type": "error", "message": "Too many"}));
    let set = |zone: &str, on: bool| h.act(zone, "generic.switch", "set", &State::from_iter([("on".to_string(), json!(on))]));
    set("zone-12", true).unwrap();
    assert!(matches!(set("zone-11", false), Err(Error::Invalid(m)) if m.contains("Too many")));
}

#[test]
fn each_installation_has_its_own_account() {
    testing::reset();
    let zone = |id: i64, name: &str| json!([{"relay_id": id, "relay": 1, "name": name, "time": 1}]);
    account("AAA-1", 7, json!([{"controller_id": 5, "name": "Avant"}, {"controller_id": 6, "name": "Arrière"}]), &[(5, zone(11, "Pelouse")), (6, zone(12, "Haie"))]);
    account("BBB-2", 8, json!([{"controller_id": 9, "name": "Potager"}]), &[(9, zone(21, "Serre"))]);
    let names = |k: &str| source(k).describe().unwrap().devices.into_iter().map(|d| d.name).collect::<Vec<_>>();
    assert_eq!(names("AAA-1"), ["Avant – Pelouse", "Arrière – Haie"]);
    assert_eq!(names("BBB-2"), ["Serre"]);
    testing::answer("GET", "api_key=CCC", 404, "API key not valid");
    assert!(matches!(source("CCC").describe(), Err(Error::Invalid(m)) if m.contains("Hydrawise refuse")));
}
