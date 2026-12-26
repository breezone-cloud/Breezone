#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{serde_json, testing, Header};
use rsa::traits::PublicKeyParts;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const VIN: &str = "KNAAAAAAAAA000001";

fn reply(status: u16, v: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

fn header(name: &str, value: &str) -> Header {
    Header { name: name.into(), value: value.into() }
}

/// The sign-in: cookies, key, password sealed, code, tokens, access.
fn cloud(brand: &'static str) {
    use base64::prelude::{Engine, BASE64_URL_SAFE_NO_PAD};
    testing::reset();
    testing::set_now(1_000);
    testing::account("hyundai_kia", &json!({"brand": brand, "email": "emma@example.com", "password": "p@ss word", "pin": "1234"}));
    let private = rsa::RsaPrivateKey::new(&mut account::Rng, 1024).unwrap();
    let b64 = |n: &rsa::BigUint| BASE64_URL_SAFE_NO_PAD.encode(n.to_bytes_be());
    let key = json!({"retValue": {"kid": "k1", "n": b64(private.n()), "e": b64(private.e())}});
    testing::answer_json("POST", "/api/v1/spa/notifications/register", &json!({"retCode": "S", "resMsg": {"deviceId": "device-1"}}));
    testing::respond("GET", "/auth/api/v2/user/oauth2/authorize?", |_, _| host::Answer {
        status: 302,
        headers: vec![header("Location", "/auth/form"), header("set-cookie", "sid=s1; Path=/")],
        body: vec![],
    });
    testing::respond("GET", "/auth/form", |headers, _| {
        assert!(headers.contains(&("Cookie", "sid=s1")));
        reply(200, &json!({}))
    });
    testing::answer_json("GET", "/auth/api/v1/accounts/certs", &key);
    testing::respond("POST", "/auth/account/signin", move |_, body| {
        let body = String::from_utf8_lossy(body).to_string();
        let sealed = body.split("&password=").nth(1).unwrap().split('&').next().unwrap();
        let sealed: Vec<u8> = (0..sealed.len() / 2).map(|i| u8::from_str_radix(&sealed[2 * i..2 * i + 2], 16).unwrap()).collect();
        let good = private.decrypt(rsa::Pkcs1v15Encrypt, &sealed).unwrap() == b"p@ss word" && body.contains("username=emma%40example.com");
        let to = if good { "https://oneapp.kia.com/redirect?code=c1&state=ccsp" } else { "/auth/api/v2/user/oauth2/authorize?error=x" };
        host::Answer { status: 302, headers: vec![header("location", to)], body: vec![] }
    });
    let tokens = |n: &str| json!({"accessToken": format!("cci-{n}"), "refreshToken": "r", "nonCcsToken": "n", "exchangeableAccessToken": "x"});
    testing::answer_json("POST", "/auth/v1/token?code=c1", &tokens("1"));
    let t = tokens("2");
    testing::respond("POST", "/auth/v2/token-refresh", move |headers, _| {
        assert!(headers.iter().any(|(k, v)| *k == "X-Fingerprint" && v.len() == 64));
        reply(200, &t)
    });
    testing::respond("POST", "/auth/v1/token-exchange?serviceType=CCS", |headers, _| {
        let access = if headers.contains(&("authorization", "Bearer cci-1")) { "ccs-1" } else { "ccs-2" };
        reply(200, &json!({"accessToken": access, "expiresTime": 86400}))
    });
}

type Told = Rc<RefCell<Vec<(String, Value)>>>;

fn cars(recent: bool, state: Value) -> Told {
    testing::answer_json(
        "GET",
        "/api/v1/spa/vehicles",
        &json!({"retCode": "S", "resMsg": {"vehicles": [{"vehicleId": "car-1", "vin": VIN, "vehicleName": "EV6", "ccuCCS2ProtocolSupport": i32::from(recent)}]}}),
    );
    let path = if recent { "/car-1/ccs2/carstatus/latest" } else { "/car-1/status/latest" };
    let msg = if recent { json!({"state": {"Vehicle": state}}) } else { json!({"vehicleStatusInfo": state}) };
    testing::answer_json("GET", path, &json!({"retCode": "S", "resMsg": msg}));
    testing::respond("PUT", "/api/v1/user/pin?token=", |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        if v["pin"] == "1234" {
            reply(200, &json!({"controlToken": "ct", "expiresTime": 600}))
        } else {
            reply(400, &json!({"errCode": "4003"}))
        }
    });
    let told: Told = Rc::default();
    for path in ["/control/", "/charge/target"] {
        let t = Rc::clone(&told);
        testing::respond("POST", path, move |_, body| {
            let url = testing::requests().last().cloned().unwrap_or_default();
            t.borrow_mut().push((url, serde_json::from_slice(body).unwrap()));
            reply(200, &json!({"retCode": "S", "msgId": "m1"}))
        });
    }
    told
}

fn params(k: &str, v: Value) -> State {
    [(k.to_string(), v)].into_iter().collect()
}

#[test]
fn the_sign_in_is_signed_as_the_app_does() {
    let identity = "com.kia.oneapp.euKiaEU1.4.0android";
    assert_eq!(account::fingerprint(identity, brand::of("kia").sign, "14", "1700000000123", ""), "0a3ceccc83823ec0d2c5d39a15dbf722c813e6da48800a0156a7a8459db63337");
    let identity = "com.hyundai.oneapp.euHyundaiEU1.4.0android";
    assert_eq!(account::fingerprint(identity, brand::of("hyundai").sign, "14", "1792000084084", ""), "df04e3dadd52288ce5b280b368af261272556b5360adbc90a817a167526e2946");
    assert_eq!(status::code(21.0), "0EH");
}

#[test]
fn an_older_car_is_read_and_commanded() {
    cloud("kia");
    let state = json!({
        "vehicleStatus": {
            "airCtrlOn": false, "doorLock": true, "trunkOpen": false, "hoodOpen": false,
            "doorOpen": {"frontLeft": 0, "frontRight": 1, "backLeft": 0, "backRight": 0},
            "evStatus": {
                "batteryCharge": true, "batteryStatus": 71, "batteryPlugin": 2,
                "remainTime2": {"atc": {"value": 95, "unit": 1}},
                "drvDistance": [{"rangeByFuel": {"evModeRange": {"value": 200, "unit": 3}, "totalAvailableRange": {"value": 200, "unit": 3}}}],
                "reservChargeInfos": {"targetSOClist": [{"targetSOClevel": 90, "plugType": 0}, {"targetSOClevel": 80, "plugType": 1}]}
            }
        },
        "odometer": {"value": 12345.6, "unit": 1}
    });
    let told = cars(false, state);
    let h: HyundaiKia = testing::open(json!({}), None);
    let states = testing::check(&h, MANIFEST);
    let at = |p: &str| states[&format!("{VIN}/{p}")].clone();
    assert_eq!((&states[VIN]["soc"], &states[VIN]["status"]), (&json!(71), &json!("charging")));
    assert_eq!((&at("range")["value"], &at("limit")["value"], &at("remaining")["value"]), (&json!(322.0), &json!(80.0), &json!(95.0)));
    assert_eq!((&at("lock")["locked"], &at("doors")["code"], &at("mileage")["value"]), (&json!(true), &json!("yes"), &json!(12346.0)));
    h.act(&format!("{VIN}/lock"), "lock", "set", &params("locked", json!(false))).unwrap();
    h.act(&format!("{VIN}/climate"), "generic.switch", "set", &params("on", json!(true))).unwrap();
    h.act(&format!("{VIN}/limit"), "generic.number", "set", &params("value", json!(70))).unwrap();
    let told = told.borrow();
    assert_eq!(told[0].1, json!({"action": "open", "deviceId": "device-1"}));
    assert_eq!((&told[1].1["tempCode"], &told[1].1["options"]["igniOnDuration"]), (&json!("0EH"), &json!(10)));
    assert_eq!(told[2].1["targetSOClist"], json!([{"plugType": 0, "targetSOClevel": 90.0}, {"plugType": 1, "targetSOClevel": 70.0}]));
    assert!(h.act("OTHER/lock", "lock", "set", &params("locked", json!(false))).is_err());
}

fn recent() -> Value {
    let door = json!({"Lock": 0, "Open": 0});
    json!({
        "Green": {
            "BatteryManagement": {"BatteryRemain": {"Ratio": 55.5}},
            "ChargingInformation": {"Charging": {"RemainTime": 0}, "ConnectorFastening": {"State": 1}, "TargetSoC": {"Standard": 80, "Quick": 100}}
        },
        "Drivetrain": {"FuelSystem": {"DTE": {"Total": 260, "Unit": 1}}, "Odometer": 9000.2},
        "Cabin": {
            "Door": {"Row1": {"Driver": door, "Passenger": door}, "Row2": {"Left": door, "Right": door}},
            "HVAC": {"Row1": {"Driver": {"Blower": {"SpeedLevel": 0}}}, "OutsideTemperature": {"Value": "12.5", "Unit": 0}}
        }
    })
}

#[test]
fn a_recent_car_is_commanded_with_the_pin() {
    cloud("hyundai");
    let told = cars(true, recent());
    let h: HyundaiKia = testing::open(json!({}), None);
    let states = testing::check(&h, MANIFEST);
    let at = |p: &str| states[&format!("{VIN}/{p}")].clone();
    assert_eq!((&states[VIN]["soc"], &states[VIN]["status"]), (&json!(56), &json!("idle")));
    assert_eq!((&at("lock")["locked"], &at("plugged")["code"], &at("outside")["value"]), (&json!(true), &json!("yes"), &json!(12.5)));
    assert!(!states.contains_key(&format!("{VIN}/fuel_range")));
    h.act(&format!("{VIN}/charge"), "generic.switch", "set", &params("on", json!(true))).unwrap();
    assert!(told.borrow()[0].0.contains("/api/v2/spa/vehicles/car-1/ccs2/control/charge"));
    assert_eq!(told.borrow()[0].1, json!({"command": "start"}));
    // Without the PIN, it says what is missing.
    host::account_update(&json!({"pin": null})).unwrap();
    testing::set_now(5_000);
    let e = h.act(&format!("{VIN}/charge"), "generic.switch", "set", &params("on", json!(false))).unwrap_err();
    assert!(e.to_string().contains("PIN"), "{e}");
}

#[test]
fn an_access_that_ends_is_renewed_without_the_password() {
    cloud("kia");
    cars(true, recent());
    Account::check().unwrap();
    let kept = host::account("hyundai_kia").unwrap();
    assert_eq!((&kept["session"]["access"], &kept["shown"]["devices"][0]), (&json!("Bearer ccs-1"), &json!("Kia EV6")));
    testing::set_now(90_000);
    let h: HyundaiKia = testing::open(json!({}), None);
    h.describe().unwrap();
    assert_eq!(host::account("hyundai_kia").unwrap()["session"]["access"], "Bearer ccs-2");
    assert_eq!(testing::requests().iter().filter(|u| u.contains("/signin")).count(), 1);
}

#[test]
fn a_wrong_password_is_told() {
    cloud("kia");
    host::account_update(&json!({"password": "wrong"})).unwrap();
    assert!(Account::check().unwrap_err().to_string().contains("refuses the e-mail or the password"));
}

#[test]
fn a_refusal_is_not_insisted_upon() {
    cloud("kia");
    cars(true, recent());
    host::account_update(&json!({"password": "wrong"})).unwrap();
    let refused = || matches!(testing::open::<HyundaiKia>(json!({}), None).read(), Err(Error::Invalid(e)) if e.contains("password"));
    assert!(refused());
    let asked = testing::requests().len();
    assert!(refused());
    assert_eq!(testing::requests().len(), asked);
    host::account_update(&json!({"password": "p@ss word"})).unwrap();
    Account::check().unwrap();
    testing::open::<HyundaiKia>(json!({}), None).read().unwrap();
}
