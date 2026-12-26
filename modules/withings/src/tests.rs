use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn ok(body: Value) -> host::Answer {
    host::Answer { status: 200, headers: vec![], body: json!({"status": 0, "body": body}).to_string().into_bytes() }
}

fn bench(account: Value) {
    testing::reset();
    testing::set_now(1_767_225_600);
    testing::account("withings", &account);
    testing::respond("POST", "/v2/oauth2", |_, body| {
        let body = String::from_utf8_lossy(body).to_string();
        assert!(body.starts_with("action=requesttoken&") && body.contains("client_id=id&client_secret=secret"));
        if body.contains("&code=good&redirect_uri=https%3A%2F%2Flocalhost%2F") || body.contains("refresh_token=r0") {
            ok(json!({"userid": "1", "access_token": "t1", "refresh_token": "r1", "expires_in": 10800}))
        } else {
            host::Answer { status: 200, headers: vec![], body: json!({"status": 503, "body": {}}).to_string().into_bytes() }
        }
    });
    let guarded = |answer: fn(&str) -> Value| {
        move |headers: &[(&str, &str)], body: &[u8]| {
            if headers.contains(&("Authorization", "Bearer t1")) {
                ok(answer(&String::from_utf8_lossy(body)))
            } else {
                host::Answer { status: 200, headers: vec![], body: json!({"status": 401}).to_string().into_bytes() }
            }
        }
    };
    testing::respond(
        "POST",
        "withings.net/measure",
        guarded(|body| {
            if body.contains("offset=2") {
                json!({"updatetime": 1_767_220_000, "measuregrps": [{"date": 1_766_000_000, "measures": [{"type": 1, "value": 71000, "unit": -3}, {"type": 11, "value": 58, "unit": 0}]}]})
            } else {
                json!({"updatetime": 1_767_220_000, "more": 1, "offset": 2, "measuregrps": [{"date": 1_767_000_000, "measures": [{"type": 1, "value": 70250, "unit": -3}, {"type": 6, "value": 183, "unit": -1}, {"type": 999, "value": 1, "unit": 0}]}]})
            }
        }),
    );
    testing::respond(
        "POST",
        "/v2/measure",
        guarded(|_| json!({"activities": [{"date": "2025-12-31", "steps": 9000, "distance": 6500.4}, {"date": "2026-01-01", "steps": 120, "distance": 80}]})),
    );
    testing::respond("POST", "/v2/sleep", guarded(|_| json!({"series": [{"enddate": 1_767_160_000, "data": {"total_sleep_time": 27000, "sleep_score": 82}}]})));
    testing::respond("POST", "/v2/user", guarded(|_| json!({"devices": [{"deviceid": "d1", "model": "Body Cardio", "battery": "low"}]})));
}

fn linked(access: &str) -> Value {
    json!({"client_id": "id", "client_secret": "secret", "refresh_token": "r0", "access_token": access, "expires_at": 9_999_999_999_i64})
}

#[test]
fn the_measures_are_read() {
    bench(linked("t1"));
    let w = testing::open::<Withings>(json!({}), None);
    let s = testing::check(&w, MANIFEST);
    assert_eq!((&s["weight"]["value"], &s["fat_ratio"]["value"], &s["heart_rate"]["value"]), (&json!(70.25), &json!(18.3), &json!(58.0)));
    assert_eq!((&s["steps"]["value"], &s["sleep"]["value"], &s["sleep_score"]["value"]), (&json!(120.0), &json!(7.5), &json!(82.0)));
    assert_eq!((&s["battery/d1"]["text"], &s["measured"]["text"]), (&json!("Faible"), &json!("29/12/2025")));
    // Read again only after a while.
    let calls = testing::requests().len();
    w.read().unwrap();
    assert_eq!(testing::requests().len(), calls);
}

#[test]
fn an_access_that_ended_is_renewed() {
    bench(linked("old"));
    testing::open::<Withings>(json!({}), None).read().unwrap();
    assert_eq!(host::account("withings").unwrap()["refresh_token"], "r1");
}

#[test]
fn the_account_is_linked() {
    bench(json!({"client_id": "id", "client_secret": "secret"}));
    assert!(
        matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("authorize2?response_type=code&client_id=id") && e.contains("redirect_uri=https%3A%2F%2Flocalhost%2F"))
    );
    bench(json!({"client_id": "id", "client_secret": "secret", "code": "https://localhost/?code=good&state=breezone"}));
    Account::check().unwrap();
    let a = host::account("withings").unwrap();
    assert_eq!((&a["shown"], &a["refresh_token"], a.get("code")), (&json!({"devices": ["Body Cardio"]}), &json!("r1"), None));
    bench(json!({"client_id": "id", "client_secret": "secret", "code": "late"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("code")));
}

#[test]
fn a_page_that_fails_is_asked_again() {
    bench(linked("t1"));
    let from = std::rc::Rc::new(RefCell::new(vec![]));
    let (asked, down) = (std::rc::Rc::clone(&from), std::cell::Cell::new(true));
    testing::respond("POST", "withings.net/measure", move |_, body| {
        let body = String::from_utf8_lossy(body).to_string();
        asked.borrow_mut().push(body.split("lastupdate=").nth(1).unwrap().split('&').next().unwrap().to_string());
        if !body.contains("offset=2") {
            return ok(json!({"updatetime": 1_767_220_000, "more": 1, "offset": 2, "measuregrps": []}));
        }
        if down.replace(false) {
            return host::Answer { status: 503, headers: vec![], body: vec![] };
        }
        ok(json!({"updatetime": 1_767_220_100, "measuregrps": [{"date": 1_766_000_000, "measures": [{"type": 11, "value": 58, "unit": 0}]}]}))
    });
    let w = testing::open::<Withings>(json!({}), None);
    assert!(w.read().is_err());
    assert!(w.read().unwrap().iter().any(|(r, _)| r == "heart_rate"));
    testing::set_now(1_767_225_600 + FRESH_S);
    w.read().unwrap();
    let year = (1_767_225_600 - 365 * 86_400).to_string();
    assert_eq!(from.borrow()[..5], [year.clone(), year.clone(), year.clone(), year, "1767220000".to_string()]);
}
