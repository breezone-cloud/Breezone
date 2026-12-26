#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const T0: i64 = 1_800_000_000;
const FEATURES: &str = "https://api.viessmann-climatesolutions.com/iot/v2/features/installations/77/gateways/GW1";

fn feature(device: &str, name: &str, properties: Value, commands: Value) -> Value {
    let p: serde_json::Map<String, Value> = properties.as_object().unwrap().iter().map(|(k, v)| (k.clone(), if v.is_object() { v.clone() } else { json!({"value": v}) })).collect();
    json!({"feature": name, "deviceId": device, "isEnabled": true, "properties": p, "commands": commands})
}

fn takes(command: &str, param: &str, constraints: Value) -> Value {
    json!({command: {"isExecutable": true, "params": {param: {"constraints": constraints}}}})
}

fn vicare() -> ViCare {
    testing::reset();
    testing::set_now(T0);
    testing::account(api::ACCOUNT, &json!({"client_id": "c", "access_token": "a1", "refresh_token": "r1", "expires_at": T0 + 3600}));
    testing::answer_json(
        "GET",
        &format!("{}/equipment/installations?includeGateways=true", api::API),
        &json!({"data": [{"id": 77, "gateways": [{"serial": "GW1", "devices": [
            {"id": "0", "modelId": "E3_Vitocal_250A", "deviceType": "heating"},
            {"id": "zigbee-1", "modelId": "E3_RadiatorActuator", "deviceType": "zigbee"},
            {"id": "ees", "modelId": "E3_VitoCharge_05", "deviceType": "electricityStorage"}]}]}]}),
    );
    let program =
        |t: f64| takes("setTemperature", "targetTemperature", json!({"min": 3, "max": 37, "stepping": 1})).as_object().map(|c| (json!({"temperature": t}), json!(c))).unwrap();
    let (properties, commands) = program(20.0);
    let all = json!({"data": [
        feature("0", "heating.circuits", json!({"enabled": ["0"]}), json!({})),
        feature("0", "heating.circuits.0", json!({"active": true, "name": ""}), json!({})),
        feature("0", "heating.circuits.0.circulation.pump", json!({"status": "on"}), json!({})),
        feature("0", "heating.circuits.0.operating.modes.active", json!({"value": "heating"}), takes("setMode", "mode", json!({"enum": ["heating", "standby"]}))),
        feature("0", "heating.circuits.0.operating.programs.active", json!({"value": "normalHeating"}), json!({})),
        feature("0", "heating.circuits.0.operating.programs.normalHeating", properties, commands),
        feature("0", "heating.compressors.0", json!({"active": true}), json!({})),
        feature("0", "heating.dhw", json!({"active": true}), json!({})),
        feature("0", "heating.dhw.sensors.temperature.dhwCylinder", json!({"value": 46.8}), json!({})),
        feature("0", "heating.dhw.temperature.main", json!({"value": 55}), takes("setTargetTemperature", "temperature", json!({"min": 10, "max": 60, "stepping": 1}))),
        feature("0", "heating.dhw.operating.modes.active", json!({"value": "efficient"}), takes("setMode", "mode", json!({"enum": ["efficientWithMinComfort", "efficient", "off"]}))),
        feature("0", "heating.dhw.oneTimeCharge", json!({"active": false}), json!({"activate": {"isExecutable": true, "params": {}}, "deactivate": {}})),
        feature("0", "heating.sensors.temperature.outside", json!({"value": 12.2}), json!({})),
        feature("0", "heating.power.consumption.summary.heating", json!({"currentDay": {"value": 4.6, "unit": "kilowattHour"}}), json!({})),
        feature("zigbee-1", "trv.temperature", json!({"value": 21.5}), takes("setTargetTemperature", "temperature", json!({"min": 8, "max": 30, "stepping": 0.5}))),
        feature("zigbee-1", "trv.valve.position", json!({"position": 2}), json!({})),
        feature("zigbee-1", "device.sensors.temperature", json!({"value": 20.5}), json!({})),
        feature("zigbee-1", "device.power.battery", json!({"level": 36}), json!({})),
        feature("ees", "ess.stateOfCharge", json!({"value": 64}), json!({})),
        feature("ees", "ess.power", json!({"value": {"value": 900, "unit": "watt"}}), json!({})),
        feature("ees", "ess.operationState", json!({"value": "discharge"}), json!({})),
        feature("ees", "pcc.transfer.power.exchange", json!({"value": {"value": 120, "unit": "watt"}}), json!({})),
        feature("ees", "pcc.transfer.consumption.total", json!({"value": {"value": 3_258_900, "unit": "wattHour"}}), json!({})),
        feature("ees", "photovoltaic.production.current", json!({"value": {"value": 1.2, "unit": "kilowatt"}}), json!({})),
        feature("ees", "photovoltaic.production.cumulated", json!({"currentDay": {"value": 4534, "unit": "wattHour"}, "lifeCycle": {"value": 23498, "unit": "wattHour"}}), json!({}))
    ]});
    testing::answer_json("GET", &format!("{FEATURES}/features?includeDevicesFeatures=true"), &all);
    ViCare::open(json!({}), None).unwrap()
}

fn set(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn a_heat_pump_a_valve_and_a_battery_are_told() {
    let v = vicare();
    let s = testing::check(&v, include_str!("../manifest.json"));
    assert_eq!(s["GW1/0/circuit/0"], set(json!({"on": true, "mode": "heating", "demand": true, "setpoint": 20.0})));
    assert_eq!(s["GW1/0/dhw_mode"], set(json!({"value": "Économique", "options": ["Économique, confort minimal", "Économique", "Arrêt"]})));
    assert_eq!((&s["GW1/0/dhw"]["temperature"], &s["GW1/0/dhw_setpoint"]["value"], &s["GW1/0/dhw_boost"]["on"]), (&json!(46.8), &json!(55.0), &json!(false)));
    assert_eq!(s["GW1/0/power_heating"], set(json!({"value": 4.6, "unit": "kWh"})));
    assert_eq!(s["GW1/zigbee-1/valve"], set(json!({"on": true, "mode": "heating", "demand": true, "setpoint": 21.5, "room_temp": 20.5, "battery": 36.0})));
    assert_eq!(s["GW1/ees/battery"], set(json!({"soc": 64, "status": "discharging", "power": -900.0})));
    assert_eq!((&s["GW1/ees/grid"]["energy_in"], &s["GW1/ees/solar"]["power"], &s["GW1/ees/solar"]["energy_today"]), (&json!(3258.9), &json!(1200.0), &json!(4.534)));
    let names: Vec<String> = v.describe().unwrap().devices.into_iter().map(|d| d.name).collect();
    assert!(names.contains(&"Vitocal 250A – chauffage".to_string()) && names.contains(&"RadiatorActuator".to_string()), "{names:?}");
}

#[test]
fn orders_go_with_the_words_and_the_limits_of_the_appliance() {
    let v = vicare();
    v.read().unwrap();
    let sent = Rc::new(RefCell::new(vec![]));
    for path in [
        "0/features/heating.circuits.0.operating.modes.active/commands/setMode",
        "0/features/heating.circuits.0.operating.programs.normalHeating/commands/setTemperature",
        "0/features/heating.dhw.operating.modes.active/commands/setMode",
        "0/features/heating.dhw.oneTimeCharge/commands/activate",
        "zigbee-1/features/trv.temperature/commands/setTargetTemperature",
    ] {
        let kept = Rc::clone(&sent);
        testing::respond("POST", &format!("{FEATURES}/devices/{path}"), move |_, body| {
            kept.borrow_mut().push(String::from_utf8_lossy(body).into_owned());
            host::Answer { status: 200, headers: vec![], body: br#"{"data":{"success":true}}"#.to_vec() }
        });
    }
    v.act("GW1/0/circuit/0", "climate.zone", "set", &set(json!({"setpoint": 21.4}))).unwrap();
    v.act("GW1/0/circuit/0", "climate.zone", "set", &set(json!({"on": false}))).unwrap();
    v.act("GW1/0/dhw_mode", "generic.select", "set", &set(json!({"value": "Arrêt"}))).unwrap();
    v.act("GW1/0/dhw_boost", "generic.switch", "set", &set(json!({"on": true}))).unwrap();
    v.act("GW1/zigbee-1/valve", "climate.zone", "set", &set(json!({"on": false}))).unwrap();
    assert_eq!(*sent.borrow(), [r#"{"targetTemperature":21.0}"#, r#"{"mode":"standby"}"#, r#"{"mode":"off"}"#, "{}", r#"{"temperature":8.0}"#]);
    // Told at once, before Viessmann does.
    let s: std::collections::HashMap<_, _> = v.read().unwrap().into_iter().collect();
    assert_eq!((&s["GW1/0/circuit/0"]["on"], &s["GW1/0/dhw_mode"]["value"], &s["GW1/zigbee-1/valve"]["on"]), (&json!(false), &json!("Arrêt"), &json!(false)));
    assert!(v.act("GW1/0/circuit/0", "climate.zone", "set", &set(json!({"mode": "cooling"}))).is_err());
    assert!(v.act("GW2/0/circuit/0", "climate.zone", "set", &set(json!({"on": true}))).is_err(), "not of this account");
}

#[test]
fn the_calls_are_counted_and_stop_when_they_are_used_up() {
    let v = vicare();
    v.read().unwrap();
    let asked = testing::requests().len();
    testing::set_now(T0 + 100);
    v.read().unwrap();
    assert_eq!(testing::requests().len(), asked);
    testing::answer_json(
        "GET",
        &format!("{FEATURES}/features?includeDevicesFeatures=true"),
        &json!({"statusCode": 429, "errorType": "RATE_LIMIT_EXCEEDED", "extendedPayload": {"limitReset": (T0 + 5000) * 1000}}),
    );
    testing::set_now(T0 + 130);
    assert!(!v.read().unwrap().is_empty(), "what was read is still told");
    testing::set_now(T0 + 300);
    v.read().unwrap();
    assert_eq!(testing::requests().len(), asked + 1);
}

#[test]
fn the_link_is_given_with_a_proof_kept_for_the_code() {
    testing::reset();
    testing::set_now(T0);
    testing::account(api::ACCOUNT, &json!({"client_id": "c"}));
    let Err(Error::Invalid(first)) = Account::check() else { panic!() };
    let Err(Error::Invalid(second)) = Account::check() else { panic!() };
    assert_eq!(first, second, "the link stays good while the user is away with it");
    let mut a = host::account(api::ACCOUNT).unwrap();
    assert_eq!(a["resume"], json!(true));
    let verifier = a["verifier"].as_str().unwrap().to_string();
    a["code"] = json!("https://192.0.2.1/breezone?code=xyz&state=");
    testing::account(api::ACCOUNT, &a);
    testing::respond("POST", "https://iam.viessmann-climatesolutions.com/idp/v3/token", move |_, body| {
        let body = String::from_utf8_lossy(body);
        assert!(body.contains(&format!("code_verifier={verifier}&code=xyz")) && !body.contains("secret"), "{body}");
        host::Answer { status: 200, headers: vec![], body: br#"{"access_token":"a1","refresh_token":"r1","expires_in":3600}"#.to_vec() }
    });
    testing::answer_json("GET", &format!("{}/equipment/installations?includeGateways=true", api::API), &json!({"data": []}));
    Account::check().unwrap();
    let kept = host::account(api::ACCOUNT).unwrap();
    assert_eq!((&kept["refresh_token"], &kept["verifier"], &kept["code"]), (&json!("r1"), &Value::Null, &Value::Null));
}
