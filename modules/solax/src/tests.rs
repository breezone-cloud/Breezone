use super::*;
use breezone_module_sdk::testing;
use modbus::bench::field;

const MANIFEST: &str = include_str!("../manifest.json");
const URL: &str = "http://192.168.1.80/";

fn list(kind: u64, len: usize, values: &[(usize, i64)]) -> Value {
    let mut data = vec![0i64; len];
    for (i, v) in values {
        // As the dongle writes them: sixteen bits without a sign.
        data[*i] = if *v < 0 { v + 65_536 } else { *v };
    }
    json!({"sn": "SWXXXXXXXX", "ver": "3.006.04", "type": kind, "data": data, "information": [10.0, 14, "H34A10XXXXXXXX", 8, 1.2]})
}

fn open() -> Solax {
    testing::open(json!({"host": "192.168.1.80"}), Some(json!({"password": "SWXXXXXXXX"})))
}

fn start() {
    testing::reset();
    testing::set_now(1_766_800_000);
}

#[test]
fn a_three_phase_hybrid() {
    start();
    let v = list(
        14,
        300,
        &[
            (0, 2331),
            (6, 800),
            (10, 5400),
            (12, 61),
            (14, 3290),
            (11, 5100),
            (13, 40),
            (15, 2040),
            (16, 5001),
            (34, -1500),
            (35, -1),
            (41, 2300),
            (54, 38),
            (80, 1234),
            (81, 1),
            (82, 187),
            (86, 500),
            (88, 900),
            (103, 77),
        ],
    );
    testing::respond("POST", URL, move |headers, body| {
        assert_eq!(body, b"optType=ReadRealTimeData&pwd=SWXXXXXXXX");
        assert!(headers.contains(&("X-Forwarded-For", "5.8.8.8")));
        host::Answer { status: 200, body: v.to_string().into_bytes(), headers: vec![] }
    });
    let me = open();
    assert_eq!(me.describe().unwrap().identity.as_deref(), Some("H34A10XXXXXXXX"));
    let s = testing::check(&me, MANIFEST);
    let v = |r: &str, k: &str| field(&s, r, k).clone();
    assert_eq!((v("inverter", "power"), v("inverter", "energy_today"), v("inverter", "energy_total")), (json!(5330.0), json!(18.7), json!(6677.0)));
    assert_eq!((v("pv:1", "voltage"), v("pv:1", "current"), v("pv:2", "power")), (json!(540.0), json!(6.1), json!(2040.0)));
    assert_eq!((v("meter", "power"), v("meter", "energy_in"), v("meter", "energy_out")), (json!(1500.0), json!(9.0), json!(5.0)));
    assert_eq!((v("battery", "power"), v("battery", "soc")), (json!(2300.0), json!(77)));
}

#[test]
fn an_old_dongle_takes_the_parameters_in_the_address() {
    start();
    testing::answer("POST", URL, 200, "");
    let v = list(4, 200, &[(0, 2300), (2, 1450), (3, 3000), (5, 50), (7, 1500), (9, 5000), (11, 4000), (13, 62), (48, 1200), (50, 700), (52, 800)]);
    testing::answer("POST", "http://192.168.1.80/?optType=ReadRealTimeData&pwd=SWXXXXXXXX", 200, v.to_string());
    let me = open();
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "inverter", "power"), field(&s, "meter", "power")), (&json!(1450.0), &json!(-1200.0)));
    assert!(!s.contains_key("battery"));
    let before = testing::requests().len();
    me.read().unwrap();
    assert_eq!(testing::requests().len() - before, 1, "the way that works is kept");
}

#[test]
fn what_it_cannot_read_is_said() {
    start();
    testing::answer("POST", URL, 200, list(99, 200, &[]).to_string());
    assert!(matches!(open().read(), Err(Error::Unsupported(_))));
    start();
    testing::answer("POST", URL, 200, "");
    testing::answer("POST", "http://192.168.1.80/?optType=ReadRealTimeData&pwd=SWXXXXXXXX", 200, "");
    assert!(matches!(open().read(), Err(Error::Invalid(_))));
}

#[test]
fn every_map_stays_in_its_list() {
    for m in MAPS {
        let len = if m.batteries.is_empty() { 100 } else { 200 };
        let a = Answer::new(&list(m.types[0], len, &[])).unwrap();
        assert_eq!(a.plant().inverters[0].panels.len(), m.panels.len(), "{}", m.name);
    }
}
