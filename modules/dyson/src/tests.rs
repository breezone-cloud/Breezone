use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
/// The label and the key it gives, from the tests of `libdyson-neon`.
const WIFI: &str = "DYSON-NN3-EU-HWL4729E-475";
const PASSWORD: &str = "hjkj3gjask";
const KEY: &str = "Tp+0uDTy8scsa/PnYOeBVljZJiqzIZG+A0zOe4fiRJWXVKNOI4mpnFX7gDeEl5MEO10KFDbvVn4/4hiE2vpwiw==";

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// The states recorded by `libdyson-neon`.
fn cool() -> (Value, Value) {
    (
        json!({
            "fpwr": "OFF", "fdir": "OFF", "auto": "OFF", "oscs": "OFF", "oson": "OIOF", "nmod": "OFF", "rhtm": "OFF", "fnst": "OFF", "ercd": "NONE", "wacd": "NONE",
            "nmdv": "0004", "fnsp": "AUTO", "bril": "0002", "corf": "ON", "cflr": "0100", "hflr": "0100", "sltm": "OFF", "osal": "0063", "osau": "0243", "ancp": "CUST"
        }),
        json!({"tact": "2977", "hact": "0058", "pm25": "0009", "pm10": "0005", "va10": "0004", "noxl": "FAIL", "p25r": "0010", "p10r": "0009", "sltm": "OFF"}),
    )
}

fn link() -> (Value, Value) {
    (
        json!({"fmod": "OFF", "fnst": "OFF", "fnsp": "0001", "qtar": "0002", "oson": "OFF", "rhtm": "OFF", "filf": "1500", "ercd": "NONE", "nmod": "OFF", "wacd": "NONE"}),
        json!({"tact": "OFF", "hact": "OFF", "pact": "0003", "vact": "0004", "sltm": "OFF"}),
    )
}

fn hot() -> (Value, Value) {
    let (mut state, air) = cool();
    for (k, v) in [("fpwr", "ON"), ("fnsp", "0004"), ("hmax", "2940"), ("hmod", "OFF"), ("hsta", "OFF"), ("oson", "ON")] {
        state[k] = json!(v);
    }
    (state, air)
}

fn machine((state, air): (Value, Value)) -> Machine {
    let mut m = Machine::default();
    assert_eq!(m.hear(&json!({"msg": "CURRENT-STATE", "product-state": state})), (true, false));
    assert_eq!(m.hear(&json!({"msg": "ENVIRONMENTAL-CURRENT-SENSOR-DATA", "data": air})), (false, true));
    m
}

fn state_of(m: &Machine, reference: &str) -> Value {
    m.read().into_iter().find(|(r, _)| r == reference).map(|(_, s)| Value::Object(s)).unwrap_or(Value::Null)
}

/// A broker with one machine: its state changes as it is told. Gives what was set.
fn broker(kind: &'static str, serial: &'static str, first: (Value, Value)) -> Rc<RefCell<Vec<Value>>> {
    let sent = Rc::new(RefCell::new(vec![]));
    let log = Rc::clone(&sent);
    let state = RefCell::new(first.0);
    let has = |data: &[u8], text: &str| data.windows(text.len()).any(|w| w == text.as_bytes());
    testing::answer_sent(move |_, data| {
        let topic = format!("{kind}/{serial}/status/current");
        let tell = |v: Value| packet::say(&topic, None, &v.to_string());
        match data[0] >> 4 {
            1 => vec![vec![0x20, 2, 0, if has(data, serial) && has(data, KEY) { 0 } else { 5 }]],
            8 => {
                assert!(has(data, &topic));
                vec![vec![0x90, 3, 0, 1, 0]]
            }
            _ => {
                if !has(data, &format!("{kind}/{serial}/command")) {
                    return vec![];
                }
                let Some(Packet::Message(m)) = packet::cut(&mut data.to_vec()) else { panic!() };
                let asked: Value = serde_json::from_slice(&m).unwrap();
                assert!(asked["time"].as_str().unwrap().ends_with('Z'));
                match asked["msg"].as_str().unwrap() {
                    "REQUEST-CURRENT-STATE" => vec![tell(json!({"msg": "CURRENT-STATE", "product-state": *state.borrow()}))],
                    "STATE-SET" => {
                        let mut change = json!({});
                        for (k, v) in asked["data"].as_object().unwrap() {
                            change[k] = json!([state.borrow()[k], v]);
                            state.borrow_mut()[k] = v.clone();
                        }
                        log.borrow_mut().push(asked["data"].clone());
                        vec![tell(json!({"msg": "STATE-CHANGE", "product-state": change})), vec![0x40, 2, 0, 1]]
                    }
                    _ => vec![tell(json!({"msg": "ENVIRONMENTAL-CURRENT-SENSOR-DATA", "data": first.1}))],
                }
            }
        }
    });
    sent
}

#[test]
fn the_label_gives_the_key() {
    let k = label(WIFI, PASSWORD).unwrap();
    assert_eq!((k.serial.as_str(), k.kind.as_str(), k.password.as_str()), ("NN3-EU-HWL4729E", "475", KEY));
    let k = label("dyson-SZ1-AU-MMZ2666D-455A ", "sgrjjnsk01").unwrap();
    assert_eq!((k.serial.as_str(), k.kind.as_str()), ("SZ1-AU-MMZ2666D", "455"));
    assert_eq!(k.password, "sJKBwMhAGU9nAfdiHh4cXXCAm2E+YYPXGU6xp1NFcxX86f7NcRzs75QwCreZKt1SF1dQ9JoCrgj1bSsduaDcZA==");
    assert_eq!(label("DYSON-NN3-EU-HWL4729E-438K", "x").unwrap().kind, "438K");
    for bad in ["", "Livebox-1234", "DYSON-475", "DYSON-NN3-EU-HWL4729E", "360EYE-JH1-US-GDA0001A"] {
        assert_eq!(label(bad, "x"), None, "{bad}");
    }
}

#[test]
fn the_time_of_a_message() {
    assert_eq!(stamp(0), "1970-01-01T00:00:00Z");
    assert_eq!(stamp(1_709_210_096), "2024-02-29T12:34:56Z");
    assert_eq!(stamp(1_798_761_599), "2026-12-31T23:59:59Z");
}

#[test]
fn packets_are_cut_out_of_the_stream() {
    let message = "x".repeat(300);
    for id in [None, Some(7)] {
        let whole = packet::say("a/b", id, &message);
        let mut buffer = vec![];
        for b in &whole {
            assert_eq!(packet::cut(&mut buffer), None);
            buffer.push(*b);
        }
        buffer.extend([0xd0, 0]);
        assert_eq!(packet::cut(&mut buffer), Some(Packet::Message(message.clone().into_bytes())));
        assert_eq!(packet::cut(&mut buffer), Some(Packet::Other));
        assert!(buffer.is_empty());
    }
}

#[test]
fn a_purifier_is_read() {
    let m = machine(cool());
    let references: Vec<String> = m.devices("Salon").into_iter().map(|d| d.reference).collect();
    assert_eq!(references, ["fan", "air", "pm25", "pm10", "voc", "no2", "hepa", "carbon"]);
    assert_eq!(state_of(&m, "fan"), json!({"on": false, "preset": "manual", "presets": ["manual", "auto", "night"], "oscillating": false}));
    assert_eq!(state_of(&m, "air"), json!({"temperature": 24.6, "humidity": 58.0}));
    assert_eq!(state_of(&m, "pm25"), json!({"value": 10.0, "unit": "µg/m³"}));
    assert_eq!(state_of(&m, "voc"), json!({"value": 0.4}));
    assert_eq!(state_of(&m, "hepa"), json!({"value": 100.0, "unit": "%"}));
    assert_eq!(state_of(&m, "no2"), Value::Null);
}

#[test]
fn a_change_keeps_the_rest() {
    let mut m = machine(link());
    m.hear(&json!({"msg": "STATE-CHANGE", "product-state": {"fmod": ["OFF", "AUTO"], "fnsp": ["0001", "0007"]}}));
    assert_eq!(state_of(&m, "fan"), json!({"on": true, "speed": 70, "preset": "auto", "presets": ["manual", "auto", "night"], "oscillating": false}));
    assert_eq!(m.hear(&json!({"msg": "LOCATION"})), (false, false));
    assert_eq!(m.hear(&Value::Null), (false, false));
}

#[test]
fn what_is_sent_for_an_action() {
    let set = |m: &Machine, r: &str, t: &str, p: Value| Value::Object(m.change(r, t, "set", &params(p)).unwrap());
    let (new, old, heater) = (machine(cool()), machine(link()), machine(hot()));
    for (p, of_new, of_old) in [
        (json!({"on": true}), json!({"fpwr": "ON"}), json!({"fmod": "FAN"})),
        (json!({"on": false}), json!({"fpwr": "OFF"}), json!({"fmod": "OFF"})),
        (json!({"on": true, "speed": 41}), json!({"fpwr": "ON", "fnsp": "0005"}), json!({"fmod": "FAN", "fnsp": "0005"})),
        (json!({"speed": 0}), json!({"fpwr": "OFF"}), json!({"fmod": "OFF"})),
        (json!({"on": true, "preset": "auto"}), json!({"fpwr": "ON", "auto": "ON", "nmod": "OFF"}), json!({"fmod": "AUTO", "nmod": "OFF"})),
        (json!({"preset": "night"}), json!({"nmod": "ON"}), json!({"nmod": "ON"})),
        (json!({"oscillating": true}), json!({"oson": "OION", "fpwr": "ON", "ancp": "CUST", "osal": "0063", "osau": "0243"}), json!({"oson": "ON"})),
        (json!({"oscillating": false}), json!({"oson": "OIOF"}), json!({"oson": "OFF"})),
    ] {
        assert_eq!(set(&new, "fan", "fan", p.clone()), of_new, "{p}");
        assert_eq!(set(&old, "fan", "fan", p.clone()), of_old, "{p}");
    }
    let heat = |p| set(&heater, "heat", "climate.zone", p);
    assert_eq!(heat(json!({"mode": "heating", "setpoint": 22.0})), json!({"hmod": "HEAT", "hmax": "2950", "fpwr": "ON"}));
    assert_eq!(heat(json!({"setpoint": 50.0})), json!({"hmod": "OFF", "hmax": "3100"}));
    assert_eq!(heat(json!({"mode": "fan"})), json!({"hmod": "OFF", "fpwr": "ON"}));
    assert_eq!(heat(json!({"mode": "stop"})), json!({"fpwr": "OFF"}));
    assert!(heater.change("heat", "climate.zone", "set", &params(json!({"mode": "cooling"}))).is_err());
    assert!(new.change("fan", "fan", "set", &params(json!({"preset": "turbo"}))).is_err());
}

#[test]
fn a_humidifier_is_read_and_set() {
    let (mut state, air) = cool();
    for (k, v) in [("hume", "HUMD"), ("haut", "ON"), ("humt", "0050"), ("ancp", "BRZE")] {
        state[k] = json!(v);
    }
    let m = machine((state, air));
    assert_eq!(state_of(&m, "humidifier"), json!({"on": true}));
    assert_eq!(state_of(&m, "humidity"), json!({"value": 50.0, "min": 30, "max": 70, "unit": "%"}));
    let set = |r: &str, t: &str, p: Value| Value::Object(m.change(r, t, "set", &params(p)).unwrap());
    assert_eq!(set("humidifier", "generic.switch", json!({"on": false})), json!({"hume": "OFF"}));
    assert_eq!(set("humidity", "generic.number", json!({"value": 45})), json!({"humt": "0045", "haut": "OFF"}));
}

#[test]
fn a_heater_with_its_label() {
    testing::reset();
    let sent = broker("475", "NN3-EU-HWL4729E", hot());
    let d: Dyson = testing::open(json!({"host": "192.168.1.70", "wifi": WIFI}), Some(json!({"password": PASSWORD})));
    let described = d.describe().unwrap();
    assert_eq!((described.identity.as_deref(), described.model.as_str(), described.devices[0].name.as_str()), (Some("NN3-EU-HWL4729E"), "Dyson 475", "Dyson"));
    let states = testing::check(&d, MANIFEST);
    assert_eq!(states["heat"], params(json!({"on": true, "mode": "fan", "setpoint": 21.0, "room_temp": 24.6, "humidity": 58, "speed": 40, "demand": false})));
    d.act("heat", "climate.zone", "set", &params(json!({"mode": "heating", "setpoint": 23}))).unwrap();
    assert_eq!(*sent.borrow(), [json!({"hmod": "HEAT", "hmax": "2960", "fpwr": "ON"})]);
    let states: std::collections::HashMap<_, _> = d.read().unwrap().into_iter().collect();
    assert_eq!((&states["heat"]["mode"], &states["heat"]["setpoint"]), (&json!("heating"), &json!(23.0)));
    // One connection for it all.
    assert_eq!(testing::subscribed().len(), 1);
}

#[test]
fn the_account_gives_the_key() {
    testing::reset();
    broker("438K", "AB1-EU-XYZ0000A", cool());
    let open = |c: Value| testing::open::<Dyson>(c, None);
    assert!(matches!(open(json!({"host": "192.168.1.71"})).describe(), Err(Error::Invalid(m)) if m == NO_KEY));
    let other = json!({"name": "Chambre", "type": "475", "key": "AAAA"});
    let account = |key: &str| json!({"devices": {"AA1-EU-OTHER00A": other, "AB1-EU-XYZ0000A": {"name": "Salon", "type": "438K", "key": key}}});
    testing::account("dyson_cloud", &account(KEY));
    // The search did not say which one it is: each key is tried, the right one remembered.
    let d = open(json!({"host": "192.168.1.71"}));
    assert_eq!(d.describe().unwrap().devices[0].name, "Salon");
    assert_eq!(testing::subscribed().len(), 2);
    open(json!({"host": "192.168.1.71"})).describe().unwrap();
    assert_eq!(testing::subscribed().len(), 3);
    // The account switched off or removed, or without this machine: the key learned is enough.
    let another = "AB1-EU-XYZ9999Z";
    for left in [Value::Null, json!({"devices": {}})] {
        testing::account("dyson_cloud", &left);
        assert_eq!(open(json!({"host": "192.168.1.71", "device_id": "AB1-EU-XYZ0000A"})).describe().unwrap().devices[0].name, "Salon");
        open(json!({"host": "192.168.1.71"})).describe().unwrap();
        assert!(open(json!({"host": "192.168.1.71", "device_id": another})).describe().is_err(), "the key of another machine");
    }
    testing::account("dyson_cloud", &account("BBBB"));
    assert!(matches!(open(json!({"host": "192.168.1.71", "device_id": "AB1-EU-XYZ0000A"})).describe(), Err(Error::Invalid(m)) if m == REFUSED));
    let found = Dyson::identify("192.168.1.71", Some(&json!({"name": "438K_AB1-EU-XYZ0000A"}))).unwrap();
    assert_eq!((found.model.as_str(), found.device_id.as_deref(), found.note.as_deref()), ("Dyson 438K", Some("AB1-EU-XYZ0000A"), Some("« Salon »")));
    assert_eq!(Dyson::identify("192.168.1.71", None), None);
}

#[test]
fn half_a_label_is_refused() {
    for (c, s) in [
        (json!({"host": "192.168.1.70", "wifi": WIFI}), None),
        (json!({"host": "192.168.1.70"}), Some(json!({"password": PASSWORD}))),
        (json!({"host": "192.168.1.70", "wifi": "Livebox"}), Some(json!({"password": PASSWORD}))),
        (json!({}), None),
    ] {
        assert!(matches!(Dyson::open(c, s), Err(Error::Invalid(_))));
    }
}
