use super::*;
use breezone_module_sdk::{serde_json, testing, Header};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const ID: &str = "fc9ac9ea562b2a82a48708045a7c628e33c0de4b";

fn answer(status: u16, v: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

type Sent = Rc<RefCell<Vec<(String, Value)>>>;

/// `sister`: the account is of Saunier Duval, not of Vaillant.
fn bench(old: bool, system: Value, rooms: Value, sister: bool) -> Sent {
    testing::reset();
    testing::set_now(1_767_225_600);
    testing::account("vaillant", &json!({"email": "me@example.org", "password": "secret"}));
    for realm in ["vaillant-france-b2c", "sdbg-france-b2c"] {
        let good = (realm == "sdbg-france-b2c") == sister;
        testing::respond("GET", &format!("/realms/{realm}/protocol/openid-connect/auth"), move |_, _| {
            let html = format!("<form action=\"https://identity.vaillant-group.com/auth/realms/{realm}/login-actions/authenticate?session_code=a&amp;tab_id=b\">");
            host::Answer { status: 200, headers: vec![Header { name: "Set-Cookie".into(), value: "KC=1; Path=/".into() }], body: html.into_bytes() }
        });
        testing::respond("POST", &format!("/realms/{realm}/login-actions/authenticate?session_code=a&tab_id=b"), move |headers, body| {
            assert!(headers.contains(&("Cookie", "KC=1")));
            assert!(String::from_utf8_lossy(body).contains("altcha=ey"));
            let mut a = answer(if good { 302 } else { 200 }, &Value::Null);
            if good {
                a.headers.push(Header { name: "Location".into(), value: "enduservaillant.page.link://login?state=x&code=c0de".into() });
            }
            a
        });
        testing::respond("POST", &format!("/realms/{realm}/protocol/openid-connect/token"), |_, body| {
            let good = String::from_utf8_lossy(body).contains("code=c0de");
            answer(if good { 200 } else { 400 }, &json!({"access_token": "t1", "refresh_token": "r1", "expires_in": 300}))
        });
    }
    let parameters = json!({"algorithm": "PBKDF2/SHA-256", "cost": 2, "keyLength": 32, "keyPrefix": "0", "nonce": "aabb", "salt": "cc"});
    testing::respond("GET", "/altcha/challenge", move |_, _| answer(200, &json!({"parameters": parameters, "signature": "s"})));
    testing::respond("GET", "/v1/homes", |_, _| answer(200, &json!([{"homeName": "Maison", "systemId": ID}])));
    let base = if old { format!("/vrc700/v1/systems/{ID}") } else { format!("/systems/{ID}/tli") };
    testing::respond("GET", &base, move |_, _| answer(200, &system));
    testing::respond("GET", "/control-identifier", move |_, _| answer(200, &json!({"controlIdentifier": if old { "vrc700" } else { "tli" }})));
    let valves = !rooms.is_null();
    testing::respond("GET", "/capability", move |_, _| answer(200, &json!({"rbrCapable": valves})));
    testing::respond("GET", &format!("/{ID}/rooms"), move |_, _| answer(200, &rooms));
    testing::respond("GET", "/diagnostic-trouble-codes", |_, _| answer(200, &json!([{"codes": [{"code": "3", "title": "Maintenance required"}]}])));
    let sent: Sent = Rc::default();
    for method in ["PATCH", "POST", "PUT", "DELETE"] {
        let log = Rc::clone(&sent);
        testing::respond(method, "/service-connected-control/", move |_, body| {
            log.borrow_mut().push((method.into(), serde_json::from_slice(body).unwrap_or(Value::Null)));
            answer(200, &Value::Null)
        });
    }
    sent
}

fn act(v: &Vaillant, reference: &str, p: Value) -> Result<()> {
    v.act(reference, "x", "set", &p.as_object().unwrap().clone())
}

#[test]
fn a_recent_control_of_saunier_duval() {
    let system = json!({
        "state": {
            "system": {"outdoorTemperature": 12.06, "systemWaterPressure": 1.9, "energyManagerState": "HEATING", "systemOff": false},
            "zones": [{"index": 0, "desiredRoomTemperatureSetpoint": 20.5, "currentRoomTemperature": 19.86, "currentRoomHumidity": 52.0, "currentSpecialFunction": "NONE"}],
            "circuits": [{"index": 0, "circuitState": "HEATING"}],
            "dhw": [{"index": 255, "currentSpecialFunction": "REGULAR", "currentDhwTemperature": 47.0}]
        },
        "properties": {"zones": [{"index": 0, "isActive": true, "associatedCircuitIndex": 0}], "dhw": [{"index": 255, "minSetpoint": 35.0, "maxSetpoint": 60.0}]},
        "configuration": {
            "zones": [{"index": 0, "general": {"name": "Rez-de-chaussée "}, "heating": {"operationModeHeating": "TIME_CONTROLLED", "manualModeSetpointHeating": 22.0}}],
            "dhw": [{"index": 255, "operationModeDhw": "TIME_CONTROLLED", "tappingSetpoint": 52.0}]
        }
    });
    let sent = bench(false, system, Value::Null, true);
    Account::check().unwrap();
    let kept = host::account("vaillant").unwrap();
    assert_eq!((&kept["realm"], &kept["shown"]), (&json!("sdbg-france-b2c"), &json!({"devices": ["Maison"]})));
    let v = testing::open::<Vaillant>(json!({}), None);
    let s = testing::check(&v, MANIFEST);
    let zone = "fc9ac9ea562b/zone0";
    assert_eq!((&s[zone]["mode"], &s[zone]["setpoint"], &s[zone]["room_temp"], &s[zone]["demand"]), (&json!("auto"), &json!(20.5), &json!(19.9), &json!(true)));
    assert_eq!((&s["fc9ac9ea562b/alert"]["text"], &s["fc9ac9ea562b/water255"]["max"]), (&json!("Maintenance required"), &json!(60.0)));
    act(&v, zone, json!({"setpoint": 21})).unwrap();
    act(&v, zone, json!({"setpoint": 21.5})).unwrap();
    act(&v, zone, json!({"mode": "heating", "setpoint": 19})).unwrap();
    act(&v, "fc9ac9ea562b/boost255", json!({"on": true})).unwrap();
    let all = sent.borrow().clone();
    assert_eq!(
        all,
        [
            ("POST".to_string(), json!({"desiredRoomTemperatureSetpoint": 21.0, "duration": 3.0})),
            ("PATCH".into(), json!({"desiredRoomTemperatureSetpoint": 21.5})),
            ("DELETE".into(), Value::Null),
            ("PATCH".into(), json!({"operationMode": "MANUAL"})),
            ("PATCH".into(), json!({"setpoint": 19.0, "type": "HEATING"})),
            ("POST".into(), json!({})),
        ]
    );
    let s = testing::check(&v, MANIFEST);
    assert_eq!((&s[zone]["mode"], &s[zone]["setpoint"], &s["fc9ac9ea562b/boost255"]["on"]), (&json!("heating"), &json!(19.0), &json!(true)));
}

#[test]
fn an_older_control_with_radiator_valves() {
    let system = json!({
        "state": {
            "system": {"outdoorTemperature": 9.25},
            "zones": [{"index": 1, "desiredRoomTemperatureSetpoint": 0.0, "currentSpecialFunction": "NONE"}],
            "circuits": [{"index": 1, "circuitState": "STANDBY"}],
            "domesticHotWater": [{"index": 255, "currentSpecialFunction": "NONE", "currentDomesticHotWaterTemperature": 45.0}]
        },
        "properties": {"zones": [{"index": 1, "isActive": true, "associatedCircuitIndex": 1}]},
        "configuration": {
            "zones": [{"index": 1, "general": {"name": "Salon"}, "heating": {"operationModeHeating": "DAY", "dayTemperatureHeating": 19.5}}],
            "domesticHotWater": [{"index": 255, "operationModeDomesticHotWater": "AUTO", "tappingSetpoint": 47.0}]
        }
    });
    let rooms = json!([{"roomIndex": 3, "roomConfiguration": {"name": "Chambre", "temperatureSetpoint": 17.0, "operationMode": "auto", "currentTemperature": 16.3, "windowState": false, "devices": [{"lowBat": true}]}}]);
    let sent = bench(true, system, rooms, false);
    let v = testing::open::<Vaillant>(json!({}), None);
    let s = testing::check(&v, MANIFEST);
    let k = "fc9ac9ea562b";
    assert_eq!((&s[&format!("{k}/zone1")]["mode"], &s[&format!("{k}/zone1")]["setpoint"]), (&json!("heating"), &json!(19.5)));
    assert_eq!(
        (&s[&format!("{k}/room3")]["demand"], &s[&format!("{k}/battery3")]["code"], &s[&format!("{k}/watermode255")]["value"]),
        (&json!(true), &json!("yes"), &json!("Programme"))
    );
    act(&v, &format!("{k}/zone1"), json!({"setpoint": 20})).unwrap();
    act(&v, &format!("{k}/room3"), json!({"setpoint": 18})).unwrap();
    act(&v, &format!("{k}/watermode255"), json!({"value": "Manuel"})).unwrap();
    assert!(act(&v, &format!("{k}/zone7"), json!({"setpoint": 20})).is_err());
    assert_eq!(
        sent.borrow().iter().map(|(_, b)| b.clone()).collect::<Vec<_>>(),
        [json!({"comfortRoomTemperature": 20.0}), json!({"temperatureSetpoint": 18.0, "duration": 180}), json!({"operationMode": "DAY"})]
    );
}

#[test]
fn the_proof_of_work() {
    testing::reset();
    let parameters = json!({"algorithm": "PBKDF2/SHA-256", "cost": 4096, "keyLength": 32, "keyPrefix": "00", "nonce": "a1b2c3", "salt": "73616c74"});
    let proof = account::solve(&json!({"parameters": parameters, "signature": "s"}), i64::MAX).unwrap();
    // Checked against Python's hashlib.pbkdf2_hmac.
    use base64::Engine;
    let v: Value = serde_json::from_slice(&base64::engine::general_purpose::STANDARD.decode(proof).unwrap()).unwrap();
    assert_eq!((&v["solution"]["counter"], v["solution"]["derivedKey"].as_str().unwrap().get(..16)), (&json!(80), Some("00e0314b505d1af8")));
}

#[test]
fn a_refused_password_is_not_insisted_upon() {
    bench(false, Value::Null, Value::Null, true);
    testing::respond("POST", "/login-actions/authenticate", |_, _| answer(200, &Value::Null));
    let refused = || matches!(testing::open::<Vaillant>(json!({}), None).read(), Err(Error::Invalid(e)) if e.contains("password"));
    assert!(refused());
    let asked = testing::requests().len();
    assert!(refused());
    assert_eq!(testing::requests().len(), asked);
    assert!(Account::check().is_err());
    assert!(testing::requests().len() > asked, "the user connects it again");
}
