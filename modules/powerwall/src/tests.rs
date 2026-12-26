#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{testing, Header};
use std::rc::Rc;

const API: &str = "https://192.0.2.20/api";

fn reply(status: u16, v: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

/// A Gateway whose session is the number of the sign-in.
fn gateway() -> (Powerwall, Rc<RefCell<u32>>) {
    testing::reset();
    let session = Rc::new(RefCell::new(0));
    let s = Rc::clone(&session);
    testing::respond("POST", &format!("{API}/login/Basic"), move |_, body| {
        if !String::from_utf8_lossy(body).contains(r#""password":"ABCDE""#) {
            return reply(401, &json!({"code": 401, "error": "bad credentials"}));
        }
        *s.borrow_mut() += 1;
        host::Answer { headers: vec![Header { name: "Set-Cookie".into(), value: format!("AuthCookie=s{}; Path=/", s.borrow()) }], ..reply(200, &json!({"token": "t"})) }
    });
    for (path, v) in [
        (
            "meters/aggregates",
            json!({
                "site": {"instant_power": -18.0, "energy_exported": 1_000_000.0, "energy_imported": 15_614_764.69},
                "battery": {"instant_power": -2300.0, "energy_exported": 5.0, "energy_imported": 6.0},
                "load": {"instant_power": 812.4, "energy_imported": 4.0},
                "solar": {"instant_power": 3130.0, "energy_exported": 9_000_000.0}
            }),
        ),
        ("system_status", json!({"nominal_full_pack_energy": 13_520})),
        ("system_status/soe", json!({"percentage": 53.123})),
        ("system_status/grid_status", json!({"grid_status": "SystemGridConnected"})),
        ("status", json!({"din": "1152100-00-E--TG000", "version": "23.44.0"})),
    ] {
        let s = Rc::clone(&session);
        testing::respond("GET", &format!("{API}/{path}"), move |headers, _| {
            if headers.contains(&("Cookie", format!("AuthCookie=s{}", s.borrow()).as_str())) {
                reply(200, &v)
            } else {
                reply(403, &json!({"error": "access denied"}))
            }
        });
    }
    (Powerwall::open(json!({"host": "192.0.2.20"}), Some(json!({"password": "ABCDE"}))).unwrap(), session)
}

#[test]
fn a_powerwall_tells_the_energy_of_the_home() {
    let (p, session) = gateway();
    let s = testing::check(&p, include_str!("../manifest.json"));
    assert_eq!(s["battery"], state(&[("soc", json!(51)), ("status", json!("charging")), ("power", json!(2300.0)), ("capacity", json!(13.5))]));
    assert_eq!(s["grid"], state(&[("power", json!(-18.0)), ("energy_in", json!(15614.76)), ("energy_out", json!(1000.0))]));
    assert_eq!((&s["home"]["power"], &s["solar"]["power"], &s["on_grid"]["code"]), (&json!(812.0), &json!(3130.0), &json!("yes")));
    assert_eq!(*session.borrow(), 1, "one session for all");
    // Ended by the Gateway: signed in again.
    *session.borrow_mut() += 10;
    p.read().unwrap();
    assert_eq!(*session.borrow(), 12);
}

#[test]
fn a_wrong_password_and_the_network_scan() {
    gateway();
    let wrong = Powerwall::open(json!({"host": "192.0.2.20"}), Some(json!({"password": "no"}))).unwrap();
    assert!(matches!(wrong.read(), Err(Error::Invalid(m)) if m == REFUSED));
    *wrong.cookies.borrow_mut() = None;
    assert_eq!(Powerwall::probe("192.0.2.20").as_deref(), Some("Tesla Powerwall"));
    testing::answer("GET", "https://192.0.2.21/api/meters/aggregates", 404, "");
    assert_eq!(Powerwall::probe("192.0.2.21"), None);
}
