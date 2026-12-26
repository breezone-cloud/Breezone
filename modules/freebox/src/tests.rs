#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn ok(v: Value) -> host::Answer {
    host::Answer { status: 200, headers: vec![], body: json!({"success": true, "result": v}).to_string().into_bytes() }
}

fn refused(status: u16, code: &str) -> host::Answer {
    host::Answer { status, headers: vec![], body: json!({"success": false, "error_code": code, "msg": "non"}).to_string().into_bytes() }
}

fn tiles() -> Value {
    let end = |id: i64, name: &str, label: &str, value: Value, ui: bool| json!({"ep_id": id, "name": name, "label": label, "value": value, "ui": if ui { json!({"access": "rw"}) } else { Value::Null }});
    json!([
        {"node_id": 12, "label": "Porte entrée", "type": "alarm_sensor", "action": "dws", "data": [end(6, "trigger", "État", json!(false), true), end(8, "battery_warning", "Niveau de batterie", json!(90), true), end(0, "alarm1", "", json!(true), false)]},
        {"node_id": 16, "label": "Détecteur salon", "type": "alarm_sensor", "action": "pir", "data": [end(6, "trigger", "Détection", json!(true), true)]},
        {"node_id": 21, "label": "Volet bureau", "type": "basic_shutter", "action": "store_slider", "data": [end(1, "stop", "Stop", Value::Null, true), end(3, "position", "Consigne d'ouverture", json!(30), true)]},
        {"node_id": 9, "label": "Système d'alarme", "type": "alarm_control", "data": [end(1, "alarm1", "Alarme principale", Value::Null, true), end(4, "off", "Désactiver l'alarme", Value::Null, true), end(11, "state", "État de l'alarme", json!("alarm1_armed"), true)]},
        {"node_id": 11, "label": "Télécommande", "type": "alarm_remote", "data": [end(2, "pushed", "Bouton appuyé", json!(1), true)]}
    ])
}

type Kept = Rc<RefCell<(String, Vec<String>)>>;

/// A Freebox that knows the application `token`; its session, and what it was given to write.
fn freebox(ip: &str, token: &'static str, phone: &'static str, delta: bool) -> Kept {
    let kept: Kept = Rc::new(RefCell::new(("s1".into(), vec![])));
    let base = format!("http://{ip}");
    testing::answer_json(
        "GET",
        &format!("{base}/api_version"),
        &json!({"box_model_name": "Freebox v7 (r1)", "api_base_url": "/api/", "api_version": "11.1", "device_name": "Freebox Server", "uid": format!("uid-{ip}")}),
    );
    let api = format!("{base}/api/v11");
    let me = Rc::clone(&kept);
    testing::respond("GET", &api, move |headers, _| {
        let request = testing::requests().last().unwrap().clone();
        let path = request.split("/api/v11").nth(1).unwrap().to_string();
        if path == "/login/" {
            return ok(json!({"logged_in": false, "challenge": "VzhbtpR4r8CLaJle2QgJBEkyd8JPb0zL"}));
        }
        if !headers.contains(&("X-Fbx-App-Auth", me.borrow().0.as_str())) {
            return refused(403, "auth_required");
        }
        match path.as_str() {
            "/lan/browser/interfaces/" => ok(json!([{"name": "pub", "host_count": 3}, {"name": "wifiguest", "host_count": 1}])),
            "/lan/browser/pub/" => ok(json!([
                {"primary_name": phone, "host_type": "smartphone", "active": true, "l2ident": {"id": "AA:BB:CC:00:00:01", "type": "mac_address"}, "l3connectivities": [{"addr": "192.168.1.20", "af": "ipv4", "active": true}]},
                {"primary_name": "NAS", "host_type": "nas", "active": true, "l2ident": {"id": "AA:BB:CC:00:00:02"}}
            ])),
            "/connection/" => ok(json!({"state": "up", "rate_down": 1250000, "rate_up": 2500})),
            "/wifi/config/" => ok(json!({"enabled": true})),
            "/home/tileset/all" if delta => ok(tiles()),
            "/home/tileset/all" => refused(404, "invalid_request"),
            p => panic!("{p}"),
        }
    });
    let me = Rc::clone(&kept);
    testing::respond("POST", &format!("{api}/login/session/"), move |_, body| {
        let v: Value = breezone_module_sdk::serde_json::from_slice(body).unwrap();
        if v != json!({"app_id": APP_ID, "password": sign(token, "VzhbtpR4r8CLaJle2QgJBEkyd8JPb0zL")}) {
            return refused(403, "invalid_token");
        }
        ok(json!({"session_token": me.borrow().0, "permissions": {}}))
    });
    let me = Rc::clone(&kept);
    testing::respond("PUT", &api, move |_, body| {
        let request = testing::requests().last().unwrap().clone();
        me.borrow_mut().1.push(format!("{} {}", request.split("/api/v11").nth(1).unwrap(), String::from_utf8_lossy(body)));
        ok(json!({}))
    });
    kept
}

fn open(ip: &str, token: &str) -> Freebox {
    testing::open(json!({"host": ip}), Some(json!(token)))
}

fn params(k: &str, v: Value) -> State {
    State::from_iter([(k.to_string(), v)])
}

#[test]
fn a_signature_is_an_hmac_sha1() {
    // RFC 2202, second case.
    assert_eq!(sign("Jefe", "what do ya want for nothing?"), "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79");
}

#[test]
fn the_phones_the_connection_and_the_home_of_a_delta() {
    testing::reset();
    let kept = freebox("192.168.1.254", "tok", "iPhone de Emma", true);
    let f = open("192.168.1.254", "tok");
    let s = testing::check(&f, MANIFEST);
    let mut all: Vec<&str> = s.keys().map(String::as_str).collect();
    all.sort_unstable();
    assert_eq!(all, ["download", "node:12", "node:16", "node:21", "node:9", "online", "upload", "who:aa:bb:cc:00:00:01", "wifi"]);
    assert_eq!((&s["download"]["value"], &s["upload"]["value"], &s["online"]["code"]), (&json!(10.0), &json!(0.02), &json!("yes")));
    assert_eq!((&s["node:12"]["open"], &s["node:12"]["battery"], &s["node:16"]["motion"], &s["node:21"]["position"]), (&json!(true), &json!(90.0), &json!(false), &json!(70)));
    assert_eq!((&s["node:9"]["value"], &s["node:9"]["options"]), (&json!("Alarme principale"), &json!(["Désactivée", "Alarme principale"])));

    f.act("node:21", "cover.position", "set", &params("position", json!(100))).unwrap();
    f.act("node:21", "cover.position", "stop", &State::new()).unwrap();
    f.act("node:9", "generic.select", "set", &params("value", json!("Désactivée"))).unwrap();
    f.act("wifi", "generic.switch", "set", &params("on", json!(false))).unwrap();
    assert_eq!(
        kept.borrow().1,
        [r#"/home/endpoints/21/3 {"value":0}"#, r#"/home/endpoints/21/1 {"value":null}"#, r#"/home/endpoints/9/4 {"value":null}"#, r#"/wifi/config/ {"enabled":false}"#]
    );
    assert!(f.act("node:12", "generic.switch", "set", &params("on", json!(true))).is_err());
}

#[test]
fn a_box_that_drives_no_home_is_asked_once() {
    testing::reset();
    let kept = freebox("192.168.1.254", "tok", "iPhone", false);
    let f = open("192.168.1.254", "tok");
    f.describe().unwrap();
    f.read().unwrap();
    // The session ends.
    kept.borrow_mut().0 = "s2".into();
    assert_eq!(f.read().unwrap().len(), 5);
    assert_eq!(testing::requests().iter().filter(|r| r.contains("/home/")).count(), 1);
    let gone = open("192.168.1.254", "removed").describe().err();
    assert!(matches!(gone, Some(Error::Invalid(m)) if m.contains("no longer among its applications")));
}

#[test]
fn paired_once_touched_on_its_screen() {
    testing::reset();
    freebox("192.168.1.254", "tok", "iPhone", false);
    testing::respond("POST", "/login/authorize/", |_, body| {
        assert_eq!(breezone_module_sdk::serde_json::from_slice::<Value>(body).unwrap()["app_id"], APP_ID);
        ok(json!({"app_token": "tok", "track_id": 42}))
    });
    let asked = Rc::new(Cell::new(0));
    let n = Rc::clone(&asked);
    testing::respond("GET", "http://10.0.0.1/api/v8/login/authorize/42", move |_, _| {
        n.set(n.get() + 1);
        ok(json!({"status": if n.get() < 3 { "pending" } else { "granted" }}))
    });
    testing::answer_json("GET", "http://10.0.0.1/api_version", &json!({"api_base_url": "/api/", "api_version": "8.0", "uid": "u", "box_model_name": "Freebox Pop"}));
    let Paired::Done(s) = Freebox::pair("link", json!({"host": "10.0.0.1"})).unwrap() else { panic!("not paired") };
    assert_eq!((s.secret.as_str(), s.name.as_str(), asked.get()), ("tok", "Freebox Pop", 3));
    assert!(s.config.contains("10.0.0.1"));
}

#[test]
fn nobody_touches_it() {
    testing::reset();
    testing::answer_json("GET", "http://10.0.0.1/api_version", &json!({"api_base_url": "/api/", "api_version": "8.0"}));
    testing::respond("POST", "/login/authorize/", |_, _| ok(json!({"app_token": "tok", "track_id": 42})));
    testing::respond("GET", "/login/authorize/42", |_, _| ok(json!({"status": "pending"})));
    assert!(matches!(Freebox::pair("link", json!({"host": "10.0.0.1"})).unwrap(), Paired::Waiting(_)));
    assert!(testing::waited_ms() < 55_000, "a step of a pairing lasts a minute at most");
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    freebox("192.168.1.254", "one", "iPhone-Emma", false);
    freebox("192.168.9.254", "two", "Pixel-Paul", false);
    let all = |ip: &str, token: &str| {
        testing::swap_store(Default::default());
        let f = open(ip, token);
        format!("{:?}{}", f.describe().unwrap().devices, f.diagnostic().unwrap())
    };
    let (a, b) = (all("192.168.1.254", "one"), all("192.168.9.254", "two"));
    assert!(a.contains("Emma") && !a.contains("Paul") && b.contains("Paul") && !b.contains("Emma"));
    assert!(!a.contains("s1") && !a.contains("\"one\""));
}
