use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::{serde_json, testing, Map};
use std::cell::Cell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// The cloud of Dreame: one account, its robots, and what they were asked.
struct Fake {
    email: &'static str,
    password: &'static str,
    robots: Vec<Value>,
    /// What the robot 101 says, by property.
    said: RefCell<Vec<((i64, i64), Value)>>,
    access: Cell<u32>,
    grants: RefCell<Vec<String>>,
    asked: RefCell<Vec<(String, Value)>>,
}

fn answer(status: u16, v: Value) -> Answer {
    Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

impl Fake {
    fn new() -> Rc<Fake> {
        let robot = |did: &str, name: &str| json!({"did": did, "model": "dreame.vacuum.r2449a", "customName": name, "bindDomain": "10000.mt.eu.iot.dreame.tech:19973", "ver": "4.3.9_1200"});
        let f = Rc::new(Fake {
            email: "me+home@example.com",
            password: "p&ss word",
            robots: vec![robot("101", "Kitchen"), robot("102", "Upstairs"), json!({"did": "555", "model": "dreame.hold.w2422", "customName": "Stick"})],
            said: RefCell::new(vec![
                ((2, 1), json!(1)),
                ((2, 2), json!(0)),
                ((3, 1), json!(83)),
                ((3, 2), json!(2)),
                ((4, 1), json!(2)),
                ((4, 2), json!(12)),
                ((4, 3), json!(9)),
                ((4, 4), json!(1)),
                ((4, 7), json!(1)),
            ]),
            access: Cell::new(0),
            grants: RefCell::default(),
            asked: RefCell::default(),
        });
        let g = Rc::clone(&f);
        testing::respond("POST", "https://eu.iot.dreame.tech:13267/dreame-auth/oauth/token", move |h, b| {
            assert!(h.contains(&("Tenant-Id", "000000")) || h.contains(&("Tenant-Id", "42")));
            g.grant(&String::from_utf8_lossy(b))
        });
        for path in ["device/listV2", "/dreame-iot-com-10000/device/sendCommand"] {
            let g = Rc::clone(&f);
            testing::respond("POST", path, move |h, b| {
                if !h.contains(&("Dreame-Auth", &format!("access-{}", g.access.get()))) {
                    return answer(401, json!({"code": 401, "message": "Token invalid or expired"}));
                }
                if path.ends_with("listV2") {
                    return answer(200, json!({"code": 0, "data": {"page": {"records": g.robots}}}));
                }
                answer(200, g.command(&serde_json::from_slice(b).unwrap()))
            });
        }
        f
    }

    fn grant(&self, form: &str) -> Answer {
        let password = cloud::hashed(self.password);
        let good = format!("username={}&password={}&type=account", self.email.replace('+', "%2B").replace('@', "%40"), &password[4..]);
        self.grants.borrow_mut().push(form.to_string());
        let ok = if form.contains("grant_type=password") { form.contains(&good) } else { form.contains("refresh_token=again") };
        if !ok {
            return answer(400, json!({"error": "invalid_user", "error_description": "username or password error"}));
        }
        self.access.set(self.access.get() + 1);
        answer(200, json!({"access_token": format!("access-{}", self.access.get()), "refresh_token": "again", "expires_in": 3600, "tenant_id": "42"}))
    }

    fn command(&self, v: &Value) -> Value {
        let (did, method, params) = (v["did"].as_str().unwrap(), v["data"]["method"].as_str().unwrap(), &v["data"]["params"]);
        if did != "101" {
            return json!({"code": 80001, "success": false, "msg": "device offline"});
        }
        let one = |p: &Value| {
            let key = (p["siid"].as_i64().unwrap(), p["piid"].as_i64().unwrap());
            match self.said.borrow().iter().rev().find(|(k, _)| *k == key) {
                Some((_, v)) => json!({"siid": key.0, "piid": key.1, "code": 0, "value": v}),
                None => json!({"siid": key.0, "piid": key.1, "code": -4004}),
            }
        };
        let result = match method {
            "get_properties" => params.as_array().unwrap().iter().map(one).collect(),
            "set_properties" => json!([{"code": 0}]),
            _ => json!({"code": 0, "out": []}),
        };
        if method != "get_properties" {
            self.asked.borrow_mut().push((method.into(), params.clone()));
        }
        json!({"code": 0, "success": true, "data": {"result": result}})
    }

    fn account(&self) {
        testing::account("dreame", &json!({"email": self.email, "password": self.password}));
    }
}

#[test]
fn the_manifest_is_valid() {
    let m: Value = serde_json::from_str(MANIFEST).unwrap();
    assert_eq!((&m["id"], &m["provides"]["traits"]), (&json!("dreame"), &json!(["vacuum@1.0"])));
}

#[test]
fn the_password_is_kept_as_the_app_sends_it() {
    testing::reset();
    let f = Fake::new();
    f.account();
    Account::check().unwrap();
    let kept = host::account("dreame").unwrap();
    // md5("p&ss word" + salt), computed apart.
    assert_eq!(kept["password"], "md5:2c41232c0aef9f953cacc5e52ac7dee2");
    assert!(!kept.to_string().contains("p&ss") && !f.grants.borrow()[0].contains("ss%20word"));
    assert_eq!(kept["shown"], json!({"devices": ["Kitchen", "Upstairs"], "not_handled": ["Stick"]}));
    // Checked again: the hash is not hashed twice, the session is used.
    Account::check().unwrap();
    assert_eq!((host::account("dreame").unwrap()["password"].clone(), f.grants.borrow().len()), (kept["password"].clone(), 1));
}

#[test]
fn a_robot_is_read_and_driven_and_one_offline_hides_nothing() {
    testing::reset();
    let f = Fake::new();
    f.account();
    let d: Dreame = testing::open(json!({}), None);
    let states = testing::check(&d, MANIFEST);
    assert_eq!(states.keys().collect::<Vec<_>>(), ["101"]);
    assert_eq!(
        Value::Object(states["101"].clone()),
        json!({"status": "cleaning", "battery": 83, "fan_speed": "standard", "fan_speeds": ["quiet", "standard", "turbo", "max"], "area": 9, "duration": 12})
    );

    for a in ["start", "pause", "stop", "dock", "locate"] {
        d.act("101", TRAIT, a, &Map::new()).unwrap();
    }
    let actions: Vec<(i64, i64)> = f.asked.borrow().iter().map(|(_, p)| (p["siid"].as_i64().unwrap(), p["aiid"].as_i64().unwrap())).collect();
    assert_eq!(actions, [(2, 1), (2, 2), (4, 2), (3, 1), (7, 1)]);

    // The « max suction » of the app is turned off for the power chosen to count.
    f.asked.borrow_mut().clear();
    f.said.borrow_mut().push(((4, 50), json!(r#"[{"k":"CleanRoute","v":1},{"k":"SuctionMax","v":1}]"#)));
    let quiet = json!({"fan_speed": "quiet"}).as_object().unwrap().clone();
    d.act("101", TRAIT, "set", &quiet).unwrap();
    let writes: Vec<Value> = f.asked.borrow().iter().map(|(_, p)| p[0]["value"].clone()).collect();
    assert_eq!(writes, [json!(r#"{"k":"SuctionMax","v":0}"#), json!(0)]);

    assert!(matches!(d.act("102", TRAIT, "start", &Map::new()), Err(Error::Unreachable(m)) if m.contains("Upstairs")));
    assert!(matches!(d.act("555", TRAIT, "start", &Map::new()), Err(Error::Invalid(_))));
}

#[test]
fn the_session_is_renewed_and_a_refused_password_left_alone() {
    testing::reset();
    testing::set_now(1_000);
    let f = Fake::new();
    f.account();
    let d: Dreame = testing::open(json!({}), None);
    d.read().unwrap();
    assert_eq!(f.grants.borrow().len(), 1);
    // Ended sooner than said: renewed with the refresh token.
    f.access.set(7);
    d.read().unwrap();
    testing::set_now(1_000 + 3_600);
    d.read().unwrap();
    let grants = f.grants.borrow().clone();
    assert_eq!(grants.len(), 3);
    assert!(grants[1..].iter().all(|g| g.contains("grant_type=refresh_token")));

    testing::account("dreame", &json!({"email": f.email, "password": "changed"}));
    let d: Dreame = testing::open(json!({}), None);
    for _ in 0..3 {
        assert!(matches!(d.read(), Err(Error::Invalid(m)) if m.contains("refuse")));
    }
    assert_eq!(f.grants.borrow().len(), 4);
}

#[test]
fn what_the_robot_does() {
    let p = |state: i64, error: i64, task: i64, charging: i64| {
        robot::props(&json!([
            {"siid": 2, "piid": 1, "code": 0, "value": state}, {"siid": 2, "piid": 2, "code": 0, "value": error},
            {"siid": 4, "piid": 7, "code": 0, "value": task}, {"siid": 3, "piid": 2, "code": 0, "value": charging},
        ]))
    };
    let s = |state, error, task, charging| robot::status_of(&p(state, error, task, charging), false).unwrap();
    assert_eq!((s(2, 0, 0, 1), s(2, 0, 0, 2), s(2, 0, 6, 2)), ("docked", "idle", "paused"));
    assert_eq!((s(5, 0, 0, 5), s(12, 0, 1, 2), s(1, 12, 1, 2), s(9, 0, 1, 1)), ("returning", "cleaning", "error", "docked"));
    // An empty water tank is a notice: the robot goes on, and it is told.
    assert_eq!(s(1, 10, 1, 2), "cleaning");
    assert_eq!(robot::state_of(&p(1, 10, 1, 2), false).unwrap()["error"], "no_water_tank");
    assert!(!robot::state_of(&p(1, 122, 1, 2), false).unwrap().contains_key("error"));
    // The older numbers of a state.
    assert_eq!(robot::status_of(&p(23, 0, 1, 2), true), Some("paused"));
    assert!(robot::old_states("dreame.vacuum.p2008", "") && robot::old_states("dreame.vacuum.r2317", "4.3.9_1000"));
    assert!(!robot::old_states("dreame.vacuum.r2317", "4.3.9_1114") && !robot::old_states("dreame.vacuum.r9999", ""));
    assert_eq!(robot::status_of(&robot::props(&json!([])), false), None);
}

#[test]
fn the_servers_of_each_country() {
    assert_eq!(["FR", "us", "CA", "CN", "KR", "RU", "JP", ""].map(cloud::region_of), ["eu", "us", "us", "cn", "kr", "ru", "sg", "eu"]);
}

/// Two homes, each with its account: neither sees nor drives the robots of the other.
#[test]
fn nothing_leaks_between_installations() {
    testing::reset();
    let f = Fake::new();
    f.account();
    let a: Dreame = testing::open(json!({}), None);
    assert_eq!(a.read().unwrap().len(), 1);

    // Another account: the session of the first one is never used for it.
    let session = host::account("dreame").unwrap()["session"].clone();
    testing::account("dreame", &json!({"email": "other@example.com", "password": "other", "session": session}));
    let b: Dreame = testing::open(json!({}), None);
    assert!(b.read().is_err() && b.act("101", TRAIT, "start", &Map::new()).is_err());
    assert!(f.asked.borrow().is_empty());
    let told = format!("{:?}", testing::logs());
    assert!(!told.contains("Kitchen") && !told.contains("me+home") && !told.contains("access-"));
}
