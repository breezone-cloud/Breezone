use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_800_000_000;

fn refused<T>(r: Result<T>, with: &Error) {
    assert_eq!(r.err().map(|e| format!("{e:?}")), Some(format!("{with:?}")));
}

fn params(v: Value) -> State {
    v.as_object().cloned().unwrap_or_default().into_iter().collect()
}

fn sky() -> Value {
    let full = json!({"temperatures": {"C": {"values": [16, 17, 18, 19, 20, 21, 22]}, "F": {"values": [61, 63, 64, 66, 68]}}, "fanLevels": ["high", "quiet", "low", "auto"], "swing": ["stopped", "fixedTop"]});
    json!({"id": "sky1", "room": {"name": "Salon"}, "location": {"id": "L1", "name": "Maison", "address": ["1 rue X"]}, "productModel": "skyplus", "temperatureUnit": "C",
        "connectionStatus": {"isAlive": true},
        "acState": {"timestamp": {"time": "x"}, "on": true, "mode": "heat", "fanLevel": "low", "targetTemperature": 21, "swing": "fixedTop"},
        "remoteCapabilities": {"modes": {"heat": full, "cool": full, "dry": {"temperatures": {"C": {"values": [18, 20]}}, "swing": ["stopped"]}, "fan": {"temperatures": {}, "fanLevels": ["low"]}}},
        "measurements": {"temperature": 19.5, "humidity": 40.4},
        "mainMeasurementsSensor": {"measurements": {"temperature": 20.1, "humidity": 45.6}},
        "motionSensors": [{"id": "m1", "connectionStatus": {"isAlive": true}, "measurements": {"motion": true, "temperature": 20.1, "humidity": 45.6}}],
        "roomIsOccupied": true, "smartMode": {"enabled": false, "type": "temperature", "deviceUid": "sky1"}})
}

fn pure() -> Value {
    json!({"id": "pure1", "room": {"name": "Chambre"}, "location": {"id": "L1"}, "productModel": "pure", "acState": {"on": false, "mode": "fan", "fanLevel": "low", "light": "on"},
        "remoteCapabilities": {"modes": {"fan": {"temperatures": {}, "fanLevels": ["low", "high"], "light": ["on", "off"]}}}, "measurements": {"pm25": 2, "motion": false}, "motionSensors": [],
        "roomIsOccupied": null, "smartMode": null})
}

type Orders = Rc<RefCell<Vec<Value>>>;

fn account(key: &str, pods: Vec<Value>) -> Orders {
    testing::reset();
    testing::set_now(NOW);
    testing::account("sensibo", &json!({"api_key": key}));
    testing::answer_json("GET", &format!("&apiKey={key}"), &json!({"status": "success", "result": pods}));
    let orders = Orders::default();
    let kept = Rc::clone(&orders);
    testing::respond("POST", "/acStates?apiKey=", move |_, b| {
        let v: Value = serde_json::from_slice(b).unwrap();
        kept.borrow_mut().push(v["acState"].clone());
        host::Answer { status: 200, headers: vec![], body: json!({"status": "success", "result": {"status": "Success", "failureReason": null}}).to_string().into_bytes() }
    });
    orders
}

fn count(what: &str) -> usize {
    testing::requests().iter().filter(|r| r.contains(what)).count()
}

#[test]
fn an_air_conditioner() {
    let orders = account("K1", vec![sky()]);
    let d: Sensibo = testing::open(json!({}), None);
    let states = testing::check(&d, MANIFEST);
    assert_eq!(states["sky1"], params(json!({"on": true, "mode": "heating", "setpoint": 21.0, "room_temp": 20.1, "humidity": 46, "speed": 66, "demand": true})));
    assert_eq!((&states["sky1/motion-m1"]["motion"], &states["sky1/presence"]["presence"], &states["sky1/react"]["on"]), (&json!(true), &json!(true), &json!(false)));
    assert_eq!(states["sky1/room-m1"]["temperature"], 20.1);
    assert_eq!(states.len(), 5);

    let set = |v: Value| d.act("sky1", "climate.zone", "set", &params(v));
    let last = || orders.borrow().last().unwrap().clone();
    // The whole state at once, without what is not one.
    set(json!({"setpoint": 30, "speed": 100})).unwrap();
    assert_eq!(last(), json!({"on": true, "mode": "heat", "fanLevel": "high", "targetTemperature": 22, "temperatureUnit": "C", "swing": "fixedTop"}));
    assert_eq!(d.read().unwrap()[0].1["speed"], 100, "told at once");
    set(json!({"speed": 0})).unwrap();
    assert_eq!((&last()["fanLevel"], &d.read().unwrap()[0].1["speed"]), (&json!("auto"), &json!(0)));
    // Another mode: only what it has.
    set(json!({"mode": "dry"})).unwrap();
    assert_eq!(last(), json!({"on": true, "mode": "dry", "targetTemperature": 20, "temperatureUnit": "C", "swing": "stopped"}));
    set(json!({"mode": "fan"})).unwrap();
    assert_eq!(last(), json!({"on": true, "mode": "fan", "fanLevel": "low"}));
    refused(set(json!({"setpoint": 20})), &Error::Unsupported(pod::SETPOINT.into()));
    refused(set(json!({"speed": 0})), &Error::Unsupported(pod::SPEED.into()));
    assert!(matches!(set(json!({"mode": "auto"})), Err(Error::Unsupported(_))), "not on this one");
    set(json!({"mode": "stop", "setpoint": 20})).unwrap();
    assert_eq!(last(), json!({"on": false, "mode": "fan", "fanLevel": "low"}));
    assert_eq!(d.read().unwrap()[0].1["mode"], "stop");
    set(json!({"mode": "heating"})).unwrap();
    assert_eq!((&last()["targetTemperature"], &last()["on"]), (&json!(22), &json!(true)), "a setpoint is needed again");
    assert!(set(json!({})).is_err());
}

#[test]
fn climate_react() {
    account("K1", vec![sky()]);
    let sent = Rc::new(RefCell::new(Value::Null));
    let kept = Rc::clone(&sent);
    testing::respond("PUT", "/pods/sky1/smartmode?apiKey=K1", move |_, b| {
        *kept.borrow_mut() = serde_json::from_slice(b).unwrap();
        host::Answer { status: 200, headers: vec![], body: b"{}".to_vec() }
    });
    let d: Sensibo = testing::open(json!({}), None);
    d.act("sky1/react", "generic.switch", "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(*sent.borrow(), json!({"enabled": true}));
    assert!(d.read().unwrap().contains(&("sky1/react".into(), params(json!({"on": true})))));
}

#[test]
fn degrees_fahrenheit() {
    let mut v = sky();
    v["temperatureUnit"] = json!("F");
    v["acState"]["targetTemperature"] = json!(68);
    let orders = account("K1", vec![v]);
    let d: Sensibo = testing::open(json!({}), None);
    assert_eq!((&d.read().unwrap()[0].1["setpoint"], &d.read().unwrap()[0].1["room_temp"]), (&json!(20.0), &json!(20.1)));
    d.act("sky1", "climate.zone", "set", &params(json!({"setpoint": 18}))).unwrap();
    assert_eq!((&orders.borrow()[0]["targetTemperature"], &orders.borrow()[0]["temperatureUnit"]), (&json!(64), &json!("F")));
}

#[test]
fn a_purifier() {
    let orders = account("K1", vec![pure()]);
    let d: Sensibo = testing::open(json!({}), None);
    let states = testing::check(&d, MANIFEST);
    assert_eq!((&states["pure1"], &states["pure1/quality"]), (&params(json!({"on": false, "speed": 50})), &params(json!({"value": 2.0}))));
    assert_eq!(states.len(), 2);
    let set = |v: Value| d.act("pure1", "fan", "set", &params(v));
    set(json!({"speed": 80})).unwrap();
    set(json!({"speed": 0})).unwrap();
    set(json!({"on": true})).unwrap();
    let light = |on: bool| json!({"on": on, "mode": "fan", "fanLevel": "high", "light": "on"});
    assert_eq!(*orders.borrow(), [light(true), light(false), light(true)]);
}

#[test]
fn an_air_quality_monitor_one_without_a_remote_and_one_away() {
    let elements = json!({"id": "e1", "room": {"name": "Bureau"}, "location": {"id": "L2", "name": "Bureau"}, "productModel": "elements", "acState": {"on": false}, "remoteCapabilities": null,
        "measurements": {"temperature": 21, "humidity": 40, "co2": 600, "tvoc": 120, "pm25": 4}, "smartMode": {"enabled": false}});
    let mut away = sky();
    away["connectionStatus"]["isAlive"] = json!(false);
    account("K1", vec![elements, away]);
    let d: Sensibo = testing::open(json!({}), None);
    let names: Vec<String> = d.describe().unwrap().devices.into_iter().map(|d| d.name).collect();
    assert!(names.contains(&"Maison · Salon".to_string()) && names.contains(&"Bureau · Bureau · PM2,5".to_string()), "{names:?}");
    let states = d.read().unwrap();
    assert_eq!(states[0], ("e1/air".to_string(), params(json!({"temperature": 21.0, "humidity": 40.0, "co2": 600.0}))));
    assert_eq!(states.iter().map(|(r, _)| r.as_str()).collect::<Vec<_>>(), ["e1/air", "e1/pm25", "e1/tvoc"]);
    refused(d.act("e1", "climate.zone", "set", &params(json!({"on": true}))), &Error::Unsupported(pod::REMOTE.into()));
}

#[test]
fn an_order_that_did_not_reach_the_air_conditioner_is_told() {
    account("K1", vec![sky()]);
    testing::respond("POST", "/acStates?apiKey=", |_, _| host::Answer {
        status: 200,
        headers: vec![],
        body: br#"{"status": "success", "result": {"status": "Failed", "failureReason": "timeout"}}"#.to_vec(),
    });
    let d: Sensibo = testing::open(json!({}), None);
    refused(d.act("sky1", "climate.zone", "set", &params(json!({"on": false}))), &Error::Unreachable(FAILED.into()));
    assert_eq!(d.read().unwrap()[0].1["on"], true);
}

#[test]
fn a_key_refused_waits() {
    account("K1", vec![sky()]);
    testing::answer("GET", "&apiKey=K1", 403, "<html>403</html>");
    refused(Account::check(), &Error::Invalid(REFUSED.into()));
    let d: Sensibo = testing::open(json!({}), None);
    refused(d.read(), &Error::Invalid(REFUSED.into()));
    let asked = count("/pods");
    testing::set_now(NOW + REFUSED_S - 1);
    refused(d.read(), &Error::Invalid(REFUSED.into()));
    assert_eq!(count("/pods"), asked);
    testing::set_now(NOW + REFUSED_S + EVERY_S);
    refused(d.read(), &Error::Invalid(REFUSED.into()));
    assert_eq!(count("/pods"), asked + 1);
    for wrong in ["", " "] {
        testing::account("sensibo", &json!({"api_key": wrong}));
        refused(Account::check(), &Error::Invalid(KEY.into()));
    }
    testing::account("sensibo", &json!({"api_key": "K&fields=*"}));
    refused(Account::check(), &Error::Invalid(REFUSED.into()));
    assert_eq!(count("/pods"), asked + 1);
}

#[test]
fn readings_are_spaced_and_what_is_known_stays_a_while() {
    account("K1", vec![sky()]);
    let d: Sensibo = testing::open(json!({}), None);
    d.read().unwrap();
    d.read().unwrap();
    assert_eq!(count("/pods"), 1);
    testing::answer("GET", "&apiKey=K1", 429, "");
    testing::set_now(NOW + 60);
    assert_eq!(d.read().unwrap().len(), 5);
    testing::set_now(NOW + 120);
    d.read().unwrap();
    assert_eq!(count("/pods"), 2, "nothing for 10 minutes");
    testing::set_now(NOW + 60 + STALE_S);
    refused(d.read(), &Error::Unreachable(BUSY.into()));
}

#[test]
fn the_account_shows_its_devices() {
    account("K1", vec![sky(), pure()]);
    Account::check().unwrap();
    assert_eq!(host::account("sensibo").unwrap()["shown"]["devices"], json!(["Salon", "Chambre"]));
}

#[test]
fn nothing_of_another_account_is_reached() {
    account("K1", vec![sky()]);
    let d: Sensibo = testing::open(json!({}), None);
    d.read().unwrap();
    let told = d.diagnostic().unwrap().to_string();
    assert!(["Salon", "rue X", "sky1", "K1"].iter().all(|s| !told.contains(s)) && told.contains("fanLevels"), "{told}");
    let orders = account("K2", vec![pure()]);
    assert!(d.act("sky1", "climate.zone", "set", &params(json!({"on": true}))).is_err());
    assert!(orders.borrow().is_empty());
    assert!(d.read().unwrap().iter().all(|(r, _)| r.starts_with("pure1")));
    testing::reset();
    refused(d.read(), &Error::Invalid(LINK.into()));
}
