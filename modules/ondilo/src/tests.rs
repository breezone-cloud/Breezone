#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;

const T0: i64 = 1_800_000_000; // 2027-01-15T08:00:00Z
const TYPES: &str = "types[]=temperature&types[]=ph&types[]=orp&types[]=salt&types[]=tds&types[]=battery";

fn pool() -> Ondilo {
    testing::reset();
    testing::set_now(T0);
    testing::access_token("a1");
    testing::answer_json("GET", &format!("{API}/pools"), &json!([{"id": 234, "name": "Jardin", "type": "outdoor_inground_pool"}]));
    testing::answer_json(
        "GET",
        &format!("{API}/pools/234/lastmeasures?{TYPES}"),
        &json!([
            {"data_type": "temperature", "value": 24.312, "value_time": "2027-01-15T07:30:00+0000", "is_valid": true},
            {"data_type": "ph", "value": 7.4, "value_time": "2027-01-15T07:30:00+0000", "is_valid": true},
            {"data_type": "orp", "value": 650, "value_time": "2027-01-15T07:30:00+0000", "is_valid": true},
            {"data_type": "salt", "value": 5000, "value_time": "2027-01-15T07:30:00+0000", "is_valid": false},
            {"data_type": "battery", "value": 78, "value_time": "2027-01-15T07:30:00+0000", "is_valid": true}
        ]),
    );
    testing::answer_json("GET", &format!("{API}/pools/234/recommendations"), &json!([{"id": 1, "title": "Filtrer 8 h", "message": "…", "status": "waiting"}]));
    Ondilo::open(json!({}), None).unwrap()
}

#[test]
fn a_pool_tells_its_measures_and_what_to_do() {
    let o = pool();
    let s = testing::check(&o, include_str!("../manifest.json"));
    assert_eq!(s["234"], State::from_iter([("temperature".into(), json!(24.31)), ("battery".into(), json!(78.0))]));
    assert_eq!((&s["234/ph"]["value"], &s["234/orp"]["unit"]), (&json!(7.4), &json!("mV")));
    assert!(!s.contains_key("234/salt"), "a measure that is not valid is not told");
    assert_eq!((&s["234/advice"]["code"], &s["234/advice"]["text"]), (&json!("yes"), &json!("Filtrer 8 h")));
}

#[test]
fn it_is_read_after_its_next_measure_only() {
    let o = pool();
    o.read().unwrap();
    let asked = testing::requests().len();
    testing::set_now(T0 + 34 * 60);
    o.read().unwrap();
    assert_eq!(testing::requests().len(), asked);
    testing::set_now(T0 + 36 * 60);
    o.read().unwrap();
    assert_eq!(testing::requests().len(), asked + 1, "the same measure again: no advice asked");
    // Put away for the winter: nothing is told any more.
    testing::set_now(T0 + 30 * 3600);
    assert_eq!(o.read().unwrap().len(), 1);
}

#[test]
fn the_link_is_given_then_the_code_traded() {
    testing::reset();
    testing::set_now(T0);
    testing::access_token("a1");
    testing::account(ACCOUNT, &json!({}));
    let Err(Error::Invalid(m)) = Account::check() else { panic!() };
    assert!(m.starts_with("Ondilo: open https://interop.ondilo.com/oauth2/authorize?client_id=customer_api&"));
    testing::account(ACCOUNT, &json!({"code": "https://192.0.2.1/breezone?code=abc123&state=breezone"}));
    testing::respond("POST", &format!("{AUTH}/token"), |_, body| {
        assert_eq!(String::from_utf8_lossy(body), "grant_type=authorization_code&client_id=customer_api&redirect_uri=https%3A%2F%2F192.0.2.1%2Fbreezone&code=abc123");
        host::Answer { status: 200, headers: vec![], body: br#"{"access_token":"a1","refresh_token":"r1","expires_in":3600}"#.to_vec() }
    });
    testing::answer_json("GET", &format!("{API}/pools"), &json!([{"id": 234, "name": "Jardin"}]));
    Account::check().unwrap();
    let kept = host::account(ACCOUNT).unwrap();
    assert_eq!((&kept["client_id"], &kept["refresh_token"], &kept["code"]), (&json!("customer_api"), &json!("r1"), &Value::Null));
}

#[test]
fn the_times_of_ondilo_are_read() {
    assert_eq!(time("2027-01-15T08:00:00+0000"), Some(T0));
    assert_eq!(time("2027-01-15T10:00:00+0200"), Some(T0));
    assert_eq!(time("yesterday"), None);
}
