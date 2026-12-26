use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn answer(status: u16, v: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

type Sent = Rc<RefCell<Vec<(String, Value)>>>;

fn bench(all: &[(&str, &str, Value, Value)]) -> Sent {
    testing::reset();
    testing::set_now(1_767_225_600);
    testing::account("electrolux", &json!({"api_key": "key", "token": "r0"}));
    testing::respond("POST", "/token/refresh", |headers, body| {
        assert!(headers.contains(&("x-api-key", "key")));
        let good = serde_json::from_slice::<Value>(body).unwrap()["refreshToken"] == "r0";
        answer(if good { 200 } else { 401 }, &json!({"accessToken": "t1", "refreshToken": "r1", "expiresIn": 43200}))
    });
    let list: Vec<Value> = all.iter().map(|(id, kind, ..)| json!({"applianceId": id, "applianceName": kind, "applianceType": kind})).collect();
    let list = json!(list);
    testing::respond("GET", "/api/v1/appliances", move |_, _| answer(200, &list));
    let sent: Sent = Rc::default();
    for (id, _, able, said) in all {
        let (info, state) = (json!({"applianceInfo": {}, "capabilities": able}), json!({"connectionState": "Connected", "properties": {"reported": said}}));
        testing::respond("GET", &format!("/appliances/{}/info", encode(id)), move |_, _| answer(200, &info));
        testing::respond("GET", &format!("/appliances/{}/state", encode(id)), move |_, _| answer(200, &state));
        let (log, name) = (Rc::clone(&sent), id.to_string());
        testing::respond("PUT", &format!("/appliances/{}/command", encode(id)), move |_, body| {
            log.borrow_mut().push((name.clone(), serde_json::from_slice(body).unwrap()));
            answer(200, &json!({}))
        });
    }
    sent
}

fn choice_of(words: &[&str]) -> Value {
    let all: breezone_module_sdk::Map<String, Value> = words.iter().map(|w| (w.to_string(), json!({}))).collect();
    json!({"access": "readwrite", "type": "string", "values": all})
}

fn act(e: &Electrolux, reference: &str, action: &str, p: Value) -> Result<()> {
    e.act(reference, "x", action, &p.as_object().unwrap().clone())
}

#[test]
fn a_washing_machine_and_a_fridge() {
    let washer = json!({"executeCommand": choice_of(&["START", "PAUSE", "RESUME", "STOPRESET"]), "timeToEnd": {"access": "read", "type": "number"}});
    let fridge = json!({
        "fridge": {"targetTemperatureC": {"access": "readwrite", "type": "temperature", "min": 1.0, "max": 7.0, "step": 1.0}, "doorState": choice_of(&["OPEN", "CLOSED"]), "fastMode": choice_of(&["ON", "OFF"])},
        "freezer": {"targetTemperatureC": {"access": "read", "type": "temperature"}}
    });
    let sent = bench(&[
        (
            "9:WM-1",
            "WM",
            washer,
            json!({"applianceState": "RUNNING", "timeToEnd": 3540, "remoteControl": "ENABLED", "doorState": "CLOSED", "cyclePhase": "RINSE", "userSelections": {"programUID": "COTTON_PR_ECO40-60"}, "alerts": [{"code": "DETERGENT_LOW"}]}),
        ),
        (
            "9:CR-2",
            "CR",
            fridge,
            json!({"fridge": {"targetTemperatureC": 4, "doorState": "OPEN", "fastMode": "OFF"}, "freezer": {"targetTemperatureC": -18, "displayTemperatureC": -17.9}, "sensorHumidity": 41}),
        ),
    ]);
    let e = testing::open::<Electrolux>(json!({}), None);
    let s = testing::check(&e, MANIFEST);
    assert_eq!((&s["9:WM-1/state"]["text"], &s["9:WM-1/state"]["value"]), (&json!("En marche"), &json!(59.0)));
    assert_eq!((&s["9:WM-1/program"]["text"], &s["9:WM-1/alert"]["text"], &s["9:WM-1/door"]["open"]), (&json!("Eco40-60 – Rinçage"), &json!("Detergent low"), &json!(false)));
    assert_eq!(
        (&s["9:CR-2/fridge.target"]["value"], &s["9:CR-2/fridge.door"]["open"], &s["9:CR-2/freezer.temperature"]["temperature"]),
        (&json!(4.0), &json!(true), &json!(-17.9))
    );
    act(&e, "9:WM-1/pause", "press", json!({})).unwrap();
    act(&e, "9:CR-2/fridge.target", "set", json!({"value": 12})).unwrap();
    act(&e, "9:CR-2/fridge.fast", "set", json!({"on": true})).unwrap();
    assert!(act(&e, "9:CR-2/freezer.target", "set", json!({"value": -20})).is_err());
    assert_eq!(
        *sent.borrow(),
        [
            ("9:WM-1".to_string(), json!({"executeCommand": "PAUSE"})),
            ("9:CR-2".into(), json!({"fridge": {"targetTemperatureC": 7.0}})),
            ("9:CR-2".into(), json!({"fridge": {"fastMode": "ON"}})),
        ]
    );
    let s = testing::check(&e, MANIFEST);
    assert_eq!((&s["9:WM-1/state"]["text"], &s["9:CR-2/fridge.fast"]["on"]), (&json!("En pause"), &json!(true)));
}

#[test]
fn what_heats_is_not_started() {
    let dryer = json!({"executeCommand": choice_of(&["START", "PAUSE", "STOPRESET"])});
    bench(&[
        ("TD", "TD", dryer, json!({"applianceState": "READY_TO_START", "remoteControl": "ENABLED"})),
        ("WM", "WM", json!({"executeCommand": choice_of(&["START"])}), json!({"applianceState": "READY_TO_START", "remoteControl": "DISABLED"})),
    ]);
    let e = testing::open::<Electrolux>(json!({}), None);
    assert!(matches!(act(&e, "TD/start", "press", json!({})), Err(Error::Unsupported(_))));
    assert!(matches!(act(&e, "WM/start", "press", json!({})), Err(Error::Invalid(m)) if m.contains("remote control")));
}

#[test]
fn an_air_conditioner_a_purifier_and_a_robot() {
    let air = json!({"airConditioner": {"executeCommand": choice_of(&["ON", "OFF"]), "mode": choice_of(&["COOL", "HEAT", "FANONLY"]), "fanMode": choice_of(&["AUTO", "LOW", "HIGH"]), "targetTemperature": {"access": "readwrite", "type": "number", "range": [16, 30, 1]}}});
    let purifier = json!({"Workmode": choice_of(&["Manual", "Auto", "PowerOff"]), "Fanspeed": {"access": "readwrite", "type": "int", "min": 1, "max": 9, "step": 1}});
    let sent = bench(&[
        ("1:AC", "DAM_AC", air, json!({"airConditioner": {"applianceState": "OFF", "mode": "COOL", "targetTemperature": 24, "fanMode": "AUTO"}, "temperature": 26.4})),
        ("P", "PUREA9", purifier, json!({"Workmode": "Auto", "Fanspeed": 3, "PM2_5": 7, "Temp": 21, "Humidity": 48, "CO2": 612, "FilterLife": 80})),
        ("R", "PUREi9", json!({}), json!({"robotStatus": 9, "batteryStatus": 3})),
    ]);
    let e = testing::open::<Electrolux>(json!({}), None);
    let s = testing::check(&e, MANIFEST);
    assert_eq!((&s["1:AC"]["on"], &s["1:AC"]["mode"], &s["1:AC"]["room_temp"], &s["1:AC/fan"]["value"]), (&json!(false), &json!("stop"), &json!(26.4), &json!("Auto")));
    assert_eq!((&s["P"]["speed"], &s["P"]["preset"], &s["P/pm25"]["value"], &s["P/air"]["co2"]), (&json!(33), &json!("Auto"), &json!(7.0), &json!(612)));
    assert_eq!((&s["R"]["status"], &s["R"]["battery"]), (&json!("docked"), &json!(50)));
    act(&e, "1:AC", "set", json!({"mode": "heating", "setpoint": 21})).unwrap();
    act(&e, "P", "set", json!({"speed": 100})).unwrap();
    act(&e, "P", "set", json!({"on": false})).unwrap();
    act(&e, "R", "start", json!({})).unwrap();
    let one = |v: Value| json!({"commands": [{"airConditioner": v}]});
    assert_eq!(
        sent.borrow().iter().map(|(_, v)| v.clone()).collect::<Vec<_>>(),
        [
            one(json!({"executeCommand": "ON"})),
            one(json!({"mode": "HEAT"})),
            one(json!({"targetTemperature": 21.0})),
            json!({"Workmode": "Manual"}),
            json!({"Fanspeed": 9}),
            json!({"Workmode": "PowerOff"}),
            json!({"CleaningCommand": "play"}),
        ]
    );
}

#[test]
fn the_token_typed_serves_once() {
    bench(&[("P", "PUREA9", json!({}), json!({}))]);
    Account::check().unwrap();
    let a = host::account("electrolux").unwrap();
    assert_eq!((&a["shown"], &a["refresh_token"]), (&json!({"devices": ["PUREA9"]}), &json!("r1")));
    // The next one is used, and refused here.
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("token")));
    testing::account("electrolux", &json!({"api_key": "key", "token": "r0", "typed": "old", "refresh_token": "old"}));
    Account::check().unwrap();
}
