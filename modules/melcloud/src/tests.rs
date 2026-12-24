use super::*;
use breezone_module_sdk::{testing, Map};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_800_000_000;

fn refused<T>(r: Result<T>, with: &Error) {
    assert_eq!(r.err().map(|e| format!("{e:?}")), Some(format!("{with:?}")));
}

fn params(v: Value) -> State {
    v.as_object().cloned().unwrap_or_default().into_iter().collect()
}

fn air() -> Value {
    json!({"DeviceID": 11, "DeviceName": "Salon", "BuildingID": 5, "Type": 0, "MacAddress": "x", "Device": {
        "DeviceType": 0, "Power": true, "RoomTemperature": 24.5, "SetTemperature": 22.0, "OperationMode": 3, "FanSpeed": 3, "AutomaticFanSpeed": false, "NumberOfFanSpeeds": 5,
        "HasAutomaticFanSpeed": true, "CanCool": true, "CanHeat": true, "CanDry": false, "ModelSupportsAuto": true, "TemperatureIncrement": 0.5, "Offline": false, "SerialNumber": "S1",
        "MinTempCoolDry": 16.0, "MaxTempCoolDry": 31.0, "MinTempHeat": 10.0, "MaxTempHeat": 31.0, "MinTempAutomatic": 16.0, "MaxTempAutomatic": 31.0}})
}

fn water(two: bool) -> Value {
    json!({"DeviceID": 22, "DeviceName": "Ecodan", "BuildingID": 5, "Type": 1, "Zone1Name": "Rez-de-chaussée", "Zone2Name": null, "Device": {
        "DeviceType": 1, "Power": true, "OperationMode": 2, "HasThermostatZone1": true, "HasThermostatZone2": true, "HasZone2": two, "CanCool": true, "HasHotWaterTank": two,
        "CanSetTankTemperature": true, "MaxTankTemperature": 55, "TankWaterTemperature": 47.5, "SetTankWaterTemperature": 50, "ForcedHotWaterMode": false, "OutdoorTemperature": 7,
        "OperationModeZone1": 0, "OperationModeZone2": 2, "SetTemperatureZone1": 20.5, "SetTemperatureZone2": 21, "RoomTemperatureZone1": 20, "RoomTemperatureZone2": -39,
        "IdleZone1": false, "IdleZone2": true, "Offline": false}})
}

/// An account with these units; what is asked, in order, with its body.
fn account(devices: Vec<Value>) -> Rc<RefCell<Vec<(String, Value)>>> {
    testing::reset();
    testing::set_now(NOW);
    testing::account("melcloud", &json!({"email": "a@example.com", "password": "bon", "context_key": "K1"}));
    let asked = Rc::new(RefCell::new(vec![]));
    let answer = |status, v: Value| host::Answer { status, headers: vec![], body: v.to_string().into_bytes() };
    let log = Rc::clone(&asked);
    testing::respond("POST", "Login/ClientLogin", move |_, b| {
        let v: Value = breezone_module_sdk::serde_json::from_slice(b).unwrap();
        log.borrow_mut().push(("login".into(), Value::Null));
        let good = v["Password"] == "bon";
        answer(200, if good { json!({"ErrorId": null, "LoginData": {"ContextKey": "K2"}}) } else { json!({"ErrorId": 1, "LoginData": null}) })
    });
    let (list, log) = (devices.clone(), Rc::clone(&asked));
    testing::respond("GET", "User/ListDevices", move |h, _| {
        log.borrow_mut().push(("list".into(), Value::Null));
        // The session of the account has ended when it is « old ».
        if h.contains(&("X-MitsContextKey", "old")) {
            return answer(401, Value::Null);
        }
        let (first, rest) = list.split_at(1);
        answer(200, json!([{"Name": "Maison", "Structure": {"Devices": first, "Areas": [], "Floors": [{"Devices": [], "Areas": [{"Devices": rest}]}]}}]))
    });
    for d in devices {
        let mut state: Map<String, Value> = d["Device"].as_object().unwrap().clone();
        let speed = state.remove("FanSpeed").unwrap_or(Value::Null);
        state.insert("SetFanSpeed".into(), speed);
        testing::answer_json("GET", &format!("Device/Get?id={}&buildingID=5", d["DeviceID"]), &Value::Object(state));
    }
    for path in ["Device/SetAta", "Device/SetAtw"] {
        let log = Rc::clone(&asked);
        testing::respond("POST", path, move |_, b| {
            let v: Value = breezone_module_sdk::serde_json::from_slice(b).unwrap();
            log.borrow_mut().push((path.into(), v.clone()));
            answer(200, v)
        });
    }
    asked
}

fn last(asked: &RefCell<Vec<(String, Value)>>) -> Value {
    asked.borrow().last().unwrap().1.clone()
}

#[test]
fn an_air_conditioner() {
    let asked = account(vec![air()]);
    let d: Melcloud = testing::open(json!({}), None);
    assert_eq!(testing::check(&d, MANIFEST)["11"], params(json!({"on": true, "mode": "cooling", "setpoint": 22.0, "room_temp": 24.5, "speed": 60, "demand": true})));
    let set = |v: Value| d.act("11", "climate.zone", "set", &params(v));

    set(json!({"mode": "heating", "setpoint": 9.0, "speed": 0})).unwrap();
    let v = last(&asked);
    assert_eq!((&v["EffectiveFlags"], &v["HasPendingCommand"]), (&json!(0x0F), &json!(true)));
    assert_eq!((&v["Power"], &v["OperationMode"], &v["SetTemperature"], &v["SetFanSpeed"]), (&json!(true), &json!(1), &json!(10.0), &json!(0)));
    assert_eq!(v["RoomTemperature"], 24.5, "the whole state goes back");
    // The answer is told, without another reading.
    let states: BTreeMap<String, State> = d.read().unwrap().into_iter().collect();
    assert_eq!((&states["11"]["mode"], &states["11"]["speed"], &states["11"]["setpoint"]), (&json!("heating"), &json!(0), &json!(10.0)));

    set(json!({"mode": "stop"})).unwrap();
    assert_eq!((last(&asked)["EffectiveFlags"].clone(), last(&asked)["Power"].clone()), (json!(1), json!(false)));
    set(json!({"speed": 41})).unwrap();
    assert_eq!((last(&asked)["EffectiveFlags"].clone(), last(&asked)["SetFanSpeed"].clone()), (json!(8), json!(3)));
    assert!(matches!(set(json!({"mode": "dry"})), Err(Error::Unsupported(_))), "not on this unit");
    assert!(set(json!({})).is_err());
    assert!(d.act("99", "climate.zone", "set", &params(json!({"on": true}))).is_err(), "another account");
    assert_eq!(asked.borrow().iter().filter(|(k, _)| k == "list").count(), 1);
    assert!(!d.diagnostic().unwrap().to_string().contains("S1"));
}

#[test]
fn a_heat_pump_with_two_zones_and_a_tank() {
    let asked = account(vec![air(), water(true)]);
    let d: Melcloud = testing::open(json!({}), None);
    let states = testing::check(&d, MANIFEST);
    assert_eq!(states["22/zone1"], params(json!({"on": true, "mode": "heating", "setpoint": 20.5, "room_temp": 20.0, "demand": true})));
    // On a curve, without a room sensor.
    assert_eq!(states["22/zone2"], params(json!({"on": true, "mode": "heating", "demand": false})));
    assert_eq!(states["22/tank-setpoint"]["max"], 55.0);
    assert_eq!((&states["22/tank"]["temperature"], &states["22/outdoor"]["temperature"], &states["22/power"]["on"]), (&json!(47.5), &json!(7.0), &json!(true)));
    let names: Vec<String> = d.describe().unwrap().devices.into_iter().map(|d| d.name).collect();
    assert!(names.contains(&"Ecodan · Rez-de-chaussée".to_string()) && names.contains(&"Ecodan · zone 2".to_string()), "{names:?}");

    let zone = |z: &str, v: Value| d.act(z, "climate.zone", "set", &params(v));
    zone("22/zone1", json!({"setpoint": 21.3})).unwrap();
    assert_eq!((last(&asked)["EffectiveFlags"].clone(), last(&asked)["SetTemperatureZone1"].clone()), (json!(0x2_0000_0080_i64), json!(21.5)));
    zone("22/zone2", json!({"mode": "cooling", "setpoint": 24})).unwrap();
    assert_eq!((last(&asked)["EffectiveFlags"].clone(), last(&asked)["OperationModeZone2"].clone()), (json!(0x8_0000_0200_i64 | 0x11), json!(3)));
    // A zone never stops the hot water; a curve takes no setpoint.
    let before = asked.borrow().len();
    refused(zone("22/zone1", json!({"on": false})), &Error::Unsupported(unit::WHOLE.into()));
    refused(zone("22/zone2", json!({"setpoint": 20})), &Error::Unsupported(unit::FLOW.into()));
    assert_eq!(asked.borrow().len(), before);

    d.act("22/power", "generic.switch", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(last(&asked)["EffectiveFlags"], 1);
    d.act("22/hot-water-now", "generic.switch", "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(last(&asked)["EffectiveFlags"], 0x1_0000);
    d.act("22/tank-setpoint", "generic.number", "set", &params(json!({"value": 80}))).unwrap();
    assert_eq!((last(&asked)["EffectiveFlags"].clone(), last(&asked)["SetTankWaterTemperature"].clone()), (json!(0x1_0000_0000_0020_i64), json!(55.0)));
}

#[test]
fn a_heat_pump_that_is_only_one_zone_stops_with_it() {
    let asked = account(vec![water(false)]);
    let d: Melcloud = testing::open(json!({}), None);
    let states = testing::check(&d, MANIFEST);
    assert_eq!(states.len(), 2, "the zone and the outside: {states:?}");
    d.act("22/zone1", "climate.zone", "set", &params(json!({"mode": "stop"}))).unwrap();
    assert_eq!((last(&asked)["EffectiveFlags"].clone(), last(&asked)["Power"].clone()), (json!(1), json!(false)));
}

#[test]
fn units_left_out() {
    let mut vent = air();
    vent["Type"] = json!(3);
    vent["DeviceID"] = json!(33);
    let mut off = air();
    off["Device"]["Offline"] = json!(true);
    account(vec![off, vent]);
    let d: Melcloud = testing::open(json!({}), None);
    assert_eq!(d.describe().unwrap().devices.len(), 1);
    assert!(d.read().unwrap().is_empty(), "out of reach");
}

#[test]
fn the_session_is_opened_again_and_a_wrong_password_is_tried_once() {
    let asked = account(vec![air()]);
    testing::account("melcloud", &json!({"email": "a@example.com", "password": "bon", "context_key": "old"}));
    let d: Melcloud = testing::open(json!({}), None);
    assert_eq!(d.read().unwrap().len(), 1);
    assert_eq!(asked.borrow().iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["list", "login", "list"]);
    assert_eq!(host::account("melcloud").unwrap()["context_key"], "K2");

    testing::account("melcloud", &json!({"email": "a@example.com", "password": "faux", "context_key": "old"}));
    let d: Melcloud = testing::open(json!({}), None);
    asked.borrow_mut().clear();
    for minute in 0..30 {
        testing::set_now(NOW + minute * 60);
        refused(d.read(), &Error::Invalid(api::WRONG.into()));
    }
    assert_eq!(asked.borrow().iter().filter(|(k, _)| k == "login").count(), 1);
}

#[test]
fn nothing_of_another_account_is_reached() {
    account(vec![air()]);
    let d: Melcloud = testing::open(json!({}), None);
    assert_eq!(d.read().unwrap()[0].0, "11");
    let asked = account(vec![water(false)]);
    testing::account("melcloud", &json!({"email": "b@example.com", "password": "bon", "context_key": "K1"}));
    assert!(d.act("11", "climate.zone", "set", &params(json!({"on": true}))).is_err());
    assert_eq!(asked.borrow().len(), 1, "only its own list");
    assert!(d.read().unwrap().iter().all(|(r, _)| r.starts_with("22/")));
    testing::reset();
    assert!(d.read().is_err(), "no account");
}

#[test]
fn read_seldom_and_left_alone_when_it_asks() {
    let asked = account(vec![air()]);
    let d: Melcloud = testing::open(json!({}), None);
    for minute in 0..15 {
        testing::set_now(NOW + minute * 60);
        d.read().unwrap();
    }
    assert_eq!(asked.borrow().len(), 3);
    let tries = Rc::new(Cell::new(0));
    let count = Rc::clone(&tries);
    testing::respond("GET", "User/ListDevices", move |_, _| {
        count.set(count.get() + 1);
        host::Answer { status: 429, headers: vec![], body: vec![] }
    });
    for minute in 15..70 {
        testing::set_now(NOW + minute * 60);
        assert_eq!(d.read().unwrap().len(), 1, "the last state");
    }
    assert_eq!(tries.get(), 1);
    refused(d.act("11", "climate.zone", "set", &params(json!({"on": true}))), &Error::Unreachable(api::BUSY.into()));
    testing::set_now(NOW + 4 * 3600);
    assert!(d.read().is_err(), "too old to be told");
}

#[test]
fn the_account() {
    account(vec![air(), water(true)]);
    Account::check().unwrap();
    let a = host::account("melcloud").unwrap();
    assert_eq!((&a["context_key"], &a["shown"]["devices"]), (&json!("K2"), &json!(["Salon", "Ecodan"])));
    testing::account("melcloud", &json!({"email": "a@example.com", "password": "faux"}));
    refused(Account::check(), &Error::Invalid(api::WRONG.into()));
    testing::account("melcloud", &json!({"email": "a@example.com"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(_))));
}

#[test]
fn a_service_that_fails_from_the_start_is_not_asked_each_minute() {
    account(vec![air()]);
    let tries = Rc::new(Cell::new(0));
    let count = Rc::clone(&tries);
    testing::respond("GET", "User/ListDevices", move |_, _| {
        count.set(count.get() + 1);
        host::Answer { status: 500, headers: vec![], body: vec![] }
    });
    let d: Melcloud = testing::open(json!({}), None);
    for minute in 0..10 {
        testing::set_now(NOW + minute * 60);
        assert!(d.read().is_err());
    }
    assert_eq!(tries.get(), 2);
    // Another password is tried at once.
    testing::account("melcloud", &json!({"email": "a@example.com", "password": "autre", "context_key": "K1"}));
    assert!(d.read().is_err());
    assert_eq!(tries.get(), 3);
}
