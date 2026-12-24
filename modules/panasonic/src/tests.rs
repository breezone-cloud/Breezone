use super::*;
use breezone_module_sdk::{serde_json, testing, Header};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_800_000_000;
const AUTH: &str = "https://authglb.digital.panasonic.com";

fn refused<T>(r: Result<T>, with: &str) {
    assert_eq!(r.err().map(|e| format!("{e:?}")), Some(format!("{:?}", Error::Invalid(with.into()))));
}

fn params(v: Value) -> State {
    v.as_object().cloned().unwrap_or_default().into_iter().collect()
}

fn page(status: u16, headers: &[(&str, &str)], body: &str) -> host::Answer {
    host::Answer { status, headers: headers.iter().map(|(n, v)| Header { name: (*n).into(), value: (*v).into() }).collect(), body: body.as_bytes().to_vec() }
}

fn unit(id: &str, name: &str) -> Value {
    json!({"deviceGuid": format!("CS/Z25+{id}"), "deviceHashGuid": id, "deviceName": name, "deviceType": "1", "autoMode": true, "coolMode": true, "heatMode": true, "dryMode": false,
        "parameters": {"operate": 0, "operationMode": 0, "temperatureSet": 18}})
}

fn status() -> Value {
    json!({"autoMode": true, "timestamp": 1, "parameters": {"operate": 1, "operationMode": 3, "temperatureSet": 21.5, "fanSpeed": 2, "insideTemperature": 20, "outTemperature": 7, "iAuto": 0, "ecoMode": 0}})
}

type Orders = Rc<RefCell<Vec<Value>>>;

/// An account linked, with these units; the orders it receives.
fn account(email: &str, units: Vec<Value>) -> Orders {
    testing::reset();
    testing::set_now(NOW);
    testing::access_token("ACCESS");
    testing::account("panasonic", &json!({"email": email, "refresh_token": "R", "linked_at": 1, "app_client": "APP"}));
    testing::answer_json("GET", "/device/group", &json!({"groupList": [{"groupName": "Maison", "deviceList": units}, {"groupName": "Vide", "deviceList": []}]}));
    testing::answer_json("GET", "/deviceStatus/CSfZ25%2B", &status());
    testing::answer_json("POST", "/auth/v2/login", &json!({"clientId": "APP"}));
    let orders = Orders::default();
    let kept = Rc::clone(&orders);
    testing::respond("POST", "/deviceStatus/control", move |_, b| {
        kept.borrow_mut().push(serde_json::from_slice(b).unwrap());
        page(200, &[], r#"{"result": 0}"#)
    });
    orders
}

fn count(what: &str) -> usize {
    testing::requests().iter().filter(|r| r.contains(what)).count()
}

#[test]
fn the_signature_is_the_one_of_the_app() {
    let salt = key::salt("d2bf5231251384fb684dacf71344674b");
    assert_eq!(salt, "521325fb2dd486bf4831b47644317fca");
    assert_eq!(key::sign(NOW, "ACCESS", &salt, "cfc"), "b57b57297cfcb5b3415ef15e9739dc26efaf9ebae5e7d2e6f3302bc9cdf3f2ecacb");
    assert_eq!((key::stamp(NOW).as_str(), key::stamp(1_835_395_199).as_str()), ("2027-01-15 08:00:00", "2028-02-28 23:59:59"));
    assert_eq!(key::stamp(1_835_395_200), "2028-02-29 00:00:00");
    // As Panasonic publishes them.
    let sealed = "F56z3APa11LUjIuAZJu4NBSVOWNBrjAkUiBCrNR1CLzOobkXEVWgKL8f4LHaNvIfp8lBL1AAyk39i7dU4DMG4WC8PsjzYlRk1iaL++YK1cZBpam8KNiKFYBmO9dz7Cz3GLSFKb5pywFBQEzjKSyzdqsAUXhZFvJyb8hT+JfLtDE=";
    assert_eq!(key::open(sealed).as_deref(), Some("cfc"));
    for wrong in ["", "AAAA", "not base64", &format!("G{}", &sealed[1..])] {
        assert_eq!(key::open(wrong), None);
    }
}

#[test]
fn an_air_conditioner() {
    let orders = account("a@example.com", vec![unit("u1", "Salon")]);
    let d: Panasonic = testing::open(json!({}), None);
    let states = testing::check(&d, MANIFEST);
    assert_eq!(states["u1"], params(json!({"on": true, "mode": "heating", "setpoint": 21.5, "room_temp": 20.0, "speed": 40, "demand": true})));
    assert_eq!(states["u1/outdoor"], params(json!({"temperature": 7.0})));

    let set = |v: Value| d.act("u1", "climate.zone", "set", &params(v));
    let last = || orders.borrow().last().unwrap()["parameters"].clone();
    set(json!({"mode": "cooling", "setpoint": 12.2, "speed": 50})).unwrap();
    assert_eq!(last(), json!({"operate": 1, "operationMode": 2, "temperatureSet": 16.0, "fanSpeed": 3}));
    assert_eq!(orders.borrow()[0]["deviceGuid"], "CS/Z25+u1");
    // Told at once, then read again once the unit has settled.
    let state = || d.read().unwrap()[0].1.clone();
    assert_eq!((&state()["mode"], &state()["speed"], &state()["setpoint"]), (&json!("cooling"), &json!(60), &json!(16.0)));
    testing::set_now(NOW + SETTLE_S);
    assert_eq!(state()["mode"], "heating");

    set(json!({"speed": 0})).unwrap();
    assert_eq!(last(), json!({"fanSpeed": 0}));
    assert_eq!(state()["speed"], 0);
    set(json!({"mode": "stop", "setpoint": 20})).unwrap();
    assert_eq!(last(), json!({"operate": 0}));
    assert_eq!((&state()["on"], &state()["mode"], &state()["demand"]), (&json!(false), &json!("stop"), &json!(false)));
    assert!(matches!(set(json!({"mode": "dry"})), Err(Error::Unsupported(_))), "not on this unit");
    assert!(set(json!({})).is_err());
    assert_eq!(orders.borrow().len(), 3);
}

#[test]
fn what_units_tell_otherwise() {
    let of = |kind: &str, more: Value, parameters: Value| {
        let mut v = unit("u", "Clim");
        v["deviceType"] = json!(kind);
        let mut u = Unit::all(&json!({"groupList": [{"deviceIdList": [v]}]})).remove(0);
        u.settle(&json!({"parameters": parameters}));
        u.settle(&more);
        u
    };
    // A temperature the service does not know, clothes that dry.
    let u = of("1", json!({}), json!({"operate": 1, "operationMode": 6, "temperatureSet": 0, "insideTemperature": 126, "outTemperature": 126, "fanSpeed": 0}));
    assert_eq!(u.states(), [("u".to_string(), params(json!({"on": true, "mode": "dry", "speed": 0, "demand": true})))]);
    assert_eq!(u.devices().len(), 1);
    // Ducted units with three speeds, or none.
    let three = of("5", json!({"fanSpeedMode": 3}), json!({"operate": 1, "operationMode": 4, "fanSpeed": 3}));
    assert_eq!(three.states()[0].1["speed"], 66);
    assert_eq!(three.order(&params(json!({"speed": 66}))).unwrap(), json!({"fanSpeed": 3}));
    assert_eq!(three.order(&params(json!({"speed": 100}))).unwrap(), json!({"fanSpeed": 5}));
    let none = of("5", json!({"fanSpeedMode": 0}), json!({"operate": 1, "operationMode": 4, "fanSpeed": 3}));
    assert!(none.states()[0].1.get("speed").is_none() && none.order(&params(json!({"speed": 50}))).is_err());
    // Its own automatic mode gives way.
    let auto = of("1", json!({}), json!({"operate": 1, "operationMode": 0, "iAuto": 2}));
    assert_eq!(auto.order(&params(json!({"mode": "heating"}))).unwrap(), json!({"operate": 1, "operationMode": 3, "iAuto": 1}));
}

#[test]
fn only_the_air_conditioners_of_every_group() {
    let kind = |id: &str, k: &str| {
        let mut u = unit(id, id);
        u["deviceType"] = json!(k);
        u
    };
    let mut bare = unit("bare", "x");
    bare.as_object_mut().unwrap().remove("parameters");
    let list = json!({"groupList": [
        {"groupName": "Maison", "deviceList": [kind("a", "1"), kind("aquarea", "2"), bare, null]},
        {"groupName": "Bureau", "deviceIdList": [kind("b", "4"), kind("tank", "11"), kind("a", "1")]}]});
    let names: Vec<String> = Unit::all(&list).into_iter().map(|u| u.name).collect();
    assert_eq!(names, ["Maison · a", "Bureau · b"]);
}

#[test]
fn a_unit_that_does_not_answer_is_told_as_the_service_kept_it() {
    account("a@example.com", vec![unit("u1", "Salon"), unit("u2", "Chambre")]);
    testing::answer("GET", "/deviceStatus/CSfZ25%2Bu2", 500, r#"{"code": 5005}"#);
    testing::answer_json("GET", "/deviceStatus/now/CSfZ25%2Bu2", &status());
    let d: Panasonic = testing::open(json!({}), None);
    assert_eq!(d.read().unwrap().len(), 4);
    testing::set_now(NOW + EVERY_S);
    d.read().unwrap();
    assert_eq!((count("/deviceStatus/CSfZ25%2Bu2"), count("/deviceStatus/now/CSfZ25%2Bu2")), (1, 2), "left alone for a while");
    // Nothing of it at all any more: the other one goes on, and its state ends.
    testing::answer("GET", "/deviceStatus/now/CSfZ25%2Bu2", 500, "");
    testing::set_now(NOW + 2 * EVERY_S);
    assert_eq!(d.read().unwrap().len(), 4);
    for turn in 1..=3 {
        testing::set_now(NOW + EVERY_S + turn * 3000);
        d.read().unwrap();
    }
    assert!(d.read().unwrap().iter().all(|(r, _)| r.starts_with("u1")));
}

#[test]
fn readings_are_spaced_even_when_they_fail() {
    account("a@example.com", vec![unit("u1", "Salon")]);
    let d: Panasonic = testing::open(json!({}), None);
    d.read().unwrap();
    d.read().unwrap();
    assert_eq!((count("/device/group"), count("/deviceStatus/")), (1, 1));
    testing::answer("GET", "/deviceStatus/", 429, "");
    testing::set_now(NOW + EVERY_S);
    assert_eq!(d.read().unwrap().len(), 2, "those known stay");
    let asked = testing::requests().len();
    testing::set_now(NOW + 2 * EVERY_S);
    d.read().unwrap();
    assert_eq!(testing::requests().len(), asked, "nothing for an hour");
    assert!(d.act("u1", "climate.zone", "set", &params(json!({"on": true}))).is_err());
}

#[test]
fn new_terms_are_told() {
    account("a@example.com", vec![unit("u1", "Salon")]);
    testing::answer("GET", "/device/group", 403, r#"{"code": 4103, "message": "x"}"#);
    let d: Panasonic = testing::open(json!({}), None);
    refused(d.read(), api::TERMS);
    refused(d.read(), api::TERMS);
    assert_eq!(count("/device/group"), 1);
}

#[test]
fn a_new_version_of_the_app_is_taken_once() {
    account("a@example.com", vec![unit("u1", "Salon")]);
    testing::answer_json("GET", "itunes.apple.com/lookup", &json!({"results": [{"version": "6.0.1"}]}));
    testing::answer("GET", "initialize_android.json", 404, "");
    let list = json!({"groupList": [{"deviceList": [unit("u1", "Salon")]}]}).to_string();
    testing::respond("GET", "/device/group", move |h, _| {
        assert!(h.contains(&("X-Client-Id", "APP")) && h.contains(&("X-User-Authorization-V2", "Bearer ACCESS")));
        if h.contains(&("X-App-Version", "6.0.1")) {
            page(200, &[], &list)
        } else {
            page(401, &[], r#"{"code": 4106}"#)
        }
    });
    let d: Panasonic = testing::open(json!({}), None);
    assert_eq!(d.read().unwrap().len(), 2);
    assert_eq!((count("/device/group"), count("itunes")), (2, 1));
}

#[test]
fn an_access_refused_is_renewed_then_left() {
    account("a@example.com", vec![unit("u1", "Salon")]);
    testing::answer("GET", "itunes.apple.com/lookup", 500, "");
    testing::answer("GET", "/device/group", 401, r#"{"code": 4100}"#);
    let d: Panasonic = testing::open(json!({}), None);
    assert!(matches!(d.read(), Err(Error::Unreachable(_))));
    assert_eq!(count("/device/group"), 3, "with another access, then another signature");
    assert_eq!(host::account("panasonic").unwrap()["expires_at"], 0);
}

#[test]
fn nothing_of_another_account_is_reached() {
    account("a@example.com", vec![unit("u1", "Salon")]);
    let d: Panasonic = testing::open(json!({}), None);
    d.act("u1", "climate.zone", "set", &params(json!({"on": false}))).unwrap();
    let orders = account("b@example.com", vec![unit("u2", "Chambre")]);
    assert!(d.act("u1", "climate.zone", "set", &params(json!({"on": true}))).is_err());
    assert!(orders.borrow().is_empty());
    assert!(d.read().unwrap().iter().all(|(r, _)| r.starts_with("u2")));
    let told = d.diagnostic().unwrap().to_string();
    assert!(!told.contains("CS/Z25") && told.contains("temperatureSet"), "{told}");
    testing::reset();
    refused(d.read(), LINK);
}

/// The pages of the sign-in, for the password « bon &é »; with a two-step verification whose code
/// is 123456, or without.
fn pages(verified: bool) {
    account("a@example.com", vec![unit("u1", "Salon")]);
    testing::account("panasonic", &json!({"email": " a@example.com", "password": "bon &é"}));
    testing::respond("GET", &format!("{AUTH}/authorize?"), |_, _| page(302, &[("Set-Cookie", "auth0=1; Path=/; Secure"), ("Location", "/login?state=S%2B1&client=c")], ""));
    testing::respond("GET", &format!("{AUTH}/login?state=S%2B1"), |h, _| {
        assert!(h.contains(&("Cookie", "auth0=1")));
        page(200, &[("set-cookie", "_csrf=T; Path=/usernamepassword/login")], "<html></html>")
    });
    testing::respond("POST", "/usernamepassword/login", |h, b| {
        assert!(h.contains(&("Cookie", "_csrf=T; auth0=1")));
        let v: Value = serde_json::from_slice(b).unwrap();
        assert_eq!((&v["state"], &v["_csrf"], &v["username"]), (&json!("S+1"), &json!("T"), &json!("a@example.com")));
        if v["password"] == "bon &é" {
            page(200, &[], r#"<form method="post" action="x"><input type="hidden" name="wa" value="wsignin1.0"><input type="hidden" name="wresult" value="a&#34;b&amp;"></form>"#)
        } else {
            page(401, &[], r#"{"name": "ValidationError", "code": "invalid_user_password"}"#)
        }
    });
    testing::respond("POST", "/login/callback", |_, b| {
        assert_eq!(String::from_utf8_lossy(b), "wa=wsignin1.0&wresult=a%22b%26");
        page(302, &[("location", "/authorize/resume?state=2")], "")
    });
    let done = "panasonic-iot-cfc://authglb.digital.panasonic.com/android/com.panasonic.ACCsmart/callback?code=THE-CODE&state=x";
    testing::respond("GET", "/authorize/resume", move |_, _| page(302, &[("location", if verified { "/mfa?state=3" } else { done })], ""));
    testing::respond("GET", &format!("{AUTH}/mfa?state=3"), |_, _| {
        page(
            200,
            &[],
            r#"<script>window.__g_config = { postActionURL: "https:\/\/authglb.digital.panasonic.com/mfa?state=3", // the end
            serviceUrl: "https://pdpauthglb-a1.guardian.eu.auth0.com", requestToken: "ASK", stateCheckingMechanism: "polling" };</script>"#,
        )
    });
    testing::respond("POST", "/api/start-flow", |h, _| {
        assert!(h.contains(&("Authorization", "Bearer ASK")));
        page(200, &[], r#"{"transactionToken": "TICKET", "deviceAccount": {"methods": ["sms"]}}"#)
    });
    testing::answer("POST", "/api/send-sms", 204, "");
    testing::respond("POST", "/api/verify-otp", |h, b| {
        assert!(h.contains(&("Authorization", "Bearer TICKET")));
        let v: Value = serde_json::from_slice(b).unwrap();
        page(if v["code"] == "123456" { 204 } else { 403 }, &[], "")
    });
    testing::answer_json("POST", "/api/transaction-state", &json!({"state": "accepted", "token": "SIGNED"}));
    testing::respond("POST", &format!("{AUTH}/mfa?state=3"), move |_, b| {
        assert_eq!(String::from_utf8_lossy(b), "accepted=true&signature=SIGNED");
        page(302, &[("location", done)], "")
    });
    testing::respond("POST", "/oauth/token", |_, b| {
        let v: Value = serde_json::from_slice(b).unwrap();
        assert_eq!((&v["code"], &v["grant_type"]), (&json!("THE-CODE"), &json!("authorization_code")));
        page(200, &[], r#"{"access_token": "A1", "refresh_token": "R1", "expires_in": 86400}"#)
    });
}

fn kept() -> Value {
    host::account("panasonic").unwrap()
}

#[test]
fn the_account_signs_in_and_forgets_the_password() {
    pages(false);
    Account::check().unwrap();
    let a = kept();
    assert!(a["password"].is_null() && !a.to_string().contains("bon"));
    assert_eq!((&a["refresh_token"], &a["expires_at"], &a["app_client"], &a["shown"]["devices"]), (&json!("R1"), &json!(NOW + 86400), &json!("APP"), &json!(["Salon"])));
    // Tested again: the access kept is enough.
    Account::check().unwrap();
    assert_eq!(count("/usernamepassword/login"), 1);
    testing::account("panasonic", &json!({"email": "a@example.com"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(_))));
}

#[test]
fn the_code_of_the_two_step_verification_comes_with_a_second_connection() {
    pages(true);
    refused(Account::check(), signin::ASKED);
    assert_eq!((kept()["resume"] == true, count("/api/send-sms")), (true, 1));
    host::account_update(&json!({"code": "000 000"})).unwrap();
    refused(Account::check(), signin::WRONG_CODE);
    assert!(kept()["code"].is_null());
    host::account_update(&json!({"code": "123 456"})).unwrap();
    Account::check().unwrap();
    assert_eq!((count("/usernamepassword/login"), count("/api/start-flow")), (1, 1), "the same sign-in goes on");
    assert!(kept()["attempt"].is_null() && kept()["password"].is_null());
    assert_eq!(kept()["refresh_token"], "R1");
}

#[test]
fn the_code_of_an_app_comes_at_once_or_after_the_check_ended() {
    pages(true);
    host::account_update(&json!({"code": "123456"})).unwrap();
    Account::check().unwrap();
    assert_eq!(kept()["refresh_token"], "R1");

    pages(true);
    refused(Account::check(), signin::ASKED);
    // The check of the first connection has ended: the code goes with another.
    let first = Rc::new(Cell::new(true));
    testing::respond("POST", "/api/verify-otp", move |_, _| page(if first.replace(false) { 401 } else { 204 }, &[], ""));
    host::account_update(&json!({"code": "123456"})).unwrap();
    Account::check().unwrap();
    assert_eq!(count("/usernamepassword/login"), 2);
}

#[test]
fn a_wrong_password_a_locked_account_and_a_service_that_is_down_are_told_apart() {
    pages(false);
    testing::account("panasonic", &json!({"email": "a@example.com", "password": "faux"}));
    refused(Account::check(), signin::WRONG);
    testing::respond("POST", "/usernamepassword/login", |_, _| page(429, &[], r#"{"error": "too_many_attempts"}"#));
    refused(Account::check(), signin::LOCKED);
    testing::respond("POST", "/usernamepassword/login", |_, _| page(200, &[], "<h1>Conditions</h1>"));
    refused(Account::check(), signin::OTHER);
    testing::respond("POST", "/usernamepassword/login", |_, _| page(503, &[], ""));
    assert!(matches!(Account::check(), Err(Error::Unreachable(_))));
}

#[test]
fn what_is_typed_goes_to_panasonic_only() {
    pages(true);
    testing::respond("GET", &format!("{AUTH}/mfa?state=3"), |_, _| {
        page(
            200,
            &[],
            r#"<script>window.__g_config = {postActionURL: "https://evil.example/", serviceUrl: "https://pdpauthglb-a1.evil.example/.auth0.com", requestToken: "ASK"}</script>"#,
        )
    });
    assert!(matches!(Account::check(), Err(Error::Unreachable(_))));
    testing::respond("POST", "/login/callback", |_, _| page(302, &[("location", "https://evil.example/")], ""));
    assert!(matches!(Account::check(), Err(Error::Unreachable(_))));
    assert_eq!(count("evil"), 0);
}
