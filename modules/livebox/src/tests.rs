#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{testing, Header};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// A Livebox: its session, and what it was told to set.
fn livebox(ip: &str, password: &'static str, phone: &'static str) -> Rc<RefCell<(String, Vec<String>)>> {
    let me = Rc::new(RefCell::new((format!("context-{ip}"), vec![])));
    let kept = Rc::clone(&me);
    testing::respond("POST", &format!("http://{ip}/ws"), move |headers, body| {
        let v: Value = breezone_module_sdk::serde_json::from_slice(body).unwrap();
        let header = |k: &str| headers.iter().find(|(n, _)| *n == k).map(|(_, v)| *v).unwrap_or_default();
        let answer = |v: Value| host::Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() };
        let (service, method) = (v["service"].as_str().unwrap(), v["method"].as_str().unwrap());
        if method == "createContext" {
            assert_eq!(header("Authorization"), "X-Sah-Login");
            if v["parameters"] != json!({"applicationName": "webui", "username": "admin", "password": password}) {
                return host::Answer {
                    status: 401,
                    headers: vec![],
                    body: json!({"status": null, "errors": [{"error": 13, "description": "Permission denied"}]}).to_string().into_bytes(),
                };
            }
            let headers = vec![Header { name: "Set-Cookie".into(), value: "ab12/sessid=xyz; path=/; HttpOnly".into() }];
            return host::Answer { status: 200, headers, body: json!({"status": 0, "data": {"contextID": kept.borrow().0}}).to_string().into_bytes() };
        }
        if service == "DeviceInfo" {
            return answer(json!({"result": {"status": {"ProductClass": "Livebox 7", "SerialNumber": "SN1", "SoftwareVersion": "SG70-fr"}}}));
        }
        if header("X-Context") != kept.borrow().0 || header("Cookie") != "ab12/sessid=xyz" {
            return answer(json!({"result": {"status": null, "errors": [{"error": 13, "description": "Permission denied", "info": service}]}}));
        }
        match (service, method) {
            ("Devices", "get") => answer(json!({"result": {"status": {
            "wifi": [
                {"Name": phone, "DeviceType": "Mobile iOS", "Active": true, "PhysAddress": "AA:BB:CC:00:00:01", "IPAddress": "192.168.1.12", "InterfaceName": "vap5g0priv0"},
                {"Name": "Tel invité", "DeviceType": "Mobile Android", "Active": true, "PhysAddress": "AA:BB:CC:00:00:02", "InterfaceName": "vap2g0guest0"}
            ],
            "eth": [
                {"Name": "NAS", "DeviceType": "NAS", "Active": true, "PhysAddress": "AA:BB:CC:00:00:03", "InterfaceName": "ETH1"},
                {"Name": "Fixe", "DeviceType": "SAH HGW Phone", "Active": true, "PhysAddress": "AA:BB:CC:00:00:04"}
            ]}}})),
            ("NMC", "getWANStatus") => answer(json!({"result": {"status": true, "data": {"LinkState": "up", "ConnectionState": "Bound"}}})),
            (_, "get") => answer(json!({"result": {"status": {"Enable": service == "NMC.Wifi"}}})),
            (_, "set") => {
                kept.borrow_mut().1.push(format!("{service} {}", v["parameters"]));
                answer(json!({"result": {"status": true}}))
            }
            _ => panic!("{service}.{method}"),
        }
    });
    me
}

fn open(ip: &str, password: &str) -> Livebox {
    testing::open(json!({"host": ip}), Some(json!({"password": password})))
}

#[test]
fn the_phones_the_connection_and_the_wifi() {
    testing::reset();
    let told = livebox("192.168.1.1", "secret", "iPhone-Emma");
    let l = open("192.168.1.1", "secret");
    let s = testing::check(&l, MANIFEST);
    let mut all: Vec<&str> = s.keys().map(String::as_str).collect();
    all.sort_unstable();
    assert_eq!(all, ["guest_wifi", "online", "who:aa:bb:cc:00:00:01", "wifi"], "neither the guest, nor the NAS, nor the handset");
    assert_eq!(
        (&s["online"]["code"], &s["wifi"]["on"], &s["guest_wifi"]["on"], &s["who:aa:bb:cc:00:00:01"]["presence"]),
        (&json!("yes"), &json!(true), &json!(false), &json!(true))
    );
    let on = State::from_iter([("on".to_string(), json!(true))]);
    l.act("guest_wifi", "generic.switch", "set", &on).unwrap();
    assert_eq!(told.borrow().1, [r#"NMC.Guest {"Enable":true}"#]);
    assert!(l.act("online", "generic.switch", "set", &on).is_err());
}

#[test]
fn a_session_that_expired_is_opened_again_and_a_wrong_password_is_told() {
    testing::reset();
    let told = livebox("192.168.1.1", "secret", "iPhone");
    let l = open("192.168.1.1", "secret");
    l.describe().unwrap();
    told.borrow_mut().0 = "another".into();
    assert!(!l.read().unwrap().is_empty());
    assert!(matches!(open("192.168.1.1", "wrong").describe().err(), Some(Error::Invalid(m)) if m == "the Livebox refuses the password"));
}

#[test]
fn found_without_its_password() {
    testing::reset();
    livebox("192.168.1.1", "secret", "iPhone");
    let f = Livebox::identify("192.168.1.1", None).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref()), ("Livebox 7", Some("SN1")));
    testing::answer("POST", "http://192.168.1.2/ws", 404, "");
    assert!(Livebox::identify("192.168.1.2", None).is_none());
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    livebox("192.168.1.1", "first-secret", "iPhone-Emma");
    livebox("192.168.2.1", "second-secret", "Pixel-Paul");
    let names = |l: &Livebox| format!("{:?}{}", l.describe().unwrap().devices, l.diagnostic().unwrap());
    let a = names(&open("192.168.1.1", "first-secret"));
    testing::swap_store(Default::default());
    let b = names(&open("192.168.2.1", "second-secret"));
    assert!(a.contains("Emma") && !a.contains("Paul") && b.contains("Paul") && !b.contains("Emma"));
    assert!(!a.contains("-secret") && !b.contains("-secret"), "no password");
}
