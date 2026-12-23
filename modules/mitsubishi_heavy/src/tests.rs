use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{host::Answer, testing};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
/// Answers recorded from a real unit, SRK35ZS-WF (the tests of `mitsubishi-wf-rac-integration`).
const OFF: &str = "AACqj6r/AAAIAAAUigAAAAAAAf////9hp4EECAcqmgAAiAAABAAAAAAAAAOAIJn/gBDP/5QQAAAOQQ==";
const COOLING: &str = "AACrj7T/AAAIAAAUigAAAAAAAf/////0NoEECQc0mwAAiAAABAAAAAAAAAOAIJv/gBDT/5QQAAD4rQ==";
const HEATING: &str = "AACzj6r/AAAIAAAUigAAAAAAAf////8sM4EEEQcqmgAAgQAABAAAAAAAAAOAIJr/gBDT/5QQAACzfA==";
const FAN: &str = "AACvj6r/AAAIAAAUigAAAAAAAf////8sFYEEDQcqmgAAiAAABAAAAAAAAAOAIJr/gBDT/5QQAABZ2w==";
const DRY: &str = "AACnj6n/AAAIAAAUigAAAAAAAf////9aqIEEBQcpnAAQiAAABAAAAAAAAAOAIJz/gBDS/5QQAABUYQ==";
const AUTO: &str = "AACjj6n/AAAAAAAUigAAAAAAAf////+k6IEEAQcpnQAAgQAABAAAAAAAAAOAIJ3/gBDS/5QQAABLtw==";
const FASTEST: &str = "AACrjq7/AAAIAAAQigAAAAAAAf/////vAoEECQYumgAQiAIAAAAAAAAAAAOAIJr/gBDP/5QQAABWyA==";
const ALL: [&str; 7] = [OFF, COOLING, HEATING, FAN, DRY, AUTO, FASTEST];
const HOST: &str = "192.168.1.60";

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn recorded_states_are_read() {
    for (text, on, mode, setpoint, fan) in [
        (OFF, false, Mode::Cool, 42, 0),
        (COOLING, true, Mode::Cool, 52, 0),
        (HEATING, true, Mode::Heat, 42, 0),
        (FAN, true, Mode::Fan, 42, 0),
        (DRY, true, Mode::Dry, 41, 0),
        (AUTO, true, Mode::Auto, 41, 0),
        (FASTEST, true, Mode::Cool, 46, 4),
    ] {
        let u = state::read(text).unwrap();
        assert_eq!((u.on, u.mode, u.setpoint, u.fan, u.model, u.error), (on, mode, setpoint, Some(fan), 1, 0), "{text}");
        assert!(u.room.is_some_and(|t| (20.0..26.0).contains(&t)), "{:?}", u.room);
        assert!(u.outside.is_some_and(|t| (20.0..35.0).contains(&t)), "{:?}", u.outside);
    }
    for bad in ["", "????", "AAAA", &OFF[..40]] {
        assert_eq!(state::read(bad), None);
    }
}

/// The first half of a recorded answer is the last order the unit took, with its CRC: the one
/// written for the state it tells is the same, byte for byte.
#[test]
fn orders_are_those_a_real_unit_took() {
    for text in ALL {
        let mut u = state::read(text).unwrap();
        let recorded = STANDARD.decode(text).unwrap();
        // The unit keeps to itself where its louvres are: they are taken from the order.
        u.left_right = (recorded[11] & 0x0f) + 1;
        u.up_down = ((recorded[3] >> 4) & 3) + 1;
        u.judge = recorded[8] & 8 == 0;
        let written = STANDARD.decode(state::write(&u).unwrap()).unwrap();
        assert_eq!(written[..25], recorded[..25], "{text}");
        assert_eq!(written.len(), 50);
    }
}

#[test]
fn what_is_written_is_read_back() {
    let kept = state::read(COOLING).unwrap();
    for model in [0, 1, 2, 3, 4, 5, 6, 64] {
        for (up_down, left_right, spread) in [(0, 0, true), (1, 1, false), (4, 7, true)] {
            for fan in 0..=4 {
                let cleaning = false;
                let u = Unit { model, up_down, left_right, spread, cleaning, fan: Some(fan), mode: Mode::Heat, setpoint: 45, ..kept.clone() };
                let back = state::read(&state::write(&u).unwrap()).unwrap();
                assert_eq!(back, Unit { compressor: false, room: None, outside: None, ..u });
            }
        }
    }
    assert!(state::write(&Unit { fan: None, ..kept }).is_err());
}

#[derive(Default)]
struct Fake {
    stat: String,
    clients: Vec<String>,
    /// Knows its clients by its MAC address.
    recent: bool,
    mcu: &'static str,
    busy: bool,
    asked: Vec<Value>,
}

const MAC: &str = "0A1B2C3D4E5F";

/// A unit that keeps what it is told, and its four clients.
fn unit(scheme: &str, fake: Fake) -> Rc<RefCell<Fake>> {
    testing::reset();
    let fake = Rc::new(RefCell::new(fake));
    let f = Rc::clone(&fake);
    testing::respond("POST", &format!("{scheme}://{HOST}:51443/beaver/command/"), move |_, body| {
        let asked: Value = serde_json::from_slice(body).unwrap();
        let mut f = f.borrow_mut();
        f.asked.push(asked.clone());
        let operator = asked["operatorId"].as_str().unwrap().to_string();
        let format = (asked["apiVer"] == "2.0") == f.recent;
        let (result, contents) = match asked["command"].as_str().unwrap() {
            "getDeviceInfo" => (0, json!({"airconId": MAC, "macAddress": MAC})),
            "getAirconStat" => (0, json!({"airconId": MAC, "airconStat": f.stat, "mcu": {"firmVer": f.mcu}, "wireless": {"firmVer": "010"}})),
            "updateAccountInfo" if !format => (20, json!({})),
            "updateAccountInfo" if f.clients.len() == 4 => (2, json!({})),
            "updateAccountInfo" => {
                f.clients.push(asked["contents"]["accountId"].as_str().unwrap().to_string());
                (0, json!({}))
            }
            "deleteAccountInfo" => {
                f.clients.retain(|c| *c != operator);
                (0, json!({}))
            }
            "setAirconStat" if !format || !f.clients.contains(&operator) => (2, json!({})),
            "setAirconStat" if f.busy => (12, json!({})),
            "setAirconStat" => {
                f.stat = asked["contents"]["airconStat"].as_str().unwrap().to_string();
                (0, json!({}))
            }
            other => panic!("{other}"),
        };
        Answer { status: 200, headers: vec![], body: json!({"result": result, "contents": contents}).to_string().into_bytes() }
    });
    fake
}

fn commands(f: &Rc<RefCell<Fake>>) -> Vec<String> {
    f.borrow_mut().asked.drain(..).map(|a| a["command"].as_str().unwrap().to_string()).collect()
}

fn open() -> MitsubishiHeavy {
    testing::open(json!({"host": HOST}), None)
}

#[test]
fn a_unit_is_read_without_taking_a_place() {
    let f = unit("https", Fake { stat: COOLING.into(), mcu: "131", ..Fake::default() });
    let m = open();
    let d = m.describe().unwrap();
    assert_eq!((d.identity.as_deref(), d.firmware.as_deref(), d.devices.len()), (Some("0a1b2c3d4e5f"), Some("10"), 2));
    let states = testing::check(&m, MANIFEST);
    assert_eq!(states["unit"], params(json!({"on": true, "mode": "cooling", "setpoint": 26.0, "room_temp": 24.0, "demand": false, "speed": 0})));
    assert_eq!(states["outside"], params(json!({"temperature": 30.0})));
    assert!(f.borrow().clients.is_empty());
    let found = MitsubishiHeavy::identify(HOST, None).unwrap();
    // The same as its identity: a unit already added is not offered again.
    assert_eq!(found.device_id, d.identity);
}

#[test]
fn the_first_order_takes_a_place_and_the_removal_gives_it_back() {
    let f = unit("http", Fake { stat: OFF.into(), mcu: "131", clients: vec!["phone".into()], ..Fake::default() });
    let m = open();
    let act = |p: Value| m.act("unit", "climate.zone", "set", &params(p));
    act(json!({"mode": "heating", "setpoint": 20.5, "speed": 50})).unwrap();
    assert_eq!(commands(&f), ["getDeviceInfo", "getAirconStat", "setAirconStat", "updateAccountInfo", "setAirconStat"]);
    let u = state::read(&f.borrow().stat).unwrap();
    assert_eq!((u.on, u.mode, u.setpoint, u.fan), (true, Mode::Heat, 41, Some(2)));
    act(json!({"on": false})).unwrap();
    assert_eq!(commands(&f), ["getAirconStat", "setAirconStat"]);
    let u = state::read(&f.borrow().stat).unwrap();
    assert_eq!((u.on, u.mode, u.setpoint, u.fan), (false, Mode::Heat, 41, Some(2)));
    act(json!({"on": true, "setpoint": 12.0})).unwrap();
    assert_eq!(state::read(&f.borrow().stat).unwrap().setpoint, 36);
    act(json!({"speed": 0})).unwrap();
    assert_eq!(state::read(&f.borrow().stat).unwrap().fan, Some(0), "automatic");
    assert!(act(json!({"mode": "aux_heating"})).is_err());
    assert!(act(json!({})).is_err());
    assert_eq!(f.borrow().clients, ["phone", "breezone-0a1b2c3d4e5f"]);
    MitsubishiHeavy::forget(json!({"host": HOST}), None).unwrap();
    assert_eq!(f.borrow().clients, ["phone"]);
}

#[test]
fn a_recent_unit_is_driven_in_its_own_name() {
    // Its firmware says so, or the refusal of the first format does.
    for (mcu, tried) in [("150", vec!["2.0", "2.0", "2.0"]), ("131", vec!["1.0", "1.0", "2.0", "2.0"])] {
        let f = unit("https", Fake { stat: COOLING.into(), mcu, recent: true, ..Fake::default() });
        let m = open();
        m.act("unit", "climate.zone", "set", &params(json!({"on": false}))).unwrap();
        assert!(!state::read(&f.borrow().stat).unwrap().on);
        assert_eq!(f.borrow().clients, [MAC]);
        let formats: Vec<Value> = f.borrow().asked.iter().filter(|a| !a["command"].as_str().unwrap().starts_with("get")).map(|a| a["apiVer"].clone()).collect();
        assert_eq!(formats, tried);
        commands(&f);
        m.act("unit", "climate.zone", "set", &params(json!({"on": true}))).unwrap();
        assert_eq!(commands(&f), ["getAirconStat", "setAirconStat"]);
    }
    let f = unit("https", Fake { stat: COOLING.into(), mcu: "150", recent: true, clients: vec![MAC.into()], ..Fake::default() });
    MitsubishiHeavy::forget(json!({"host": HOST}), None).unwrap();
    assert_eq!(f.borrow().clients, [MAC]);
}

#[test]
fn a_refusal_says_why() {
    let act = || open().act("unit", "climate.zone", "set", &params(json!({"on": true})));
    let four = ["a", "b", "c", "d"].map(String::from).to_vec();
    let f = unit("http", Fake { stat: OFF.into(), clients: four, ..Fake::default() });
    assert!(matches!(act(), Err(Error::Invalid(m)) if m == FULL));
    f.borrow_mut().clients = vec!["breezone-0a1b2c3d4e5f".into()];
    f.borrow_mut().busy = true;
    assert!(matches!(act(), Err(Error::Invalid(m)) if m == BUSY));
    f.borrow_mut().stat = String::new();
    assert!(matches!(open().read(), Err(Error::Unreachable(_))));
}
