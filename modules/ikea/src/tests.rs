#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;
use std::collections::HashMap;
use std::rc::Rc;

const API: &str = "https://192.0.2.30:8443/v1";
const T0: i64 = 1_800_000_000;

fn thing(id: &str, kind: &str, device: &str, attributes: Value, send: &[&str]) -> Value {
    json!({"id": id, "type": kind, "deviceType": device, "isReachable": true, "room": {"id": "r1", "name": "Salon"}, "attributes": attributes, "capabilities": {"canSend": send, "canReceive": []}})
}

fn devices() -> Value {
    let somrig = json!({"customName": "Raccourcis", "batteryPercentage": 55});
    json!([
        {"id": "hub-1", "type": "gateway", "deviceType": "gateway", "attributes": {"customName": "Maison", "firmwareVersion": "2.615.6"}},
        thing(
            "l1",
            "light",
            "light",
            json!({"customName": "Lampe", "isOn": true, "lightLevel": 80, "colorHue": 120, "colorSaturation": 1, "colorTemperature": 2801, "colorTemperatureMin": 4000, "colorTemperatureMax": 2202, "colorMode": "color"}),
            &[]
        ),
        thing("l2", "light", "light", json!({"customName": "", "model": "Applique", "isOn": false, "lightLevel": 1}), &[]),
        thing("o1", "outlet", "outlet", json!({"customName": "Prise", "isOn": true, "currentActivePower": 1834.5, "currentVoltage": 231.2, "currentAmps": 7.9, "totalEnergyConsumed": 152.31}), &[]),
        thing("b1", "blinds", "blinds", json!({"customName": "Store", "batteryPercentage": 87, "blindsTargetLevel": 30, "blindsCurrentLevel": 30, "blindsState": "stopped"}), &[]),
        thing("p1", "airPurifier", "airPurifier", json!({"customName": "Air", "fanMode": "auto", "motorState": 10, "filterElapsedTime": 64_800, "filterLifetime": 259_200, "currentPM25": 4}), &[]),
        thing("e1", "sensor", "environmentSensor", json!({"customName": "Sonde", "currentTemperature": 21.4, "currentRH": 48, "currentPM25": 6, "vocIndex": 102}), &[]),
        thing("d1", "sensor", "openCloseSensor", json!({"customName": "Porte", "isOpen": true, "batteryPercentage": 94}), &[]),
        thing("w1", "sensor", "waterSensor", json!({"customName": "Fuite", "waterLeakDetected": false}), &[]),
        thing("v_1", "sensor", "motionSensor", json!({"customName": "Couloir", "isDetected": true, "batteryPercentage": 70}), &["isOn"]),
        thing("v_3", "unknown", "lightSensor", json!({"customName": "Couloir", "illuminance": 42}), &[]),
        thing("s_1", "controller", "shortcutController", somrig.clone(), &["singlePress"]),
        thing("s_2", "controller", "shortcutController", somrig, &["singlePress"]),
        thing("c1", "controller", "lightController", json!({"customName": "Télécommande", "batteryPercentage": 20}), &["isOn"]),
        thing("x1", "repeater", "repeater", json!({"customName": "Répéteur"}), &[])
    ])
}

fn hub() -> Ikea {
    testing::reset();
    testing::set_now(T0);
    testing::answer_json("GET", &format!("{API}/devices"), &devices());
    Ikea::open(json!({"host": "192.0.2.30", "device_id": "hub-1"}), Some(json!("tok"))).unwrap()
}

fn state(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn read(i: &Ikea) -> HashMap<String, State> {
    i.read().unwrap().into_iter().collect()
}

#[test]
fn the_devices_of_a_hub_are_told() {
    let i = hub();
    let s = testing::check(&i, include_str!("../manifest.json"));
    assert_eq!(s["l1"], state(json!({"on": true, "brightness": 80, "color_temp_min": 2202, "color_temp_max": 4000, "color": "#00ff00", "mode": "color", "reachable": true})));
    assert_eq!(s["l2"], state(json!({"on": false, "brightness": 1, "reachable": true})));
    assert_eq!(s["o1"], state(json!({"on": true, "power": 1834.5, "voltage": 231.2, "current": 7.9, "energy_in": 152.31})));
    assert_eq!(s["b1"], state(json!({"position": 70, "target": 70, "moving": "stopped", "stoppable": true})));
    assert_eq!((&s["p1"]["preset"], &s["p1"]["speed"], &s["p1/filter"]["value"]), (&json!("auto"), &json!(20), &json!(75.0)));
    assert_eq!((&s["e1"]["temperature"], &s["e1/pm25"]["value"], &s["d1"]["open"], &s["w1"]["leak"]), (&json!(21.4), &json!(6.0), &json!(true), &json!(false)));
    assert_eq!((&s["v_1"]["motion"], &s["v_3"]["illuminance"], &s["s_1"]["buttons"], &s["c1/battery"]["value"]), (&json!(true), &json!(42.0), &json!(2), &json!(20.0)));
    assert!(!s.contains_key("s_2") && !s.contains_key("x1"));
    assert_eq!(i.rooms().unwrap()[0].name, "Salon");
}

#[test]
fn the_events_change_what_is_told() {
    let i = hub();
    read(&i);
    let sent = |v: Value| i.on_message(1, v.to_string().as_bytes()).unwrap();
    sent(json!({"type": "deviceStateChanged", "data": {"id": "l1", "isReachable": false, "attributes": {"isOn": false}}}));
    sent(json!({"type": "remotePressEvent", "data": {"id": "s_2", "clickPattern": "doublePress"}}));
    let s = read(&i);
    assert_eq!((&s["l1"]["on"], &s["l1"]["reachable"]), (&json!(false), &json!(false)));
    assert_eq!(s["s_1"], state(json!({"buttons": 2, "last_button": 2, "last_press": "double", "last_at": T0})));
}

#[test]
fn orders_go_one_attribute_at_a_time() {
    let i = hub();
    let sent = Rc::new(RefCell::new(vec![]));
    let kept = Rc::clone(&sent);
    testing::respond("PATCH", &format!("{API}/devices/"), move |_, body| {
        kept.borrow_mut().push(serde_json::from_slice::<Value>(body).unwrap()[0]["attributes"].clone());
        host::Answer { status: 202, headers: vec![], body: vec![] }
    });
    i.act("l2", "light", "set", &state(json!({"brightness": 50}))).unwrap();
    i.act("l1", "light", "set", &state(json!({"color": "#ff0000"}))).unwrap();
    i.act("b1", "cover.position", "set", &state(json!({"position": 100}))).unwrap();
    i.act("b1", "cover.position", "stop", &State::new()).unwrap();
    i.act("p1", "fan", "set", &state(json!({"preset": "low"}))).unwrap();
    let wanted = [
        json!({"isOn": true}),
        json!({"lightLevel": 50}),
        json!({"colorHue": 0.0}),
        json!({"colorSaturation": 1.0}),
        json!({"blindsTargetLevel": 0}),
        json!({"blindsState": "stopped"}),
        json!({"fanMode": "low"}),
    ];
    assert_eq!(*sent.borrow(), wanted);
    assert_eq!(read(&i)["l2"]["brightness"], json!(50));
    assert!(i.act("e1", "generic.switch", "set", &state(json!({"on": true}))).is_err());
}

#[test]
fn another_hub_at_the_address_is_refused() {
    let _ = hub();
    let i = Ikea::open(json!({"host": "192.0.2.30", "device_id": "hub-2"}), Some(json!("tok"))).unwrap();
    assert!(matches!(i.read(), Err(Error::Unreachable(m)) if m.starts_with("another DIRIGERA hub")));
}

#[test]
fn a_hub_is_paired_by_its_button() {
    hub();
    testing::answer_json("GET", &format!("{API}/oauth/authorize"), &json!({"code": "abc"}));
    let tries = Rc::new(Cell::new(0));
    let n = Rc::clone(&tries);
    testing::respond("POST", &format!("{API}/oauth/token"), move |_, body| {
        assert!(String::from_utf8_lossy(body).starts_with("code=abc&name=Breezone&"));
        n.set(n.get() + 1);
        let (status, said) = if n.get() < 3 { (403, "{}") } else { (200, r#"{"access_token":"tok2"}"#) };
        host::Answer { status, headers: vec![], body: said.into() }
    });
    let Paired::Done(p) = Ikea::pair("link", json!({"host": "192.0.2.30"})).unwrap() else { panic!("paired") };
    assert_eq!((p.secret.as_str(), p.name.as_str()), ("tok2", "Maison"));
    assert_eq!(serde_json::from_str::<Value>(&p.config).unwrap(), json!({"host": "192.0.2.30", "device_id": "hub-1"}));
}
