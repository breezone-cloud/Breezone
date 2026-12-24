use super::*;
use breezone_module_sdk::{testing, Header};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_800_000_000;

fn refused<T>(r: Result<T>, with: &Error) {
    assert_eq!(r.err().map(|e| format!("{e:?}")), Some(format!("{with:?}")));
}

fn params(v: Value) -> State {
    v.as_object().cloned().unwrap_or_default().into_iter().collect()
}

fn set(value: Value, values: &[&str]) -> Value {
    json!({"settable": true, "value": value, "values": values})
}

fn target(value: f64, min: f64, max: f64, step: f64) -> Value {
    json!({"settable": true, "value": value, "minValue": min, "maxValue": max, "stepValue": step})
}

fn air() -> Value {
    let fan = |mode: &str, fixed: i64| json!({"fanSpeed": {"currentMode": set(json!(mode), &["quiet", "auto", "fixed"]), "modes": {"fixed": target(fixed as f64, 1.0, 5.0, 1.0)}}});
    let mut heat = fan("fixed", 3);
    heat["fanSpeed"]["modes"]["fixed"] = json!({"settable": true, "value": 3, "minValue": 1, "maxValue": 5, "stepValue": 1});
    let mut cool = fan("auto", 1);
    cool["fanSpeed"]["modes"]["fixed"] = json!({"settable": true, "value": 1, "minValue": 1, "maxValue": 5, "stepValue": 1});
    json!({"id": "gw-1", "deviceModel": "dx23", "isCloudConnectionUp": {"settable": false, "value": true}, "managementPoints": [
        {"embeddedId": "gateway", "managementPointType": "gateway", "name": {"value": "Gateway"}, "serialNumber": {"value": "S1"}},
        {"embeddedId": "climateControl", "managementPointType": "climateControl", "name": {"value": "Salon"}, "onOffMode": set(json!("on"), &["on", "off"]),
            "operationMode": set(json!("heating"), &["auto", "dry", "cooling", "heating", "fanOnly", "humidification"]), "schedule": {"big": 1}, "consumptionData": {"big": 1},
            "temperatureControl": {"value": {"operationModes": {"heating": {"setpoints": {"roomTemperature": target(20.0, 10.0, 30.0, 0.5)}}, "cooling": {"setpoints": {"roomTemperature": target(21.0, 18.0, 32.0, 0.5)}}}}},
            "sensoryData": {"value": {"roomTemperature": {"value": 23}, "roomHumidity": {"value": 45}, "outdoorTemperature": {"value": 4}}},
            "fanControl": {"value": {"operationModes": {"heating": heat, "cooling": cool, "dry": {"fanSpeed": {"currentMode": set(json!("auto"), &["auto"])}}}}}},
        {"embeddedId": "indoorUnit", "managementPointType": "indoorUnit"}]})
}

fn altherma() -> Value {
    json!({"id": "gw-2", "deviceModel": "Altherma", "isCloudConnectionUp": {"value": true}, "managementPoints": [
        {"embeddedId": "climateControlMainZone", "managementPointType": "climateControl", "name": {"value": "Altherma"}, "onOffMode": set(json!("on"), &["on", "off"]),
            "operationMode": set(json!("heating"), &["heating", "cooling", "auto"]),
            "sensoryData": {"value": {"roomTemperature": {"value": 19.4}, "leavingWaterTemperature": {"value": 26}}},
            "temperatureControl": {"value": {"operationModes": {
                "heating": {"setpoints": {"roomTemperature": target(19.0, 18.0, 23.0, 0.5), "leavingWaterOffset": target(0.0, -10.0, 10.0, 1.0)}},
                "cooling": {"setpoints": {"roomTemperature": target(23.0, 23.0, 28.0, 0.5), "leavingWaterTemperature": target(19.0, 18.0, 20.0, 1.0)}}}}}},
        {"embeddedId": "climateControlAdditionalZone", "managementPointType": "climateControl", "name": {"value": "Altherma"}, "operationMode": {"settable": false, "value": "auto", "values": ["auto"]}},
        {"embeddedId": "domesticHotWaterTank", "managementPointType": "domesticHotWaterTank", "name": {"value": ""}, "onOffMode": set(json!("on"), &["on", "off"]), "powerfulMode": set(json!("off"), &["on", "off"]),
            "operationMode": {"settable": false, "value": "heating"}, "sensoryData": {"value": {"tankTemperature": {"value": 48}}},
            "temperatureControl": {"value": {"operationModes": {"heating": {"setpoints": {"domesticHotWaterTemperature": target(48.0, 30.0, 60.0, 1.0)}}}}}}]})
}

type Asked = Rc<RefCell<Vec<(String, Value)>>>;

fn answer(status: u16, headers: &[(&str, &str)], body: &Value) -> host::Answer {
    host::Answer { status, headers: headers.iter().map(|(n, v)| Header { name: (*n).into(), value: (*v).into() }).collect(), body: body.to_string().into_bytes() }
}

fn serve(gateways: Value, asked: &Asked) {
    let log = Rc::clone(asked);
    testing::respond("GET", "/v1/gateway-devices", move |h, _| {
        assert!(h.contains(&("Authorization", "Bearer ACCESS")));
        log.borrow_mut().push(("read".into(), Value::Null));
        answer(200, &[("X-RateLimit-Limit-day", "200"), ("X-RateLimit-Remaining-day", "150")], &gateways)
    });
}

fn account(gateways: Value) -> Asked {
    testing::reset();
    testing::set_now(NOW);
    testing::access_token("ACCESS");
    testing::account("daikin_onecta", &json!({"client_id": "id", "client_secret": "s", "refresh_token": "R"}));
    let asked = Asked::default();
    serve(gateways, &asked);
    for (point, of) in
        [("gw-1/management-points/climateControl", "air"), ("gw-2/management-points/climateControlMainZone", "zone"), ("gw-2/management-points/domesticHotWaterTank", "tank")]
    {
        for name in ["onOffMode", "operationMode", "temperatureControl", "fanControl", "powerfulMode"] {
            let log = Rc::clone(&asked);
            testing::respond("PATCH", &format!("/v1/gateway-devices/{point}/characteristics/{name}"), move |_, b| {
                log.borrow_mut().push((format!("{of}.{name}"), serde_json::from_slice(b).unwrap()));
                host::Answer { status: 204, headers: vec![], body: vec![] }
            });
        }
    }
    asked
}

/// What was asked since the last time.
fn taken(asked: &Asked) -> Vec<(String, Value)> {
    std::mem::take(&mut *asked.borrow_mut())
}

fn sent(name: &str, v: Value) -> (String, Value) {
    (name.into(), v)
}

#[test]
fn an_air_conditioner() {
    let asked = account(json!([air()]));
    let d: Onecta = testing::open(json!({}), None);
    let states = testing::check(&d, MANIFEST);
    let r = "gw-1/climateControl";
    // « quiet », then five speeds: the third is the fourth of six.
    assert_eq!(states[r], params(json!({"on": true, "mode": "heating", "setpoint": 20.0, "room_temp": 23.0, "humidity": 45, "speed": 66, "demand": true})));
    assert_eq!(states["gw-1/climateControl/outdoor"]["temperature"], 4.0);
    assert_eq!(taken(&asked).len(), 1, "described and read at once");
    let order = |v: Value| d.act(r, "climate.zone", "set", &params(v));

    order(json!({"mode": "cooling", "setpoint": 16, "speed": 100})).unwrap();
    assert_eq!(
        taken(&asked),
        [
            sent("air.onOffMode", json!({"value": "on"})),
            sent("air.operationMode", json!({"value": "cooling"})),
            sent("air.temperatureControl", json!({"value": 18.0, "path": "/operationModes/cooling/setpoints/roomTemperature"})),
            sent("air.fanControl", json!({"value": "fixed", "path": "/operationModes/cooling/fanSpeed/currentMode"})),
            sent("air.fanControl", json!({"value": 5, "path": "/operationModes/cooling/fanSpeed/modes/fixed"})),
        ]
    );
    let state = || d.read().unwrap()[0].1.clone();
    assert_eq!((&state()["mode"], &state()["setpoint"], &state()["speed"]), (&json!("cooling"), &json!(18.0), &json!(100)));
    order(json!({"speed": 0})).unwrap();
    order(json!({"speed": 5})).unwrap();
    assert_eq!(taken(&asked).iter().map(|(_, v)| v["value"].clone()).collect::<Vec<_>>(), ["auto", "quiet"]);
    assert_eq!(state()["speed"], 16);
    order(json!({"on": false})).unwrap();
    assert_eq!(taken(&asked), [sent("air.onOffMode", json!({"value": "off"}))]);
    assert_eq!(state()["mode"], "stop");

    // Nothing is sent of an order that cannot be done in full.
    refused(order(json!({"mode": "dry", "setpoint": 20})), &Error::Unsupported(point::NO_SETPOINT.into()));
    assert!(order(json!({"mode": "dry", "speed": 50})).is_err() && order(json!({"mode": "aux_heating"})).is_err() && order(json!({})).is_err());
    assert!(taken(&asked).is_empty());
    assert!(!d.diagnostic().unwrap().to_string().contains("S1"));
}

#[test]
fn a_heat_pump() {
    let asked = account(json!([altherma()]));
    let d: Onecta = testing::open(json!({}), None);
    let states = testing::check(&d, MANIFEST);
    let zone = "gw-2/climateControlMainZone";
    assert_eq!(states[zone]["setpoint"], 19.0);
    assert_eq!(states["gw-2/climateControlMainZone/offset"], params(json!({"value": 0.0, "min": -10.0, "max": 10.0, "step": 1.0, "unit": "°C"})));
    assert!(!states.contains_key("gw-2/climateControlMainZone/water"), "only when cooling");
    assert_eq!((&states["gw-2/domesticHotWaterTank"]["on"], &states["gw-2/domesticHotWaterTank/tank"]["temperature"]), (&json!(true), &json!(48.0)));
    let names: Vec<String> = d.describe().unwrap().devices.into_iter().map(|d| d.name).collect();
    for n in ["Altherma", "Altherma · zone 2", "Altherma · eau chaude", "Altherma · décalage de la loi d'eau"] {
        assert!(names.contains(&n.to_string()), "{n}: {names:?}");
    }
    taken(&asked);

    let act = |r: &str, t: &str, v: Value| d.act(&format!("gw-2/{r}"), t, "set", &params(v));
    act("climateControlMainZone/offset", "generic.number", json!({"value": -2.4})).unwrap();
    act("domesticHotWaterTank/setpoint", "generic.number", json!({"value": 75})).unwrap();
    act("domesticHotWaterTank/boost", "generic.switch", json!({"on": true})).unwrap();
    act("domesticHotWaterTank", "generic.switch", json!({"on": false})).unwrap();
    assert_eq!(
        taken(&asked),
        [
            sent("zone.temperatureControl", json!({"value": -2.0, "path": "/operationModes/heating/setpoints/leavingWaterOffset"})),
            sent("tank.temperatureControl", json!({"value": 60.0, "path": "/operationModes/heating/setpoints/domesticHotWaterTemperature"})),
            sent("tank.powerfulMode", json!({"value": "on"})),
            sent("tank.onOffMode", json!({"value": "off"})),
        ]
    );
    assert!(act("climateControlAdditionalZone", "climate.zone", json!({"on": false})).is_err(), "it has no switch");
    assert!(act("climateControlMainZone/water", "generic.number", json!({"value": 19})).is_err(), "not when heating");
}

#[test]
fn units_left_out() {
    let mut away = air();
    away["isCloudConnectionUp"]["value"] = json!(false);
    let purifier = json!({"id": "gw-3", "isCloudConnectionUp": {"value": true}, "managementPoints": [{"embeddedId": "climateControl", "managementPointType": "climateControl", "onOffMode": set(json!("on"), &["on"])}]});
    account(json!([away, purifier]));
    let d: Onecta = testing::open(json!({}), None);
    assert!(d.describe().unwrap().devices.iter().all(|d| d.reference.starts_with("gw-1/")));
    assert!(d.read().unwrap().is_empty(), "out of reach");
}

#[test]
fn the_readings_keep_requests_for_the_orders() {
    let asked = account(json!([air()]));
    let d: Onecta = testing::open(json!({}), None);
    for minute in 0..24 * 60 {
        testing::set_now(NOW + minute * 60);
        d.read().unwrap();
    }
    assert_eq!(taken(&asked).len(), 120);
    // Started again: what was read is known.
    let d: Onecta = testing::open(json!({}), None);
    assert_eq!(d.read().unwrap().len(), 2);
    assert!(taken(&asked).is_empty());

    // Refused: it waits as long as it is told, with the last state meanwhile.
    let log = Rc::clone(&asked);
    testing::respond("GET", "/v1/gateway-devices", move |_, _| {
        log.borrow_mut().push(("read".into(), Value::Null));
        answer(429, &[("Retry-After", "36000")], &Value::Null)
    });
    let at = NOW + 24 * 3600;
    for minute in 0..300 {
        testing::set_now(at + minute * 60);
        assert_eq!(d.read().unwrap().len(), 2);
    }
    assert_eq!(taken(&asked).len(), 1);
    refused(d.act("gw-1/climateControl", "climate.zone", "set", &params(json!({"on": false}))), &Error::Unreachable(api::SPENT.into()));
    testing::set_now(at + 7 * 3600);
    assert!(d.read().is_err(), "too old to be told");
}

#[test]
fn an_order_cut_short_tells_what_was_done() {
    account(json!([air()]));
    testing::respond("PATCH", "gw-1/management-points/climateControl/characteristics/temperatureControl", |_, _| answer(400, &[], &json!({"message": "READ_ONLY_CHARACTERISTIC"})));
    let d: Onecta = testing::open(json!({}), None);
    refused(
        d.act("gw-1/climateControl", "climate.zone", "set", &params(json!({"mode": "cooling", "setpoint": 25}))),
        &Error::Invalid("Daikin Onecta: READ_ONLY_CHARACTERISTIC".into()),
    );
    let s = d.read().unwrap()[0].1.clone();
    assert_eq!((&s["mode"], &s["setpoint"]), (&json!("cooling"), &json!(21.0)));
}

#[test]
fn nothing_of_another_account_is_reached() {
    let asked = account(json!([air()]));
    let d: Onecta = testing::open(json!({}), None);
    d.read().unwrap();
    testing::account("daikin_onecta", &json!({"client_id": "other", "client_secret": "s", "refresh_token": "R2"}));
    serve(json!([altherma()]), &asked);
    taken(&asked);
    assert!(d.act("gw-1/climateControl", "climate.zone", "set", &params(json!({"on": false}))).is_err());
    assert_eq!(taken(&asked), [sent("read", Value::Null)]);
    assert!(d.read().unwrap().iter().all(|(r, _)| r.starts_with("gw-2/")));
}

#[test]
fn the_account() {
    let asked = account(json!([air()]));
    testing::account("daikin_onecta", &json!({"client_id": " my id ", "client_secret": "se&cret"}));
    let said = format!("{:?}", Account::check().unwrap_err());
    assert!(said.contains("client_id=my%20id&redirect_uri=https%3A%2F%2F192.0.2.1%2Fbreezone&scope=openid%20onecta%3Abasic.integration%20offline_access"), "{said}");
    assert!(taken(&asked).is_empty());

    testing::respond("POST", "/v1/oidc/token", |_, b| {
        let b = String::from_utf8_lossy(b);
        assert!(b.contains("client_id=my%20id&client_secret=se%26cret") && b.contains("redirect_uri=https%3A%2F%2F192.0.2.1%2Fbreezone"), "{b}");
        if b.contains("code=st2.s.OK%3D") {
            answer(200, &[], &json!({"access_token": "ACCESS", "refresh_token": "R1", "expires_in": 3600}))
        } else {
            answer(400, &[], &json!({"error": "invalid_grant"}))
        }
    });
    let with = |code: &str| testing::account("daikin_onecta", &json!({"client_id": "my id", "client_secret": "se&cret", "code": code}));
    with("https://192.0.2.1/breezone?code=old");
    assert!(format!("{:?}", Account::check().unwrap_err()).contains("refuses the code (invalid_grant)"));
    with("https://192.0.2.1/breezone?code=st2.s.OK%3D&state=x");
    Account::check().unwrap();
    let a = host::account("daikin_onecta").unwrap();
    assert!(a["code"].is_null());
    assert_eq!((&a["refresh_token"], &a["expires_at"], &a["shown"]["devices"]), (&json!("R1"), &json!(NOW + 3600), &json!(["Salon"])));
    // Tested again: no new code.
    testing::answer("POST", "/v1/oidc/token", 500, "");
    Account::check().unwrap();
    assert_eq!(api::code_of("https://192.0.2.1/breezone?error=access_denied"), None);
}
