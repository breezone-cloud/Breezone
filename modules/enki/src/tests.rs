use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn answer(status: u16, v: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

type Sent = Rc<RefCell<Vec<(String, Value)>>>;

/// name, family, capabilities, bounds, readings.
type Thing = (&'static str, &'static str, Value, Value, Value);

fn bench(all: &[Thing]) -> Sent {
    testing::reset();
    testing::set_now(1_767_225_600);
    testing::account("enki", &json!({"email": "a@b.c", "password": "p w"}));
    testing::respond("POST", "/openid-connect/token", |_, body| {
        let good = String::from_utf8_lossy(body).contains("username=a%40b.c&password=p%20w");
        answer(if good { 200 } else { 401 }, &json!({"access_token": "t1", "refresh_token": "r1", "expires_in": 3600}))
    });
    testing::respond("GET", "enki.api.devportal", |_, _| answer(404, &json!({})));
    testing::respond("GET", "/v1/homes", |headers, _| {
        assert!(headers.contains(&("X-Gateway-APIKey", HOMES.1)) && headers.contains(&("Authorization", "Bearer t1")));
        answer(200, &json!({"items": [{"id": "h1"}]}))
    });
    let items: Vec<Value> = all
        .iter()
        .map(|(n, family, ..)| json!({"title": {"label": n}, "isEnabled": true, "metadata": {"nodeId": n, "deviceId": format!("m-{n}"), "deviceType": family}}))
        .collect();
    let board = json!({"sections": [{"items": items}, {"items": items}]});
    testing::respond("GET", "/dashboard/homes/h1", move |_, _| answer(200, &board));
    let sent: Sent = Rc::default();
    for (n, _, can, bounds, said) in all {
        let model = json!({"capabilities": can, "possibleValues": bounds});
        testing::respond("GET", &format!("/devices/m-{n}?"), move |_, _| answer(200, &model));
        for (what, v) in said.as_object().unwrap() {
            let v = if v.get("lastReportedValue").is_some() { v.clone() } else { json!({"lastReportedValue": v}) };
            testing::respond("GET", &format!("/{n}/{what}"), move |headers, _| {
                assert!(headers.contains(&("homeId", "h1")));
                answer(200, &v)
            });
        }
    }
    for what in [
        "change-light-state",
        "change-fan-speed",
        "switch-electrical-power",
        "switch-electrical-power?endpoints=2",
        "change-shutter-position",
        "stop-change-shutter-position",
        "switch-pilot-wire-mode",
        "change-airconditioner-state",
        "change-thermostat-target-temperature",
        "override-commands",
        "/activate",
    ] {
        let log = Rc::clone(&sent);
        testing::respond("POST", what, move |_, body| {
            log.borrow_mut().push((what.into(), serde_json::from_slice(body).unwrap_or(Value::Null)));
            answer(200, &json!({}))
        });
    }
    sent
}

fn act(e: &Enki, reference: &str, of: &str, action: &str, p: Value) -> Result<()> {
    e.act(reference, of, action, p.as_object().unwrap())
}

#[test]
fn lights_fans_and_plugs() {
    let sent = bench(&[
        (
            "bulb",
            "lights",
            json!(["check_light_state", "change_light_state", "change_brightness", "change_color_temperature", "change_hue"]),
            json!({"change_color_temperature": {"values": ["T2700K", "T4000K", "T6500K"]}}),
            json!({"check-light-state": {"lastReportedValue": {"power": "ON", "brightness": 0.5, "colorMode": "hs", "hue": 0.3333, "saturation": 1.0}}}),
        ),
        (
            "fan",
            "ceiling_fans",
            json!(["check_fan_speed", "change_fan_speed", "check_fan_rotation_direction", "check_light_state", "switch_electrical_power", "check_electrical_power"]),
            json!({"change_fan_speed": {"range": {"min": 0, "max": 6}}}),
            json!({"check-fan-speed": 3, "check-fan-rotation-direction": "COUNTERCLOCKWISE", "check-electrical-power": "ON"}),
        ),
        (
            "strip",
            "power_outlets",
            json!(["switch_electrical_power", "check_electrical_power", "check_instant_consumption"]),
            json!({}),
            json!({"check-electrical-power": {"lastReportedValue": "ON", "endpoints": [{"id": 1, "lastReportedValue": "ON"}, {"id": 2, "lastReportedValue": "OFF"}]}, "check-instant-consumption": {"lastReportedValue": 42.5, "unit": "W"}}),
        ),
    ]);
    let e = testing::open::<Enki>(json!({}), None);
    let s = testing::check(&e, MANIFEST);
    assert_eq!((&s["bulb"]["color"], &s["bulb"]["brightness"], &s["bulb"]["mode"]), (&json!("#00ff00"), &json!(50), &json!("color")));
    assert_eq!((&s["fan"]["speed"], &s["fan"]["direction"], &s["fan/power"]["on"]), (&json!(50), &json!("reverse"), &json!(true)));
    assert_eq!((&s["strip/power1"]["on"], &s["strip/power2"]["on"], &s["strip/consumption"]["power"]), (&json!(true), &json!(false), &json!(42.5)));
    act(&e, "bulb", "light", "set", json!({"color_temp": 3900})).unwrap();
    act(&e, "fan", "fan", "set", json!({"speed": 100})).unwrap();
    act(&e, "strip/power2", "switch.relay", "set", json!({"on": true})).unwrap();
    assert!(act(&e, "strip/power7", "switch.relay", "set", json!({"on": true})).is_err());
    assert_eq!(
        *sent.borrow(),
        [
            ("change-light-state".to_string(), json!({"power": "ON", "brightness": 0.5, "colorMode": "ct", "colorTemperature": "T4000K"})),
            ("change-fan-speed".into(), json!({"value": 6})),
            ("switch-electrical-power?endpoints=2".into(), json!({"value": "ON"})),
        ]
    );
    let s = testing::check(&e, MANIFEST);
    assert_eq!((&s["bulb"]["color_temp"], &s["fan"]["speed"], &s["strip/power2"]["on"]), (&json!(4000), &json!(100), &json!(true)));
}

#[test]
fn heating_shutters_and_detectors() {
    let sent = bench(&[
        (
            "wire",
            "heaters_and_pilot_wires",
            json!(["check_pilot_wire_state", "switch_pilot_wire_mode"]),
            json!({"switch_pilot_wire_mode": {"values": ["COMFORT", "ECO", "FROST_PROTECTION", "OFF"]}}),
            json!({"check-pilot-wire-state": "ECO"}),
        ),
        (
            "radiator",
            "heaters_and_pilot_wires",
            json!([
                "check_thermostat_target_temperature",
                "change_thermostat_target_temperature",
                "check_thermostat_running_state",
                "check_current_temperature",
                "check_occupancy"
            ]),
            json!({"change_thermostat_target_temperature": {"range": {"min": 7.0, "max": 28.0, "step": 0.5}}}),
            json!({"check-thermostat-target-temperature": 20.5, "check-thermostat-running-state": "HEAT", "check-current-temperature": 19.2, "check-occupancy": "UNOCCUPIED"}),
        ),
        (
            "air",
            "air_conditioners",
            json!(["check_airconditioner_state", "change_airconditioner_state"]),
            json!({}),
            json!({"check-airconditioner-state": {"lastReportedValue": {"power": "OFF", "operatingMode": "COOL", "targetTemperature": 24, "currentTemperature": 26, "fanSpeed": "AUTO"}}}),
        ),
        (
            "blind",
            "roller_shutters",
            json!(["check_shutter_position", "change_shutter_position", "stop_change_shutter_position"]),
            json!({}),
            json!({"check-shutter-position": 30}),
        ),
        (
            "leak",
            "sensors",
            json!(["check_water_sensor_state", "check_battery_health"]),
            json!({}),
            json!({"check-water-sensor-state": "NO_WATER_DETECTED", "check-battery-health": "LOW"}),
        ),
        ("smoke", "sensors", json!(["check_smoke_alarm_status"]), json!({}), json!({"check-smoke-alarm-status": "ACTIVE"})),
    ]);
    let e = testing::open::<Enki>(json!({}), None);
    let s = testing::check(&e, MANIFEST);
    assert_eq!((&s["wire"]["mode"], &s["wire"]["modes"]), (&json!("eco"), &json!(["comfort", "eco", "frost", "off"])));
    assert_eq!((&s["radiator"]["setpoint"], &s["radiator"]["demand"], &s["radiator/occupancy"]["presence"]), (&json!(20.5), &json!(true), &json!(false)));
    assert_eq!((&s["air"]["on"], &s["air"]["mode"], &s["blind"]["position"]), (&json!(false), &json!("stop"), &json!(30)));
    assert_eq!((&s["leak/leak"]["leak"], &s["leak/leak"]["battery"], &s["smoke/smoke"]["smoke"]), (&json!(false), &json!(30), &json!(true)));
    act(&e, "wire", "climate.heater", "set", json!({"mode": "comfort"})).unwrap();
    act(&e, "radiator", "climate.zone", "set", json!({"on": false})).unwrap();
    act(&e, "air", "climate.zone", "set", json!({"mode": "heating", "setpoint": 21})).unwrap();
    act(&e, "blind", "cover.position", "set", json!({"position": 80})).unwrap();
    act(&e, "blind", "cover.position", "stop", json!({})).unwrap();
    assert!(act(&e, "leak/leak", "sensor.leak", "set", json!({"on": true})).is_err());
    let log = sent.borrow().clone();
    assert_eq!(log[0], ("switch-pilot-wire-mode".to_string(), json!({"value": "COMFORT"})));
    assert_eq!((log[1].0.as_str(), &log[1].1["value"], &log[1].1["endTime"]), ("override-commands", &json!(7.0), &json!("2026-01-02T00:00:00.000Z")));
    assert_eq!(log[2].1, json!({"power": "ON", "operatingMode": "HEAT", "targetTemperature": 21.0, "currentTemperature": 26, "fanSpeed": "AUTO"}));
    assert_eq!((&log[3].1, log[4].0.as_str()), (&json!({"value": 80}), "stop-change-shutter-position"));
    assert_eq!(testing::check(&e, MANIFEST)["radiator"]["on"], json!(false));
    // Back on, it takes the temperature it had.
    act(&e, "radiator", "climate.zone", "set", json!({"on": true})).unwrap();
    assert_eq!(sent.borrow().last().unwrap().1["value"], json!(20.5));
}

#[test]
fn scenarios_and_an_account() {
    let sent = bench(&[("blind", "roller_shutters", json!(["check_shutter_position"]), json!({}), json!({"check-shutter-position": 30}))]);
    testing::respond("GET", "/scenarios?homeId=h1", |_, _| answer(200, &json!({"items": [{"id": "s1", "label": "Bonne nuit", "enabled": true}]})));
    let e = testing::open::<Enki>(json!({}), None);
    let all = e.scenes().unwrap();
    assert_eq!((all[0].id.as_str(), all[0].name.as_str()), ("h1/s1", "Bonne nuit"));
    e.activate_scene("h1/s1").unwrap();
    assert_eq!(sent.borrow()[0].0, "/activate");
    Account::check().unwrap();
    testing::account("enki", &json!({"email": "a@b.c", "password": "wrong"}));
    assert!(format!("{:?}", Account::check().unwrap_err()).contains("refuses the e-mail or the password"));
    // A refusal is said again without insisting, until the account is checked again.
    let refused = || matches!(testing::open::<Enki>(json!({}), None).read(), Err(Error::Invalid(e)) if e.contains("password"));
    assert!(refused());
    let asked = testing::requests().len();
    assert!(refused());
    assert_eq!(testing::requests().len(), asked);
    assert!(Account::check().is_err());
    assert!(testing::requests().len() > asked);
}
