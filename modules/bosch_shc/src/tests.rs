use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const INFO: &str = "https://192.168.1.60:8446/smarthome/public/information";
const CLIENTS: &str = "https://192.168.1.60:8443/smarthome/clients";

fn http(status: u16, body: &str, chunked: bool) -> Vec<u8> {
    if chunked {
        let (a, b) = body.split_at(body.len() / 2);
        format!("HTTP/1.1 {status} OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{a}\r\n{:x};x=1\r\n{b}\r\n0\r\n\r\n", a.len(), b.len()).into_bytes()
    } else {
        format!("HTTP/1.1 {status} OK\r\nContent-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
    }
}

fn service(device: &str, id: &str, state: &Value) -> Value {
    json!({"@type": "DeviceServiceData", "id": id, "deviceId": device, "state": state, "path": format!("/devices/{device}/services/{id}")})
}

fn services() -> Value {
    let mut all = vec![
        service(
            "roomClimateControl_hz_1",
            "RoomClimateControl",
            &json!({"@type": "climateControlState", "operationMode": "AUTOMATIC", "setpointTemperature": 20.5, "boostMode": false, "supportsBoostMode": true, "summerMode": false, "roomControlMode": "HEATING", "hasDemand": true}),
        ),
        service("roomClimateControl_hz_1", "TemperatureLevel", &json!({"@type": "temperatureLevelState", "temperature": 19.64})),
        service("hdm:HomeMaticIP:C1", "ShutterContact", &json!({"@type": "shutterContactState", "value": "OPEN"})),
        service("hdm:HomeMaticIP:P1", "PowerSwitch", &json!({"@type": "powerSwitchState", "switchState": "ON"})),
        service("hdm:HomeMaticIP:P1", "PowerMeter", &json!({"@type": "powerMeterState", "powerConsumption": 12.5, "energyConsumption": 4210.0})),
        service("hdm:HomeMaticIP:S1", "ShutterControl", &json!({"@type": "shutterControlState", "level": 0.35, "operationState": "STOPPED", "calibrated": true})),
        service("hdm:ZigBee:M1", "LatestMotion", &json!({"@type": "latestMotionState", "latestMotionDetected": "2026-01-02T03:04:05.000Z"})),
        service("hdm:ZigBee:M1", "MultiLevelSensor", &json!({"@type": "multiLevelSensorState", "illuminance": 120})),
        service("hdm:ZigBee:T1", "AirQualityLevel", &json!({"@type": "airQualityLevelState", "temperature": 21.3, "humidity": 48.2, "purity": 620, "combinedRating": "GOOD"})),
        service("hdm:ZigBee:T1", "Alarm", &json!({"@type": "alarmState", "value": "IDLE_OFF"})),
        service("hdm:PhilipsHueBridge:L1", "BinarySwitch", &json!({"@type": "binarySwitchState", "on": true})),
        service("hdm:PhilipsHueBridge:L1", "MultiLevelSwitch", &json!({"@type": "multiLevelSwitchState", "level": 60})),
        service(
            "hdm:PhilipsHueBridge:L1",
            "HueColorTemperature",
            &json!({"@type": "colorTemperatureState", "colorTemperature": 250, "colorTemperatureRange": {"minCt": 153, "maxCt": 500}}),
        ),
        service("hdm:HomeMaticIP:W1", "Keypad", &json!({"@type": "keypadState", "keyCode": 0})),
    ];
    let mut battery = service("hdm:HomeMaticIP:C1", "BatteryLevel", &Value::Null);
    battery["faults"] = json!({"entries": [{"type": "LOW_BATTERY", "category": "WARNING"}]});
    all.push(battery);
    json!(all)
}

fn devices() -> Value {
    let d = |id: &str, model: &str, name: &str, room: &str| json!({"@type": "device", "id": id, "deviceModel": model, "name": name, "roomId": room, "deviceServiceIds": []});
    json!([
        d("roomClimateControl_hz_1", "ROOM_CLIMATE_CONTROL", "-RoomClimateControl-", "hz_1"),
        d("hdm:HomeMaticIP:C1", "SWD", "Fenêtre", "hz_1"),
        d("hdm:HomeMaticIP:P1", "PSM", "Prise", "hz_1"),
        d("hdm:HomeMaticIP:S1", "BBL", "Volet", "hz_2"),
        d("hdm:ZigBee:M1", "MD", "Mouvement", "hz_2"),
        d("hdm:ZigBee:T1", "TWINGUARD", "Twinguard", "hz_2"),
        d("hdm:PhilipsHueBridge:L1", "HUE_LIGHT", "Lampe", "hz_2"),
        d("hdm:HomeMaticIP:W1", "WRC2", "Télécommande", "hz_2")
    ])
}

/// The requests seen on port 8444, but those of the poll.
type Calls = Rc<RefCell<Vec<(String, Value)>>>;

fn bench() -> Calls {
    testing::reset();
    testing::set_now(time_of("2026-01-02T03:05:00Z"));
    testing::answer_json(
        "GET",
        INFO,
        &json!({"apiVersions": ["2.9", "3.2"], "shcIpAddress": "192.168.1.60", "macAddress": "64-DA-A0-00-00-01", "softwareUpdateState": {"swInstalledVersion": "10.20.1"}}),
    );
    testing::respond("POST", CLIENTS, |headers, body| {
        let password = headers.iter().find(|(k, _)| *k == "Systempassword").map(|(_, v)| *v);
        let v: Value = serde_json::from_slice(body).unwrap();
        assert!(v["certificate"].as_str().unwrap().starts_with("-----BEGIN CERTIFICATE-----\r"));
        let status = if password == Some("c2VjcmV0") { 201 } else { 401 };
        host::Answer { status, headers: vec![], body: b"{\"token\":\"x:y\"}".to_vec() }
    });
    let calls: Calls = Rc::default();
    let seen = Rc::clone(&calls);
    testing::answer_sent(move |_, p| {
        let text = String::from_utf8_lossy(p).to_string();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        let line = head.lines().next().unwrap().trim_end_matches(" HTTP/1.1").to_string();
        let body: Value = serde_json::from_str(body).unwrap_or_default();
        let answer = match line.as_str() {
            "GET /smarthome/rooms" => json!([{"@type": "room", "id": "hz_1", "name": "Salon"}, {"@type": "room", "id": "hz_2", "name": "Bureau"}]),
            "GET /smarthome/devices" => devices(),
            "GET /smarthome/services" => services(),
            "GET /smarthome/scenarios" => json!([{"@type": "scenario", "id": "a-1", "name": "Bonne nuit"}]),
            "GET /smarthome/intrusion/states/system" => {
                json!({"@type": "systemState", "armingState": {"state": "SYSTEM_DISARMED"}, "alarmState": {"value": "ALARM_OFF"}, "activeConfigurationProfile": {"profileId": "0"}})
            }
            "POST /remote/json-rpc" if body[0]["method"] == "RE/subscribe" => json!([{"jsonrpc": "2.0", "result": "e71k823d0-16"}]),
            "POST /remote/json-rpc" => return vec![],
            _ => {
                seen.borrow_mut().push((line, body));
                return vec![http(204, "", false)];
            }
        };
        // In two pieces, the second chunked too.
        let whole = http(200, &answer.to_string(), true);
        let (a, b) = whole.split_at(whole.len() / 3);
        vec![a.to_vec(), b.to_vec()]
    });
    calls
}

fn time_of(text: &str) -> i64 {
    home::time(text).unwrap()
}

fn open() -> Bosch {
    testing::open(json!({"host": "192.168.1.60"}), Some(json!({"password": "secret"})))
}

fn params(v: &Value) -> State {
    v.as_object().unwrap().clone().into_iter().collect()
}

#[test]
fn a_home_is_read() {
    bench();
    let b = open();
    let s = testing::check(&b, MANIFEST);
    assert_eq!(s["roomClimateControl_hz_1"], params(&json!({"on": true, "setpoint": 20.5, "room_temp": 19.6, "mode": "heating", "demand": true})));
    assert_eq!(s["roomClimateControl_hz_1/schedule"]["on"], true);
    assert_eq!(s["hdm:HomeMaticIP:C1"]["open"], true);
    assert_eq!(s["hdm:HomeMaticIP:C1/battery"]["code"], "yes");
    assert_eq!((&s["hdm:HomeMaticIP:P1"]["on"], &s["hdm:HomeMaticIP:P1/energy"]["energy_in"]), (&json!(true), &json!(4.21)));
    assert_eq!(s["hdm:HomeMaticIP:S1"]["position"], 35);
    assert_eq!((&s["hdm:ZigBee:M1"]["motion"], &s["hdm:ZigBee:M1/air"]["illuminance"]), (&json!(true), &json!(120.0)));
    assert_eq!(s["hdm:ZigBee:T1/purity"]["text"], "Bon");
    assert_eq!(s["hdm:PhilipsHueBridge:L1"]["color_temp"], 4000);
    assert_eq!(s["alarm"]["value"], DISARMED);
    let d = b.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("bosch-shc-64:da:a0:00:00:01"));
    assert_eq!(d.devices.iter().find(|d| d.reference == "roomClimateControl_hz_1").unwrap().name, "Chauffage Salon");
    let rooms = b.rooms().unwrap();
    assert_eq!(rooms[1].name, "Salon");
    assert!(rooms[1].references.contains(&"hdm:HomeMaticIP:P1/energy".to_string()));
    assert_eq!(b.scenes().unwrap()[0].name, "Bonne nuit");
    // Registered once.
    let kept = testing::swap_store(Default::default());
    assert!(kept.contains_key(KEPT));
    assert_eq!(testing::requests().iter().filter(|r| r.contains("/clients")).count(), 1);
}

#[test]
fn a_home_is_commanded() {
    let calls = bench();
    let b = open();
    b.act("roomClimateControl_hz_1", "climate.zone", "set", &params(&json!({"setpoint": 21.2}))).unwrap();
    b.act("roomClimateControl_hz_1", "climate.zone", "set", &params(&json!({"on": false}))).unwrap();
    b.act("hdm:HomeMaticIP:P1", "switch.relay", "set", &params(&json!({"on": false}))).unwrap();
    b.act("hdm:HomeMaticIP:S1", "cover.position", "set", &params(&json!({"position": 80}))).unwrap();
    b.act("hdm:HomeMaticIP:S1", "cover.position", "stop", &State::new()).unwrap();
    b.act("hdm:PhilipsHueBridge:L1", "light", "set", &params(&json!({"brightness": 30, "color_temp": 2700}))).unwrap();
    assert!(b.act("hdm:PhilipsHueBridge:L1", "light", "set", &params(&json!({"color": "#ff0000"}))).is_err());
    b.act("alarm", "generic.select", "set", &params(&json!({"value": "Protection partielle"}))).unwrap();
    b.activate_scene("a-1").unwrap();
    let put = |d: &str, s: &str, v: Value| (format!("PUT /smarthome/devices/{d}/services/{s}/state"), v);
    assert_eq!(
        *calls.borrow(),
        [
            put("roomClimateControl_hz_1", "RoomClimateControl", json!({"@type": "climateControlState", "setpointTemperature": 21.0})),
            put("roomClimateControl_hz_1", "RoomClimateControl", json!({"@type": "climateControlState", "summerMode": true})),
            put("hdm:HomeMaticIP:P1", "PowerSwitch", json!({"@type": "powerSwitchState", "switchState": "OFF"})),
            put("hdm:HomeMaticIP:S1", "ShutterControl", json!({"@type": "shutterControlState", "level": 0.8})),
            put("hdm:HomeMaticIP:S1", "ShutterControl", json!({"@type": "shutterControlState", "operationState": "STOPPED"})),
            put("hdm:PhilipsHueBridge:L1", "BinarySwitch", json!({"@type": "binarySwitchState", "on": true})),
            put("hdm:PhilipsHueBridge:L1", "MultiLevelSwitch", json!({"@type": "multiLevelSwitchState", "level": 30})),
            put("hdm:PhilipsHueBridge:L1", "HueColorTemperature", json!({"@type": "colorTemperatureState", "colorTemperature": 370})),
            ("POST /smarthome/intrusion/actions/arm".into(), json!({"@type": "armRequest", "profileId": "1"})),
            ("POST /smarthome/scenarios/a-1/triggers".into(), Value::Null),
        ]
    );
}

#[test]
fn what_changes_comes_by_itself() {
    bench();
    let b = open();
    b.describe().unwrap();
    let socket = b.poll.borrow().as_ref().unwrap().socket.unwrap();
    let press =
        service("hdm:HomeMaticIP:W1", "Keypad", &json!({"@type": "keypadState", "keyName": "LOWER_BUTTON", "eventType": "PRESS_LONG", "eventTimestamp": 1_767_323_100_000_i64}));
    let news = json!([{"jsonrpc": "2.0", "result": [service("hdm:HomeMaticIP:C1", "ShutterContact", &json!({"@type": "shutterContactState", "value": "CLOSED"})), press]}]);
    b.on_message(socket, &http(200, &news.to_string(), false)).unwrap();
    assert_eq!(testing::presses(), [("hdm:HomeMaticIP:W1".to_string(), 2, "long".to_string())]);
    assert_eq!(testing::changed_count(), 1);
    let s: BTreeMap<String, State> = b.read().unwrap().into_iter().collect();
    assert_eq!(s["hdm:HomeMaticIP:C1"]["open"], false);
    // Asked again at once.
    let polls = testing::sent().iter().filter(|(_, p)| String::from_utf8_lossy(p).contains("RE/longPoll")).count();
    assert_eq!(polls, 2);
}

#[test]
fn the_button_and_the_password_are_told() {
    bench();
    let wrong: Bosch = testing::open(json!({"host": "192.168.1.60"}), Some(json!({"password": "other"})));
    assert!(matches!(wrong.describe(), Err(Error::Invalid(e)) if e.contains("password")));
    // Its port is closed until the button is pressed.
    testing::reset();
    testing::answer_json("GET", INFO, &json!({"shcIpAddress": "192.168.1.60", "macAddress": "64-DA-A0-00-00-01"}));
    assert!(matches!(open().describe(), Err(Error::Invalid(e)) if e == PRESS));
    assert_eq!(Bosch::identify("192.168.1.60", None).unwrap().mac.as_deref(), Some("64:da:a0:00:00:01"));
}
