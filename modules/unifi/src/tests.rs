#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{testing, Header};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

type Told = Rc<RefCell<Vec<String>>>;

/// A UniFi Network: a console takes the key `K` or the session `TOKEN=<session>`, one alone
/// `unifises=<session>`.
fn network(host_: &str, console: bool, session: &Rc<RefCell<String>>, phone: &'static str) -> Told {
    let told = Told::default();
    let base = format!("https://{host_}");
    let under = if console { "/proxy/network" } else { "" };
    let name = if console { "TOKEN" } else { "unifises" };
    testing::answer("GET", &base, if console { 200 } else { 302 }, "");
    if !console {
        testing::answer_json("GET", &format!("{base}/status"), &json!({"meta": {"rc": "ok", "server_version": "9.0.1"}}));
    }
    let kept = Rc::clone(session);
    testing::respond("POST", &format!("{base}{}", if console { "/api/auth/login" } else { "/api/login" }), move |_, body| {
        let v: Value = breezone_module_sdk::serde_json::from_slice(body).unwrap();
        let ok = v["username"] == "u" && v["password"] == "p";
        let headers = vec![Header { name: "Set-Cookie".into(), value: format!("{name}={}; path=/", kept.borrow()) }, Header { name: "X-CSRF-Token".into(), value: "csrf".into() }];
        host::Answer { status: if ok { 200 } else { 403 }, headers: if ok { headers } else { vec![] }, body: b"{}".to_vec() }
    });
    let pages = [
        (
            "stat/sta",
            json!([
                {"mac": "aa:bb:cc:00:00:01", "hostname": phone, "ip": "10.0.0.5"},
                {"mac": "aa:bb:cc:00:00:02", "hostname": "iPhone-visiteur", "is_guest": true},
                {"mac": "aa:bb:cc:00:00:03", "name": "Imprimante", "hostname": "hp"}
            ]),
        ),
        ("rest/user", json!([{"mac": "aa:bb:cc:00:00:09", "name": "Montre", "last_ip": "10.0.0.9"}])),
        ("stat/health", json!([{"subsystem": "wan", "status": "ok"}, {"subsystem": "www", "status": "ok", "rx_bytes-r": 250000, "tx_bytes-r": 12500}])),
        ("rest/wlanconf", json!([{"_id": "w1", "name": "Maison", "enabled": true}, {"_id": "w2", "name": "Invités", "enabled": false}])),
    ];
    for (path, data) in pages {
        let kept = Rc::clone(session);
        testing::respond("GET", &format!("{base}{under}/api/s/default/{path}"), move |headers, _| {
            let ok = headers.contains(&("X-API-KEY", "K")) || headers.contains(&("Cookie", format!("{name}={}", kept.borrow()).as_str()));
            host::Answer { status: if ok { 200 } else { 401 }, headers: vec![], body: json!({"meta": {"rc": "ok"}, "data": data}).to_string().into_bytes() }
        });
    }
    let kept = Rc::clone(&told);
    testing::respond("PUT", &format!("{base}{under}/api/s/default/rest/wlanconf/"), move |headers, body| {
        let csrf = headers.iter().find(|(k, _)| *k == "X-CSRF-Token").map(|(_, v)| *v).unwrap_or("-");
        kept.borrow_mut().push(format!("{} {csrf} {}", testing::requests().last().unwrap().rsplit('/').next().unwrap(), String::from_utf8_lossy(body)));
        host::Answer { status: 200, headers: vec![], body: json!({"data": []}).to_string().into_bytes() }
    });
    told
}

fn session() -> Rc<RefCell<String>> {
    Rc::new(RefCell::new("s1".into()))
}

fn on(v: bool) -> State {
    State::from_iter([("on".to_string(), json!(v))])
}

#[test]
fn a_console_with_a_key() {
    testing::reset();
    let told = network("10.0.0.1", true, &session(), "iPhone-Emma");
    let u: Unifi = testing::open(json!({"host": "10.0.0.1"}), Some(json!({"api_key": "K"})));
    let s = testing::check(&u, MANIFEST);
    let mut all: Vec<&str> = s.keys().map(String::as_str).collect();
    all.sort_unstable();
    assert_eq!(all, ["download", "online", "upload", "who:aa:bb:cc:00:00:01", "wlan:w1", "wlan:w2"]);
    assert_eq!((&s["download"]["value"], &s["upload"]["value"], &s["wlan:w2"]["on"]), (&json!(2.0), &json!(0.1), &json!(false)));
    u.act("wlan:w2", "generic.switch", "set", &on(true)).unwrap();
    assert_eq!(*told.borrow(), [r#"w2 - {"enabled":true}"#]);
    let bad: Unifi = testing::open(json!({"host": "10.0.0.1"}), Some(json!({"api_key": "no"})));
    assert!(matches!(bad.describe().err(), Some(Error::Invalid(m)) if m == "UniFi: API key refused"));
}

#[test]
fn a_user_signs_in_again_when_the_session_ends() {
    for console in [true, false] {
        testing::reset();
        let s = session();
        let host_ = if console { "10.0.0.1" } else { "10.0.0.1:8443" };
        let told = network(host_, console, &s, "iPhone");
        let u: Unifi = testing::open(json!({"host": host_, "username": "u", "devices": "montre, 10.0.0.5"}), Some(json!({"password": "p"})));
        assert_eq!(u.describe().unwrap().devices.iter().filter(|d| d.reference.starts_with("who:")).count(), 2, "one not connected may be named");
        *s.borrow_mut() = "s2".into();
        let r = u.read().unwrap();
        assert!(r.iter().any(|(k, s)| k == "who:aa:bb:cc:00:00:09" && s["presence"] == false));
        u.act("wlan:w1", "generic.switch", "set", &on(false)).unwrap();
        assert_eq!(*told.borrow(), [r#"w1 csrf {"enabled":false}"#]);
        let bad: Unifi = testing::open(json!({"host": host_, "username": "u"}), Some(json!({"password": "x"})));
        assert!(matches!(bad.read().err(), Some(Error::Invalid(m)) if m == "UniFi: user or password refused"));
    }
}

#[test]
fn what_is_missing_is_told() {
    testing::reset();
    assert!(Unifi::open(json!({"host": "10.0.0.1"}), None).is_err());
    assert!(Unifi::open(json!({"host": "10.0.0.1", "username": "u"}), None).is_err());
    assert!(Unifi::open(json!({"host": "10.0.0.1", "site": "a/../b"}), Some(json!({"api_key": "K"}))).is_err());
}

#[test]
fn found_on_the_network() {
    testing::reset();
    network("10.0.0.7:8443", false, &session(), "iPhone");
    assert_eq!(Unifi::identify("10.0.0.7:8443", None).unwrap().note.as_deref(), Some("utilisateur et mot de passe de UniFi Network"));
    testing::respond("GET", "https://10.0.0.1/proxy/network/api/s/default/self", |_, _| host::Answer {
        status: 401,
        headers: vec![Header { name: "x-csrf-token".into(), value: "a".into() }],
        body: vec![],
    });
    assert!(Unifi::identify("10.0.0.1", None).is_some());
    testing::answer("GET", "https://10.0.0.8", 401, "");
    assert!(Unifi::identify("10.0.0.8", None).is_none(), "another web server");
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    network("10.0.0.1", true, &session(), "iPhone-Emma");
    network("10.9.0.1", true, &session(), "Pixel-Paul");
    let all = |h: &str| {
        testing::swap_store(Default::default());
        let u: Unifi = testing::open(json!({"host": h}), Some(json!({"api_key": "K"})));
        format!("{:?}{}", u.describe().unwrap().devices, u.diagnostic().unwrap())
    };
    let (a, b) = (all("10.0.0.1"), all("10.9.0.1"));
    assert!(a.contains("Emma") && !a.contains("Paul") && b.contains("Paul") && !b.contains("Emma"));
}
