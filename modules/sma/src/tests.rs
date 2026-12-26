#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{host, serde_json, testing};
use modbus::bench;
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// The web page of an inverter; the logins it had.
fn page(ip: &str, password: &'static str, serial: &'static str, values: Value) -> Rc<RefCell<Vec<Value>>> {
    let logins = Rc::new(RefCell::new(vec![]));
    let kept = Rc::clone(&logins);
    let json_ = |v: Value| host::Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() };
    let base = format!("https://{ip}/dyn/");
    testing::respond("POST", &format!("{base}login.json"), move |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        let right = v["pass"] == password;
        kept.borrow_mut().push(v);
        json_(json!({"result": {"sid": if right { json!(format!("sid{serial}")) } else { Value::Null }}}))
    });
    testing::respond("POST", &format!("{base}getValues.json"), move |_, _| json_(json!({"err": 401})));
    testing::respond("POST", &format!("{base}getValues.json?sid=sid{serial}"), move |_, _| json_(json!({"result": {"0199-xxxxx385": values}})));
    testing::answer("POST", &format!("{base}logout.json"), 200, "{}");
    logins
}

fn day(serial: &str, name: &str) -> Value {
    json!({
        "6800_00A21E00": {"1": [{"val": serial}]}, "6800_10821E00": {"1": [{"val": name}]},
        "6100_40263F00": {"1": [{"val": 2460}]}, "6400_00262200": {"1": [{"val": 9_120}]}, "6400_00260100": {"1": [{"val": 12_345_678}]},
        "6100_00464800": {"1": [{"val": 23_410}]}, "6100_00465700": {"1": [{"val": 5_001}]}, "6102_40633E00": {"1": [{"val": 412}]},
        "6380_40251E00": {"1": [{"val": 1300}, {"val": 1290}]},
        "6100_40463600": {"1": [{"val": 1800}]}, "6100_40463700": {"1": [{"val": 0}]}, "6400_00462400": {"1": [{"val": 8_000_000}]}, "6400_00462500": {"1": [{"val": 3_000_000}]},
        "6100_00295A00": {"1": [{"val": null}]}
    })
}

fn source(ip: &str, password: Option<&str>) -> Sma {
    testing::open(json!({"host": ip}), password.map(|p| json!({"password": p})))
}

#[test]
fn the_web_page_with_a_meter() {
    testing::reset();
    let logins = page("192.168.1.70", "secret", "300100200", day("300100200", "Sunny Boy 3.6"));
    let s = source("192.168.1.70", Some("secret"));
    let d = s.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref(), d.devices.len()), ("SMA Sunny Boy 3.6", Some("300100200"), 2));
    let v = testing::check(&s, MANIFEST);
    assert_eq!(
        Value::Object(v["inverter"].clone()),
        json!({"power": 2460.0, "energy_today": 9.12, "energy_total": 12345.678, "voltage": 234.1, "frequency": 50.01, "temperature": 41.2, "panels": 2})
    );
    assert_eq!(Value::Object(v["meter"].clone()), json!({"power": -1800.0, "energy_in": 3000.0, "energy_out": 8000.0}));
    assert_eq!(logins.borrow().len(), 1);
    // A restart keeps the session, the end gives it back.
    let again = source("192.168.1.70", Some("secret"));
    again.read().unwrap();
    assert_eq!(logins.borrow().len(), 1);
    again.close();
    assert!(testing::requests().last().unwrap().ends_with("logout.json?sid=sid300100200"));
}

#[test]
fn a_wrong_password_is_tried_once_for_each_right() {
    testing::reset();
    let logins = page("192.168.1.70", "secret", "300100200", json!({}));
    let s = source("192.168.1.70", Some("nope"));
    assert!(matches!(s.describe(), Err(Error::Invalid(_))) && matches!(s.read(), Err(Error::Invalid(_))));
    assert_eq!(logins.borrow().iter().map(|l| l["right"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["usr", "istl"]);
}

fn hybrid(serial: u32) -> bench::Device {
    let mut d = bench::Device::default();
    let nothing = u32::MAX;
    for (address, value) in [
        (30051, 8009),
        (30057, serial),
        (30773, 1500),
        (30961, i32::MIN as u32),
        (30775, 500),
        (30529, 5_000_000),
        (30535, 4_000),
        (30783, 23_000),
        (30803, nothing),
        (30953, 350),
        (30865, 0),
        (30867, 100),
        (30581, 1_000_000),
        (30583, 2_000_000),
        (30845, 64),
        (31393, 1000),
        (31395, 0),
    ] {
        d.u32(UNIT, address, value);
    }
    d
}

fn serve(list: Vec<(&'static str, bench::Device)>) {
    let list = RefCell::new(list);
    testing::answer_sent(move |s, q| {
        let at = testing::subscribed()[s as usize - 1].clone();
        list.borrow_mut().iter_mut().find(|(ip, _)| at == format!("tcp://{ip}:502")).map(|(_, d)| d.tcp(q)).unwrap_or_default()
    });
}

#[test]
fn a_hybrid_by_modbus() {
    testing::reset();
    serve(vec![("192.168.1.71", hybrid(1_900_000_001))]);
    let s = source("192.168.1.71", None);
    let v = testing::check(&s, MANIFEST);
    assert_eq!(Value::Object(v["inverter"].clone()), json!({"power": 1500.0, "energy_today": 4.0, "energy_total": 5000.0, "voltage": 230.0, "temperature": 35.0, "panels": 1}));
    assert_eq!((&v["battery"]["power"], &v["battery"]["soc"], &v["meter"]["power"]), (&json!(1000.0), &json!(64), &json!(-100.0)));
    assert_eq!(Sma::identify("192.168.1.71", None).unwrap().device_id.as_deref(), Some("1900000001"));
}

#[test]
fn nothing_of_another_installation() {
    testing::reset();
    serve(vec![("192.168.1.71", hybrid(1)), ("192.168.7.71", hybrid(2))]);
    page("192.168.1.70", "one", "11", day("11", "SB"));
    page("192.168.7.70", "two", "22", day("22", "STP"));
    let id = |s: Sma| s.describe().unwrap().identity.unwrap();
    assert_eq!((id(source("192.168.1.71", None)), id(source("192.168.7.71", None))), ("1".into(), "2".into()));
    // Each source has a store of its own.
    assert_eq!(id(source("192.168.1.70", Some("one"))), "11");
    testing::swap_store(Default::default());
    assert_eq!(id(source("192.168.7.70", Some("two"))), "22");
    testing::swap_store(Default::default());
    assert!(source("192.168.7.70", Some("one")).describe().is_err());
}

#[test]
fn not_an_sma() {
    testing::reset();
    let mut d = bench::Device::default();
    d.zero(UNIT, 30000, 100);
    serve(vec![("192.168.1.72", d)]);
    assert!(Sma::identify("192.168.1.72", None).is_none());
}
