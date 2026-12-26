use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn answer(status: u16, v: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

type Sent = Rc<RefCell<Vec<Value>>>;

fn bench(own: Value, bridged: Option<Value>) -> Sent {
    testing::reset();
    testing::set_now(1_767_225_600);
    testing::account("cozytouch", &json!({"email": "me@example.org", "password": "secret"}));
    testing::respond("POST", "/users/token", |headers, body| {
        assert!(headers.iter().any(|(n, v)| *n == "Authorization" && v.starts_with("Basic ")));
        let good = String::from_utf8_lossy(body).contains("username=GA-PRIVATEPERSON%2Fme%40example.org");
        answer(200, &if good { json!({"access_token": "t1", "token_type": "Bearer", "expires_in": 3600}) } else { json!({"error": "invalid_grant"}) })
    });
    let setup = json!([own]);
    testing::respond("GET", "/setupviewv2", move |_, _| answer(200, &setup));
    let some = bridged.is_some();
    testing::respond("GET", "/accounts/jwt", move |_, _| answer(if some { 200 } else { 404 }, &json!("jwt1")));
    testing::respond("POST", "/enduserAPI/login", |_, body| {
        assert_eq!(body, b"jwt=jwt1");
        let mut a = answer(200, &json!({"success": true}));
        a.headers.push(breezone_module_sdk::Header { name: "Set-Cookie".into(), value: "JSESSIONID=s1; Path=/enduser-mobile-web; Secure".into() });
        a
    });
    let list = bridged.unwrap_or(Value::Null);
    testing::respond("GET", "/enduserAPI/setup/devices", move |headers, _| answer(if headers.contains(&("Cookie", "JSESSIONID=s1")) { 200 } else { 401 }, &list));
    let sent: Sent = Rc::default();
    let log = Rc::clone(&sent);
    testing::respond("POST", "/writecapability", move |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        log.borrow_mut().push(json!([v["deviceId"], v["capabilityId"], v["value"]]));
        answer(201, &json!(77))
    });
    testing::respond("GET", "/executions/77", |_, _| answer(200, &json!({"state": 3})));
    let log = Rc::clone(&sent);
    testing::respond("POST", "/exec/apply", move |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        log.borrow_mut().push(v["actions"][0].clone());
        answer(200, &json!({"execId": "x"}))
    });
    sent
}

fn act(c: &Cozytouch, reference: &str, of: &str, p: Value) -> Result<()> {
    c.act(reference, of, "set", &p.as_object().unwrap().clone())
}

fn held(all: &[(i64, &str)]) -> Value {
    all.iter().map(|(id, v)| json!({"capabilityId": id, "value": v})).collect::<Vec<_>>().into()
}

fn part(url: &str, class: &str, widget: &str, commands: &[&str], states: Value) -> Value {
    let commands: Vec<Value> = commands.iter().map(|c| json!({"commandName": c})).collect();
    let states: Vec<Value> = states.as_object().unwrap().iter().map(|(n, v)| json!({"name": n, "type": 3, "value": v})).collect();
    json!({"deviceURL": url, "label": widget, "uiClass": class, "widget": widget, "available": true, "definition": {"commands": commands}, "states": states})
}

#[test]
fn rooms_and_a_water_heater() {
    let room = held(&[
        (7, "4"),
        (8, "4"),
        (40, "19.0"),
        (117, "18.4"),
        (153, "1"),
        (157, "0"),
        (158, "120"),
        (160, "7.0"),
        (161, "28.0"),
        (177, "26.0"),
        (184, "1"),
        (100022, "409"),
        (100801, "5"),
        (103026, "8"),
    ]);
    let heater = held(&[(7, "0"), (40, "20.0"), (117, "-327.68"), (103026, "16")]);
    let tank = held(&[(87, "3"), (231, "55.0"), (252, "65.0"), (253, "50.0"), (265, "51.6"), (271, "80"), (165, "0"), (59, "123456"), (105011, "13"), (303, "0")]);
    let sent = bench(
        json!({"zones": [{"id": 4, "name": "Salon"}], "devices": [
            {"deviceId": 1, "name": "x", "productId": 63, "zoneId": 4, "capabilities": held(&[(7, "0")])},
            {"deviceId": 2, "name": "x", "productId": 26, "zoneId": 4, "modelId": 1, "capabilities": room},
            {"deviceId": 3, "name": "Bureau", "productId": 41, "capabilities": heater},
            {"deviceId": 5, "name": "Aéromax", "productId": 0, "modelFamily": "Thermodynamic_Water_Heater", "capabilities": tank},
        ]}),
        None,
    );
    let c = testing::open::<Cozytouch>(json!({}), None);
    let s = testing::check(&c, MANIFEST);
    assert_eq!(
        (&s["2"]["mode"], &s["2"]["room_temp"], &s["2"]["setpoint"], &s["2"]["demand"], &s["2/fan"]["value"]),
        (&json!("heating"), &json!(18.4), &json!(19.0), &json!(true), &json!("Auto"))
    );
    assert_eq!((&s["3"]["on"], s["3"].get("room_temp")), (&json!(false), None));
    assert_eq!((&s["5/water-mode"]["value"], &s["5/tank"]["temperature"], &s["5/water-energy"]["energy_in"]), (&json!("Éco+"), &json!(51.6), &json!(123.46)));
    assert!(!s.contains_key("1"));
    // Under its programme, the setpoint is a derogation.
    act(&c, "2", "climate.zone", json!({"setpoint": 21.2})).unwrap();
    act(&c, "3", "climate.zone", json!({"on": true})).unwrap();
    assert!(act(&c, "3", "climate.zone", json!({"mode": "cooling"})).is_err());
    act(&c, "5/water-mode", "generic.select", json!({"value": "Manuel"})).unwrap();
    act(&c, "5/water-target", "generic.number", json!({"value": 80})).unwrap();
    act(&c, "2", "climate.zone", json!({"mode": "cooling", "setpoint": 25})).unwrap();
    assert_eq!(
        *sent.borrow(),
        [
            json!([2, 157, "1"]),
            json!([2, 40, "21.0"]),
            json!([2, 158, "120"]),
            json!([3, 7, "4"]),
            json!([5, 87, "0"]),
            json!([5, 231, "65.0"]),
            json!([2, 7, "3"]),
            json!([2, 177, "25.0"])
        ]
    );
}

#[test]
fn what_the_bridge_has() {
    let sent = bench(
        json!({"zones": [], "devices": []}),
        Some(json!([
            part(
                "io://1-2/9#1",
                "HeatingSystem",
                "AtlanticElectricalHeaterWithAdjustableTemperatureSetpoint",
                &["setOperatingMode", "setTargetTemperature", "setHeatingLevel", "setDerogatedTargetTemperature"],
                json!({"core:OperatingModeState": "internal", "core:TargetTemperatureState": 19, "io:EffectiveTemperatureSetpointState": 17.5, "io:CurrentWorkingRateState": 40})
            ),
            part("io://1-2/9#2", "TemperatureSensor", "TemperatureSensor", &[], json!({"core:TemperatureState": 17.24})),
            part("io://1-2/9#3", "ElectricitySensor", "CumulativeElectricPowerConsumptionSensor", &[], json!({"core:ElectricEnergyConsumptionState": 45678})),
            part("io://1-2/7", "HeatingSystem", "AtlanticElectricalHeater", &["setHeatingLevel"], json!({"io:TargetHeatingLevelState": "comfort-1", "core:OnOffState": "on"})),
            part(
                "io://1-2/8#1",
                "WaterHeatingSystem",
                "DomesticHotWaterProduction",
                &["setDHWMode", "setTargetTemperature", "setCurrentOperatingMode", "setBoostModeDuration"],
                json!({"io:DHWModeState": "manualEcoInactive", "core:TargetTemperatureState": 55, "io:MiddleWaterTemperatureState": 48.3, "core:OperatingModeState": {"relaunch": "off", "absence": "off"}})
            ),
        ])),
    );
    let c = testing::open::<Cozytouch>(json!({}), None);
    let s = testing::check(&c, MANIFEST);
    assert_eq!((&s["io-9-1"]["mode"], &s["io-9-1"]["setpoint"], &s["io-9-1"]["room_temp"], &s["io-9-1"]["demand"]), (&json!("auto"), &json!(17.5), &json!(17.2), &json!(true)));
    assert_eq!(
        (&s["io-7"]["mode"], &s["io-9-1/energy"]["energy_in"], &s["io-8-1/mode"]["value"], &s["io-8-1/boost"]["on"]),
        (&json!("comfort_1"), &json!(45.68), &json!("Manuel"), &json!(false))
    );
    act(&c, "io-9-1", "climate.zone", json!({"setpoint": 20})).unwrap();
    act(&c, "io-9-1", "climate.zone", json!({"mode": "heating", "setpoint": 21})).unwrap();
    act(&c, "io-7", "climate.heater", json!({"mode": "frost"})).unwrap();
    act(&c, "io-8-1/boost", "generic.switch", json!({"on": true})).unwrap();
    let names: Vec<String> = sent.borrow().iter().map(|a| a["commands"].to_string()).collect();
    assert!(names[0].contains("setDerogatedTargetTemperature") && names[0].contains("20.0"), "{names:?}");
    assert!(names[1].contains("basic") && names[1].contains("\"setTargetTemperature\""), "{names:?}");
    assert!(names[2].contains("frostprotection") && names[3].contains("setBoostModeDuration") && names[3].contains("relaunch"), "{names:?}");
}

#[test]
fn a_heat_pump_and_its_zones() {
    let sent = bench(
        json!({"zones": [], "devices": []}),
        Some(json!([
            part("io://1-2/5#1", "HeatingSystem", "AtlanticPassAPCHeatPump", &["setPassAPCOperatingMode"], json!({"io:PassAPCOperatingModeState": "heating"})),
            part(
                "io://1-2/5#2",
                "WaterHeatingSystem",
                "AtlanticPassAPCDHW",
                &["setDHWOnOffState", "setComfortTargetDHWTemperature", "setBoostOnOffState"],
                json!({"core:DHWOnOffState": "on", "core:ComfortTargetDHWTemperatureState": 55, "core:BoostOnOffState": "off"})
            ),
            part(
                "io://1-2/5#3",
                "HeatingSystem",
                "AtlanticPassAPCHeatingZone",
                &["setHeatingOnOffState", "setPassAPCHeatingMode", "setComfortHeatingTargetTemperature"],
                json!({"core:HeatingOnOffState": "on", "io:PassAPCHeatingModeState": "comfort", "core:TargetTemperatureState": 20.5})
            ),
            part("io://1-2/5#4", "TemperatureSensor", "AtlanticPassAPCZoneTemperatureSensor", &[], json!({"core:TemperatureState": 20.1})),
        ])),
    );
    let c = testing::open::<Cozytouch>(json!({}), None);
    let s = testing::check(&c, MANIFEST);
    assert_eq!(
        (&s["io-5-1/mode"]["value"], &s["io-5-3"]["mode"], &s["io-5-3"]["room_temp"], &s["io-5-3/program"]["on"], &s["io-5-2"]["on"]),
        (&json!("Chauffage"), &json!("heating"), &json!(20.1), &json!(false), &json!(true))
    );
    act(&c, "io-5-3", "climate.zone", json!({"setpoint": 21})).unwrap();
    act(&c, "io-5-2/target", "generic.number", json!({"value": 52})).unwrap();
    assert!(act(&c, "io-5-3", "climate.zone", json!({"mode": "cooling"})).is_err());
    act(&c, "io-5-1/mode", "generic.select", json!({"value": "Arrêt"})).unwrap();
    assert!(act(&c, "io-5-3", "climate.zone", json!({"on": true})).is_err());
    let names: Vec<Value> = sent.borrow().iter().map(|a| a["commands"][0]["name"].clone()).collect();
    assert_eq!(names, [json!("setComfortHeatingTargetTemperature"), json!("setComfortTargetDHWTemperature"), json!("setPassAPCOperatingMode")]);
}

#[test]
fn an_account_without_appliance() {
    bench(json!({"zones": [], "devices": []}), None);
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("no device")));
    testing::account("cozytouch", &json!({"email": "other", "password": "x"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("password")));
    // A refusal is said again without insisting, until the account is checked again.
    let refused = || matches!(testing::open::<Cozytouch>(json!({}), None).read(), Err(Error::Invalid(e)) if e.contains("password"));
    assert!(refused());
    let asked = testing::requests().len();
    assert!(refused());
    assert_eq!(testing::requests().len(), asked);
    assert!(Account::check().is_err());
    assert!(testing::requests().len() > asked);
}
