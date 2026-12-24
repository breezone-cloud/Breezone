use super::*;
use breezone_module_sdk::{testing, Header};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_800_000_000;
const LOGIN: &str = "https://live-melcloudhome.auth.eu-west-1.amazoncognito.com";

fn refused<T>(r: Result<T>, with: &Error) {
    assert_eq!(r.err().map(|e| format!("{e:?}")), Some(format!("{with:?}")));
}

fn params(v: Value) -> State {
    v.as_object().cloned().unwrap_or_default().into_iter().collect()
}

fn settings(pairs: &[(&str, &str)]) -> Value {
    pairs.iter().map(|(k, v)| json!({"name": k, "value": v})).collect()
}

fn air() -> Value {
    json!({"id": "air-1", "givenDisplayName": "Salon", "isConnected": true,
        "capabilities": {"hasCoolOperationMode": true, "hasHeatOperationMode": true, "hasAutoOperationMode": true, "hasDryOperationMode": false, "hasAutomaticFanSpeed": true,
            "numberOfFanSpeeds": 5, "minTempCoolDry": 16, "maxTempCoolDry": 31, "minTempHeat": 10, "maxTempHeat": 31, "minTempAutomatic": 16, "maxTempAutomatic": 31, "hasHalfDegreeIncrements": true},
        "settings": settings(&[("RoomTemperature", "20"), ("Power", "True"), ("OperationMode", "Heat"), ("ActualFanSpeed", "Off"), ("SetFanSpeed", "Auto"), ("SetTemperature", "21.5")])})
}

fn water(full: bool) -> Value {
    json!({"id": "water-1", "givenDisplayName": "Ecodan",
        "capabilities": {"hasHotWater": full, "hasZone2": full, "minSetTankTemperature": 40, "maxSetTankTemperature": 60},
        "settings": settings(&[("Power", "True"), ("OperationMode", "HeatZones"), ("HasZone2", "None"), ("OperationModeZone1", "HeatRoomTemperature"), ("RoomTemperatureZone1", "20"),
            ("SetTemperatureZone1", "21"), ("OperationModeZone2", "HeatCurve"), ("SetTemperatureZone2", "20"), ("TankWaterTemperature", "48"), ("SetTankWaterTemperature", "50"),
            ("HasCoolingMode", "True"), ("ForcedHotWaterMode", "False"), ("OutdoorTemperature", "12")])})
}

/// An account with these units; the orders it receives.
fn account(airs: Vec<Value>, waters: Vec<Value>) -> Rc<RefCell<Vec<Value>>> {
    testing::reset();
    testing::set_now(NOW);
    testing::access_token("ACCESS");
    testing::account("melcloud_home", &json!({"email": "a@example.com", "refresh_token": "R"}));
    testing::answer_json("GET", "/context", &json!({"buildings": [{"id": "b", "name": "Maison", "airToAirUnits": airs, "airToWaterUnits": waters}], "guestBuildings": []}));
    let sent = Rc::new(RefCell::new(vec![]));
    for (path, unit) in [("/monitor/ataunit/", "air-1"), ("/monitor/atwunit/", "water-1")] {
        let kept = Rc::clone(&sent);
        testing::respond("PUT", &format!("{path}{unit}"), move |h, b| {
            assert!(h.contains(&("Authorization", "Bearer ACCESS")));
            kept.borrow_mut().push(breezone_module_sdk::serde_json::from_slice(b).unwrap());
            host::Answer { status: 200, headers: vec![], body: vec![] }
        });
    }
    sent
}

/// What an order changes, once every other field is seen to be null.
fn changed(sent: &RefCell<Vec<Value>>, fields: usize) -> Value {
    let v = sent.borrow().last().unwrap().as_object().unwrap().clone();
    assert_eq!(v.len(), fields);
    Value::Object(v.into_iter().filter(|(_, v)| !v.is_null()).collect())
}

#[test]
fn an_air_conditioner() {
    let sent = account(vec![air()], vec![]);
    let d: MelcloudHome = testing::open(json!({}), None);
    assert_eq!(testing::check(&d, MANIFEST)["air-1"], params(json!({"on": true, "mode": "heating", "setpoint": 21.5, "room_temp": 20.0, "speed": 0, "demand": true})));
    let set = |v: Value| d.act("air-1", "climate.zone", "set", &params(v));

    set(json!({"mode": "cooling", "setpoint": 12.2, "speed": 50})).unwrap();
    assert_eq!(changed(&sent, 8), json!({"power": true, "operationMode": "Cool", "setTemperature": 16.0, "setFanSpeed": "Three"}));
    // The service still tells the former settings: those sent are told for a minute.
    let state = || d.read().unwrap()[0].1.clone();
    assert_eq!((&state()["mode"], &state()["speed"], &state()["setpoint"]), (&json!("cooling"), &json!(60), &json!(16.0)));
    set(json!({"speed": 0})).unwrap();
    assert_eq!((&state()["mode"], &state()["speed"]), (&json!("cooling"), &json!(0)), "both orders");
    testing::set_now(NOW + 61);
    assert_eq!(state()["mode"], "heating");

    set(json!({"on": false})).unwrap();
    assert_eq!(changed(&sent, 8), json!({"power": false}));
    assert!(matches!(set(json!({"mode": "dry"})), Err(Error::Unsupported(_))), "not on this unit");
    assert!(set(json!({})).is_err());
    assert!(d.act("air-2", "climate.zone", "set", &params(json!({"on": true}))).is_err(), "another account");
}

#[test]
fn units_that_tell_codes_or_are_away() {
    let mut coded = air();
    coded["settings"] = settings(&[("Power", "true"), ("OperationMode", "7"), ("SetFanSpeed", "2")]);
    let mut away = air();
    away["id"] = json!("air-3");
    away["isConnected"] = json!(false);
    account(vec![coded, away], vec![]);
    let d: MelcloudHome = testing::open(json!({}), None);
    assert_eq!(d.describe().unwrap().devices.len(), 2);
    assert_eq!(d.read().unwrap(), [("air-1".to_string(), params(json!({"on": true, "mode": "fan", "speed": 40, "demand": false})))]);
}

#[test]
fn a_heat_pump_with_two_zones_and_a_tank() {
    let sent = account(vec![], vec![water(true)]);
    let d: MelcloudHome = testing::open(json!({}), None);
    let states = testing::check(&d, MANIFEST);
    assert_eq!(states["water-1/zone1"], params(json!({"on": true, "mode": "heating", "setpoint": 21.0, "room_temp": 20.0, "demand": true})));
    assert_eq!(states["water-1/zone2"], params(json!({"on": true, "mode": "heating", "demand": true})), "on a curve");
    assert_eq!(states["water-1/tank-setpoint"], params(json!({"value": 50.0, "min": 40.0, "max": 60.0, "step": 1, "unit": "°C"})));
    assert_eq!((&states["water-1/tank"]["temperature"], &states["water-1/outdoor"]["temperature"]), (&json!(48.0), &json!(12.0)));

    let zone = |z: &str, v: Value| d.act(z, "climate.zone", "set", &params(v));
    zone("water-1/zone1", json!({"setpoint": 35})).unwrap();
    assert_eq!(changed(&sent, 12), json!({"setTemperatureZone1": 30.0}));
    // A zone never stops the hot water; a curve takes no setpoint.
    refused(zone("water-1/zone1", json!({"mode": "stop"})), &Error::Unsupported(unit::WHOLE.into()));
    refused(zone("water-1/zone2", json!({"setpoint": 20})), &Error::Unsupported(unit::FLOW.into()));
    assert_eq!(sent.borrow().len(), 1);
    zone("water-1/zone2", json!({"mode": "cooling", "setpoint": 24})).unwrap();
    assert_eq!(changed(&sent, 12), json!({"power": true, "operationModeZone2": "CoolRoomTemperature", "setTemperatureZone2": 24.0}));

    d.act("water-1/power", "generic.switch", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(changed(&sent, 12), json!({"power": false}));
    d.act("water-1/hot-water-now", "generic.switch", "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(changed(&sent, 12), json!({"forcedHotWaterMode": true}));
    d.act("water-1/tank-setpoint", "generic.number", "set", &params(json!({"value": 51.6}))).unwrap();
    assert_eq!(changed(&sent, 12), json!({"setTankWaterTemperature": 52.0}));
}

#[test]
fn a_heat_pump_that_is_only_one_zone_stops_with_it() {
    let sent = account(vec![], vec![water(false)]);
    let d: MelcloudHome = testing::open(json!({}), None);
    assert_eq!(testing::check(&d, MANIFEST).len(), 2, "the zone and the outside");
    d.act("water-1/zone1", "climate.zone", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(changed(&sent, 12), json!({"power": false}));
}

fn page(status: u16, headers: &[(&str, &str)], body: &str) -> host::Answer {
    host::Answer { status, headers: headers.iter().map(|(n, v)| Header { name: (*n).into(), value: (*v).into() }).collect(), body: body.as_bytes().to_vec() }
}

/// The pages of the sign-in, for the password « bon &é ».
fn pages() {
    account(vec![air()], vec![]);
    let asked: Rc<RefCell<String>> = Rc::default();
    let challenge = Rc::clone(&asked);
    testing::respond("POST", "/connect/par", move |_, b| {
        *challenge.borrow_mut() = signin::query(&format!("?{}", String::from_utf8_lossy(b)), "code_challenge").unwrap();
        page(201, &[], r#"{"request_uri": "urn:ietf:params:oauth:request_uri:1&2"}"#)
    });
    testing::respond("GET", "/connect/authorize?client_id=homemobile&request_uri=urn%3Aietf%3Aparams%3Aoauth%3Arequest_uri%3A1%262", |_, _| {
        page(302, &[("Set-Cookie", "idsrv=1; path=/; secure"), ("Location", "/ExternalLogin/Challenge?scheme=cognito")], "")
    });
    testing::respond("GET", "/ExternalLogin/Challenge", |h, _| {
        assert!(h.contains(&("Cookie", "idsrv=1")));
        page(302, &[("location", &format!("{LOGIN}/login?client_id=c&state=s"))], "")
    });
    let form = r#"<p>x</p><form name="f" action="/login?client_id=c&amp;state=s" method="post"><input type="hidden" name="_csrf" value="tok&#39;en"/>
        <input name="username" type="text"/><input name="password" type="password"></form><form action="/other"><input name="password"></form>"#;
    testing::respond("GET", "amazoncognito.com/login", move |h, _| {
        assert!(!h.iter().any(|(k, v)| *k == "Cookie" && v.contains("idsrv")), "the cookies of a site stay there");
        page(200, &[("set-cookie", "XSRF-TOKEN=x; Path=/"), ("set-cookie", "csrf-state=y")], form)
    });
    testing::respond("POST", "amazoncognito.com/login?client_id=c&state=s", |h, b| {
        assert!(h.contains(&("Cookie", "XSRF-TOKEN=x; csrf-state=y")));
        let b = String::from_utf8_lossy(b);
        assert!(b.contains("_csrf=tok%27en") && b.contains("username=a%40example.com"), "{b}");
        if b.contains("password=bon%20%26%C3%A9") {
            page(302, &[("location", "https://auth.melcloudhome.com/signin-oidc?code=x")], "")
        } else {
            page(302, &[("location", "/login?client_id=c&state=s&error=1")], "")
        }
    });
    testing::respond("GET", "/signin-oidc", |_, _| page(302, &[("location", "/Redirect?RedirectUri=%2Fconnect%2Fauthorize%2Fcallback%3Fa%3D1")], ""));
    testing::respond("GET", "/Redirect?", |_, _| page(200, &[], "<html>one moment</html>"));
    testing::respond("GET", "auth.melcloudhome.com/connect/authorize/callback?a=1", |_, _| page(302, &[("location", "melcloudhome://?code=THE%2BCODE&state=s")], ""));
    testing::respond("POST", "/connect/token", move |_, b| {
        let b = format!("?{}", String::from_utf8_lossy(b));
        assert_eq!(signin::query(&b, "code").as_deref(), Some("THE+CODE"));
        assert_eq!(signin::challenge(&signin::query(&b, "code_verifier").unwrap()), *asked.borrow());
        page(200, &[], r#"{"access_token": "A1", "refresh_token": "R1", "expires_in": 3600}"#)
    });
}

#[test]
fn the_account_signs_in_and_forgets_the_password() {
    pages();
    testing::account("melcloud_home", &json!({"email": " a@example.com", "password": "bon &é"}));
    Account::check().unwrap();
    let a = host::account("melcloud_home").unwrap();
    assert!(a["password"].is_null() && !a.to_string().contains("bon"));
    assert_eq!((&a["client_id"], &a["refresh_token"], &a["expires_at"], &a["shown"]["devices"]), (&json!("homemobile"), &json!("R1"), &json!(NOW + 3600), &json!(["Salon"])));
    // Tested again: the access kept is enough.
    testing::answer("POST", "/connect/par", 500, "");
    Account::check().unwrap();

    testing::account("melcloud_home", &json!({"email": "a@example.com"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(_))));
}

#[test]
fn a_wrong_password_and_a_service_that_is_down_are_told_apart() {
    pages();
    testing::account("melcloud_home", &json!({"email": "a@example.com", "password": "faux"}));
    refused(Account::check(), &Error::Invalid(signin::WRONG.into()));
    testing::respond("GET", "amazoncognito.com/login", |_, _| page(200, &[], "<h1>Maintenance</h1>"));
    assert!(matches!(Account::check(), Err(Error::Unreachable(_))));
    testing::respond("POST", "/connect/par", |_, _| page(503, &[], ""));
    assert!(matches!(Account::check(), Err(Error::Unreachable(_))));
}

#[test]
fn nothing_of_another_account_is_reached() {
    account(vec![air()], vec![]);
    let d: MelcloudHome = testing::open(json!({}), None);
    d.act("air-1", "climate.zone", "set", &params(json!({"on": false}))).unwrap();
    let sent = account(vec![], vec![water(false)]);
    assert!(d.read().unwrap().iter().all(|(r, _)| r.starts_with("water-1/")));
    assert!(d.act("air-1", "climate.zone", "set", &params(json!({"on": true}))).is_err());
    assert!(sent.borrow().is_empty());
    testing::reset();
    assert!(matches!(d.read(), Err(Error::Invalid(_))), "no account");
}

#[test]
fn links() {
    let at = "https://a.example/x/y?z=1/2";
    for (link, to) in [
        ("https://b.example/c", "https://b.example/c"),
        ("//b.example/c", "https://b.example/c"),
        ("/c?u=https://d", "https://a.example/c?u=https://d"),
        ("c", "https://a.example/x/c"),
        ("?q", "https://a.example/x/y?q"),
        ("", "https://a.example/x/y"),
        ("melcloudhome://?code=1", "melcloudhome://?code=1"),
    ] {
        assert_eq!(signin::join(at, link), to, "{link}");
    }
    assert_eq!(signin::join("https://a.example", "c"), "https://a.example/c");
}

#[test]
fn an_access_that_ended_is_renewed_once() {
    account(vec![air()], vec![]);
    let tries = Rc::new(RefCell::new(0));
    let count = Rc::clone(&tries);
    testing::respond("GET", "/context", move |_, _| {
        *count.borrow_mut() += 1;
        page(401, &[], "")
    });
    let d: MelcloudHome = testing::open(json!({}), None);
    refused(d.read(), &Error::Invalid(REFUSED.into()));
    assert_eq!(*tries.borrow(), 2);
    assert_eq!(host::account("melcloud_home").unwrap()["expires_at"], 0);
}
