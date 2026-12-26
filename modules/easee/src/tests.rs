use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn bench(mode: i64) {
    testing::reset();
    testing::set_now(1_767_225_600);
    testing::account("easee", &json!({"email": "someone@example.org", "password": "secret"}));
    testing::respond("POST", "api.easee.com/api/accounts/login", |_, body| {
        let v: Value = breezone_module_sdk::serde_json::from_slice(body).unwrap();
        let good = v == json!({"userName": "someone@example.org", "password": "secret"});
        let body = if good { json!({"accessToken": "t-1", "expiresIn": 86400.0, "refreshToken": "r"}) } else { json!({"errorCode": 100}) };
        host::Answer { status: if good { 200 } else { 401 }, headers: vec![], body: body.to_string().into_bytes() }
    });
    testing::respond("GET", "api.easee.com/api/chargers", |headers, _| {
        assert!(headers.contains(&("Authorization", "Bearer t-1")));
        host::Answer { status: 200, headers: vec![], body: json!([{"id": "EH12345", "name": "Garage", "levelOfAccess": 1}]).to_string().into_bytes() }
    });
    let o = |id: i64, value: Value| json!({"id": id, "timestamp": "2025-12-31T23:59:00Z", "dataType": 4, "value": value});
    testing::answer_json(
        "GET",
        "state/EH12345/observations",
        &json!({"observations": [o(31, json!(true)), o(38, json!(3)), o(47, json!(32.0)), o(48, json!(16.0)), o(109, json!(mode)), o(120, json!(7.254)), o(121, json!(4.2)), o(124, json!(1523.4)), o(223, json!("2025-12-31T23:00:00Z")), o(250, json!("true"))]}),
    );
    for c in ["set_dynamic_charger_current", "start_charging", "resume_charging", "pause_charging"] {
        testing::answer_json("POST", &format!("EH12345/commands/{c}"), &json!({}));
    }
    testing::answer_json("POST", "EH12345/settings", &json!({}));
}

fn open() -> Easee {
    testing::open(json!({}), None)
}

fn did() -> Vec<String> {
    testing::requests().iter().filter(|r| r.starts_with("POST") && r.contains("EH12345")).map(|r| r.rsplit('/').next().unwrap().to_string()).collect()
}

#[test]
fn a_station_is_read() {
    bench(3);
    let s = testing::check(&open(), MANIFEST);
    let c = &s["EH12345"];
    assert_eq!((&c["status"], &c["limit"], &c["limit_max"], &c["session_energy"], &c["session_secs"]), (&json!("charging"), &json!(16), &json!(32), &json!(4.2), &json!(3600)));
    assert_eq!(s["EH12345/power"]["power"], 7254.0);
    assert_eq!(s["EH12345/energy"]["energy_in"], 1523.4);
    assert_eq!(s["EH12345/state"]["text"], "En charge");
    bench(106);
    let s = testing::check(&open(), MANIFEST);
    assert_eq!((&s["EH12345"]["status"], &s["EH12345/state"]["text"]), (&json!("plugged"), &json!("Départ programmé")));
}

#[test]
fn a_station_is_commanded() {
    bench(4);
    let e = open();
    let act = |action: &str, p: Value| e.act("EH12345", "ev.charger", action, &p.as_object().unwrap().clone());
    act("set_limit", json!({"limit": 10})).unwrap();
    act("start", json!({"limit": 20})).unwrap();
    act("stop", json!({})).unwrap();
    act("lock", json!({"locked": true})).unwrap();
    assert!(act("set_timer", json!({"on": true})).is_err());
    assert_eq!(did(), ["set_dynamic_charger_current", "set_dynamic_charger_current", "resume_charging", "pause_charging", "settings"]);
    bench(7);
    open().act("EH12345", "ev.charger", "start", &State::new()).unwrap();
    assert_eq!(did(), ["start_charging"]);
    assert!(open().act("EH99", "ev.charger", "start", &State::new()).is_err());
}

#[test]
fn the_account_is_checked() {
    bench(1);
    Account::check().unwrap();
    assert_eq!(host::account("easee").unwrap()["shown"], json!({"devices": ["Garage"]}));
    testing::account("easee", &json!({"email": "someone@example.org", "password": "other", "access_token": "t-1", "expires_at": 9_999_999_999_i64}));
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("password")));
    // A refusal is said again without insisting, until the account is checked again.
    let refused = || matches!(testing::open::<Easee>(json!({}), None).read(), Err(Error::Invalid(e)) if e.contains("password"));
    assert!(refused());
    let asked = testing::requests().len();
    assert!(refused());
    assert_eq!(testing::requests().len(), asked);
    assert!(Account::check().is_err());
    assert!(testing::requests().len() > asked);
}
