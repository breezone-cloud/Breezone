#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{json, testing, Header};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

type Told = Rc<RefCell<Vec<String>>>;

/// A box, and what it was told (its logins and its changes).
fn bbox(at: &'static str, password: &'static str, phone: &'static str) -> Told {
    let told = Told::default();
    let answer = |status: u16, v: Value| host::Answer { status, headers: vec![], body: v.to_string().into_bytes() };
    let api = format!("https://{at}/api/v1/");
    let kept = Rc::clone(&told);
    testing::respond("POST", &format!("{api}login"), move |_, body| {
        let body = String::from_utf8_lossy(body).into_owned();
        kept.borrow_mut().push("login".into());
        if body != format!("password={password}&remember=1") {
            return host::Answer { status: 401, headers: vec![], body: vec![] };
        }
        host::Answer { status: 200, headers: vec![Header { name: "Set-Cookie".into(), value: format!("BBOX_ID={at}; Path=/; HttpOnly") }], body: b"[]".to_vec() }
    });
    let routes = [
        ("device", json!([{"device": {"modelname": "F@st5688b", "serialnumber": at, "main": {"version": "24.0.12"}}}])),
        ("wan/ip", json!([{"wan": {"ip": {"state": "Up"}}}])),
        ("wan/ip/stats", json!([{"wan": {"ip": {"stats": {"rx": {"bandwidth": 12500}, "tx": {"bandwidth": 3250}}}}}])),
        ("wireless", json!([{"wireless": {"radio": {"24": {"enable": 1}, "5": {"enable": 0}, "guest": {"enable": 0}}}}])),
        ("device/token", json!([{"device": {"token": "t/1"}}])),
        (
            "hosts",
            json!([{"hosts": {"list": [
                {"hostname": phone, "macaddress": "aa:bb:cc:00:00:01", "ipaddress": "192.168.1.12", "active": 1, "devicetype": "Phone"},
                {"hostname": "NAS", "macaddress": "aa:bb:cc:00:00:03", "ipaddress": "192.168.1.20", "active": 1, "devicetype": "Device"}
            ]}}]),
        ),
    ];
    for (route, v) in routes {
        testing::respond("GET", &format!("{api}{route}"), move |headers, _| {
            let logged = headers.iter().any(|(k, c)| *k == "Cookie" && *c == format!("BBOX_ID={at}"));
            answer(if logged { 200 } else { 401 }, if logged { v.clone() } else { Value::Null })
        });
    }
    let kept = Rc::clone(&told);
    for route in ["wireless/24", "wireless/5", "wireless/guestenable"] {
        let kept = Rc::clone(&kept);
        testing::respond("PUT", &format!("{api}{route}?btoken=t%2F1"), move |_, body| {
            kept.borrow_mut().push(format!("{route} {}", String::from_utf8_lossy(body)));
            answer(200, Value::Null)
        });
    }
    told
}

fn open(host_: Option<&str>, password: &str) -> Bbox {
    testing::open(json!({"host": host_}), Some(json!({"password": password})))
}

#[test]
fn the_phones_the_connection_and_the_wifi() {
    testing::reset();
    let told = bbox("mabbox.bytel.fr", "secret", "iPhone-Emma");
    let b = open(None, "secret");
    assert_eq!(b.describe().unwrap().model, "Bbox (F@st5688b)");
    let s = testing::check(&b, MANIFEST);
    let mut all: Vec<&str> = s.keys().map(String::as_str).collect();
    all.sort_unstable();
    assert_eq!(all, ["download", "guest_wifi", "online", "upload", "who:aa:bb:cc:00:00:01", "wifi"]);
    assert_eq!((&s["download"]["value"], &s["wifi"]["on"], &s["who:aa:bb:cc:00:00:01"]["presence"]), (&json!(12.5), &json!(true), &json!(true)));
    let on = State::from_iter([("on".to_string(), json!(true))]);
    b.act("guest_wifi", "generic.switch", "set", &on).unwrap();
    b.act("wifi", "generic.switch", "set", &on).unwrap();
    assert_eq!(*told.borrow(), ["login", "wireless/guestenable enable=1", "wireless/24 radio.enable=1", "wireless/5 radio.enable=1"]);
}

#[test]
fn a_refused_password_is_not_tried_again() {
    testing::reset();
    let told = bbox("mabbox.bytel.fr", "secret", "x");
    let b = open(None, "nope");
    assert!(matches!(b.describe(), Err(Error::Invalid(_))) && matches!(b.read(), Err(Error::Invalid(_))));
    assert_eq!(told.borrow().len(), 1);
    testing::reset();
    testing::set_now(1_000);
    testing::answer("POST", "login", 429, "");
    let b = open(None, "secret");
    assert!(b.read().is_err() && b.read().is_err());
    assert_eq!(testing::requests().len(), 1, "a locked box is left alone");
}

#[test]
fn nothing_of_another_installation() {
    testing::reset();
    bbox("192.168.1.254", "one", "iPhone-Emma");
    bbox("192.168.7.254", "two", "Pixel-Paul");
    let names = |b: &Bbox| b.describe().unwrap().devices.into_iter().map(|d| d.name).filter(|n| n.contains('-')).collect::<Vec<_>>();
    let (a, b) = (open(Some("192.168.1.254"), "one"), open(Some("192.168.7.254"), "two"));
    assert!(names(&a).contains(&"iPhone-Emma".to_string()) && !names(&a).contains(&"Pixel-Paul".to_string()));
    testing::swap_store(Default::default());
    assert!(names(&b).contains(&"Pixel-Paul".to_string()));
    assert!(open(Some("192.168.7.254"), "one").describe().is_err());
}
