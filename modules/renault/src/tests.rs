#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const VIN: &str = "VF1AAAAA555777999";

fn reply(status: u16, v: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

fn field(body: &[u8], key: &str) -> String {
    String::from_utf8_lossy(body).split('&').find_map(|p| p.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

/// The sign-in, with or without a code asked to an unknown device.
fn gigya(with_code: bool) {
    testing::reset();
    testing::set_now(1_000);
    testing::account("renault", &json!({"email": "emma@example.com", "password": "a&b"}));
    testing::respond("POST", "gigya.com/accounts.login", move |headers, body| {
        assert_eq!((field(body, "loginID").as_str(), field(body, "password").as_str()), ("emma%40example.com", "a%26b"));
        let known = headers.iter().any(|(k, v)| *k == "Cookie" && *v == "gmid=g1; ucid=u1") && testing::requests().iter().any(|r| r.contains("finalizeTFA"));
        if with_code && !known {
            return reply(200, &json!({"errorCode": 403_101, "regToken": "reg-1"}));
        }
        reply(200, &json!({"errorCode": 0, "sessionInfo": {"cookieValue": "login-1"}}))
    });
    testing::answer_json("POST", "gigya.com/accounts.getAccountInfo", &json!({"errorCode": 0, "data": {"personId": "person-1"}}));
    testing::respond("POST", "gigya.com/accounts.getJWT", |_, body| {
        if field(body, "login_token") == "old" {
            return reply(200, &json!({"errorCode": 403_005}));
        }
        reply(200, &json!({"errorCode": 0, "id_token": "jwt-1"}))
    });
    testing::respond("GET", "gigya.com/accounts.webSdkBootstrap", |_, _| host::Answer {
        status: 200,
        headers: ["gmid=g1; Path=/; Secure", "ucid=u1; Path=/", "other=1"].iter().map(|c| breezone_module_sdk::Header { name: "set-cookie".into(), value: (*c).into() }).collect(),
        body: b"{}".to_vec(),
    });
    testing::answer_json("POST", "gigya.com/accounts.tfa.initTFA", &json!({"errorCode": 0, "gigyaAssertion": "as-1"}));
    testing::answer_json("POST", "gigya.com/accounts.tfa.email.getEmails", &json!({"errorCode": 0, "emails": [{"id": "mail-1"}]}));
    testing::answer_json("POST", "gigya.com/accounts.tfa.email.sendVerificationCode", &json!({"errorCode": 0, "phvToken": "phv-1"}));
    testing::respond("POST", "gigya.com/accounts.tfa.email.completeVerification", |_, body| {
        if field(body, "code") != "123456" {
            return reply(200, &json!({"errorCode": 400_006}));
        }
        assert_eq!((field(body, "phvToken").as_str(), field(body, "gigyaAssertion").as_str()), ("phv-1", "as-1"));
        reply(200, &json!({"errorCode": 0, "providerAssertion": "prov-1"}))
    });
    testing::answer_json("POST", "gigya.com/accounts.tfa.finalizeTFA", &json!({"errorCode": 0}));
}

type Told = Rc<RefCell<Vec<(String, Value)>>>;

/// The cars: their model, and what each endpoint answers.
fn cars(code: &str, brand: &str, label: &str, endpoints: Vec<(&'static str, Value)>) -> Told {
    testing::respond("GET", "wrd-aws.com/commerce/v1/persons/person-1?country=FR", |headers, _| {
        assert!(headers.contains(&("x-gigya-id_token", "jwt-1")));
        reply(200, &json!({"accounts": [{"accountId": "acc-1", "accountType": "MYRENAULT", "accountStatus": "ACTIVE"}, {"accountId": "acc-2", "accountType": "SFDC"}]}))
    });
    let link = json!({"vin": VIN, "status": "ACTIVE", "brand": brand, "vehicleDetails": {"brand": {"label": brand}, "model": {"code": code, "label": label}}});
    testing::answer_json("GET", "commerce/v1/accounts/acc-1/vehicles?country=FR", &json!({"vehicleLinks": [link]}));
    let missing = json!({"errors": [{"errorCode": "err.func.wired.notFound"}]});
    for e in ["battery-status", "cockpit", "hvac-status", "lock-status"] {
        let v = endpoints.iter().find(|(k, _)| *k == e).map(|(_, v)| json!({"data": {"attributes": v}}));
        let missing = missing.clone();
        testing::respond("GET", &format!("{VIN}/{e}"), move |_, _| v.as_ref().map_or_else(|| reply(404, &missing), |v| reply(200, v)));
    }
    let told: Told = Rc::default();
    let t = Rc::clone(&told);
    testing::respond("POST", "wrd-aws.com/commerce/v1/accounts/acc-1/kamereon", move |_, body| {
        let sent = testing::requests().last().cloned().unwrap_or_default();
        t.borrow_mut().push((sent, serde_json::from_slice(body).unwrap()));
        reply(200, &json!({"data": {}}))
    });
    told
}

fn params(k: &str, v: Value) -> State {
    [(k.to_string(), v)].into_iter().collect()
}

#[test]
fn an_electric_car_tells_its_charge_and_takes_commands() {
    gigya(false);
    let told = cars(
        "X102VE",
        "RENAULT",
        "ZOE",
        vec![
            (
                "battery-status",
                json!({"batteryLevel": 60, "batteryAutonomy": 141, "plugStatus": 1, "chargingStatus": 1.0, "chargingRemainingTime": 145, "chargingInstantaneousPower": 7.2}),
            ),
            ("cockpit", json!({"totalMileage": 49114.27})),
            ("hvac-status", json!({"externalTemperature": 8.0, "hvacStatus": "off"})),
        ],
    );
    let r: Renault = testing::open(json!({}), None);
    let states = testing::check(&r, MANIFEST);
    assert_eq!((&states[VIN]["soc"], &states[VIN]["status"]), (&json!(60), &json!("charging")));
    let at = |p: &str| states[&format!("{VIN}/{p}")].clone();
    assert_eq!(at("power")["power"], 7200.0);
    assert_eq!(at("range")["value"], 141.0);
    assert_eq!(at("plugged")["code"], "yes");
    assert_eq!(at("temperature")["value"], 21.0);
    // The temperature is kept for the start; the state follows at once, without another call.
    r.act(&format!("{VIN}/temperature"), "generic.number", "set", &params("value", json!(19))).unwrap();
    r.act(&format!("{VIN}/climate"), "generic.switch", "set", &params("on", json!(true))).unwrap();
    r.act(&format!("{VIN}/charge"), "generic.switch", "set", &params("on", json!(false))).unwrap();
    let told = told.borrow();
    assert_eq!(told[0].1, json!({"data": {"type": "HvacStart", "attributes": {"action": "start", "targetTemperature": 19.0}}}));
    assert!(told[1].0.contains("/kcm/v1/vehicles/"), "{}", told[1].0);
    assert_eq!(told[1].1["data"]["attributes"]["action"], "pause");
    let before = testing::requests().len();
    let after: std::collections::HashMap<_, _> = r.read().unwrap().into_iter().collect();
    assert_eq!((&after[&format!("{VIN}/climate")]["on"], &after[&format!("{VIN}/charge")]["on"]), (&json!(true), &json!(false)));
    assert_eq!(testing::requests().len(), before);
    // Another car than those of the account is not driven.
    assert!(r.act("VF1OTHER/climate", "generic.switch", "set", &params("on", json!(true))).is_err());
}

#[test]
fn a_recent_model_charges_by_its_programs_and_sets_its_limit() {
    gigya(false);
    let told = cars("R5E1VE", "RENAULT", "RENAULT 5", vec![("battery-status", json!({"batteryLevel": 49, "plugStatus": 0, "chargingStatus": 0.0}))]);
    testing::answer_json("GET", &format!("{VIN}/ev/soc-levels"), &json!({"socMin": 15, "socTarget": 80}));
    testing::answer_json("GET", &format!("{VIN}/ev/settings"), &json!({"chargeModeRq": "SCHEDULED", "programs": [{"programId": 1, "programActivationStatus": true}]}));
    let r: Renault = testing::open(json!({}), None);
    let states = testing::check(&r, MANIFEST);
    assert_eq!(states[&format!("{VIN}/limit")]["value"], 80.0);
    assert!(!states.contains_key(&format!("{VIN}/charge")), "this model does not stop its charge");
    r.act(&format!("{VIN}/limit"), "generic.number", "set", &params("value", json!(90))).unwrap();
    r.act(&format!("{VIN}/start_charge"), "generic.button", "press", &State::new()).unwrap();
    let told = told.borrow();
    assert_eq!(told[0].1, json!({"socMin": 15.0, "socTarget": 90.0}));
    assert_eq!(told[1].1["programs"][0]["programActivationStatus"], false);
}

#[test]
fn a_thermal_car_only_tells_what_it_has() {
    gigya(false);
    cars(
        "XJB2SU",
        "DACIA",
        "CAPTUR",
        vec![
            ("cockpit", json!({"fuelAutonomy": 350.0, "totalMileage": 5566.78})),
            ("lock-status", json!({"lockStatus": "locked", "doorStatusDriver": "open", "hatchStatus": "closed"})),
        ],
    );
    let r: Renault = testing::open(json!({}), None);
    let states = testing::check(&r, MANIFEST);
    assert_eq!(states[VIN]["value"], 5567.0);
    assert_eq!((&states[&format!("{VIN}/locked")]["code"], &states[&format!("{VIN}/doors")]["code"]), (&json!("yes"), &json!("yes")));
    // What it does not tell is not asked again.
    let before = testing::requests().len();
    testing::set_now(2_000);
    r.read().unwrap();
    assert_eq!(testing::requests()[before..].iter().filter(|u| u.contains(VIN)).count(), 2);
}

#[test]
fn a_code_is_asked_then_given() {
    gigya(true);
    cars("X102VE", "RENAULT", "ZOE", vec![]);
    let said = |r: Result<()>| r.unwrap_err().to_string();
    assert!(said(Account::check()).contains("has sent a code"));
    let kept = host::account("renault").unwrap();
    assert_eq!((&kept["resume"], &kept["waiting"]["phv"]), (&json!(true), &json!("phv-1")));
    host::account_update(&json!({"code": "000000"})).unwrap();
    assert!(said(Account::check()).contains("refuses this code"));
    host::account_update(&json!({"code": "123456"})).unwrap();
    Account::check().unwrap();
    let kept = host::account("renault").unwrap();
    assert_eq!((&kept["login_token"], &kept["shown"]["devices"][0]), (&json!("login-1"), &json!("Renault ZOE")));
}

#[test]
fn a_session_ended_by_renault_is_opened_again() {
    gigya(false);
    cars("X102VE", "RENAULT", "ZOE", vec![("cockpit", json!({"totalMileage": 1.0}))]);
    host::account_update(&json!({"login_token": "old", "person": "person-1"})).unwrap();
    let r: Renault = testing::open(json!({}), None);
    r.describe().unwrap();
    assert_eq!(host::account("renault").unwrap()["login_token"], "login-1");
}

#[test]
fn a_refusal_is_not_insisted_upon() {
    gigya(true);
    cars("X102VE", "RENAULT", "ZOE", vec![("cockpit", json!({"totalMileage": 1.0}))]);
    let said = |what: &str| matches!(testing::open::<Renault>(json!({}), None).read(), Err(Error::Invalid(e)) if e.contains(what));
    // A code is wanted, and nobody is there to type it.
    host::account_update(&json!({"login_token": "old", "person": "person-1"})).unwrap();
    assert!(said("new code"));
    let logins = || testing::requests().iter().filter(|r| r.contains("accounts.login")).count();
    assert!(said("new code"));
    assert_eq!(logins(), 1);
    // The user connects it again: the code is sent, typed, and the cars are read.
    assert!(Account::check().unwrap_err().to_string().contains("has sent a code"));
    host::account_update(&json!({"code": "123456"})).unwrap();
    Account::check().unwrap();
    testing::open::<Renault>(json!({}), None).read().unwrap();
    // The password.
    host::account_update(&json!({"login_token": "old"})).unwrap();
    testing::respond("POST", "gigya.com/accounts.login", |_, _| reply(200, &json!({"errorCode": 403_042})));
    let before = logins();
    assert!(said("password") && said("password"));
    assert_eq!(logins(), before + 1);
}
