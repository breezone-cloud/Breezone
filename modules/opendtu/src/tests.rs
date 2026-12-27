use super::*;
use breezone_module_sdk::testing;
use modbus::bench::field;

const MANIFEST: &str = include_str!("../manifest.json");
const ALL: &str = "http://192.168.1.90/api/livedata/status";

fn q(v: f64, u: &str) -> Value {
    json!({"v": v, "u": u, "d": 1})
}

fn hms(awake: bool) -> Value {
    json!({
        "serial": "116183000001", "name": "Garage", "order": 0, "data_age": 3, "poll_enabled": true,
        "reachable": awake, "producing": awake, "limit_relative": 100.0, "limit_absolute": 800.0,
        "AC": {"0": {"Power": q(612.4, "W"), "Voltage": q(233.1, "V"), "Current": q(2.6, "A"), "Frequency": q(50.01, "Hz")}},
        "DC": {
            "0": {"name": {"u": "Sud"}, "Power": q(320.0, "W"), "Voltage": q(33.2, "V"), "Current": q(9.6, "A"), "YieldDay": q(1520.0, "Wh"), "YieldTotal": q(812.5, "kWh")},
            "1": {"name": {"u": ""}, "Power": q(310.0, "W"), "Voltage": q(33.0, "V"), "Current": q(9.4, "A"), "YieldDay": q(1480.0, "Wh"), "YieldTotal": q(799.5, "kWh")}
        },
        "INV": {"0": {"Temperature": q(36.4, "°C"), "Efficiency": q(97.2, "%")}}
    })
}

fn start(awake: bool) {
    testing::reset();
    testing::set_now(1_766_800_000);
    let total = json!({"Power": q(612.4, "W"), "YieldDay": q(3000.0, "Wh"), "YieldTotal": q(1612.0, "kWh")});
    testing::answer_json("GET", ALL, &json!({"inverters": [{"serial": "116183000001", "name": "Garage", "reachable": awake}], "total": total}));
    testing::answer_json("GET", &format!("{ALL}?inv=116183000001"), &json!({"inverters": [hms(awake)], "total": total}));
}

#[test]
fn an_inverter_and_its_panels() {
    start(true);
    let me: OpenDtu = testing::open(json!({"host": "192.168.1.90"}), None);
    let s = testing::check(&me, MANIFEST);
    let v = |r: &str, k: &str| field(&s, r, k).clone();
    let i = "inverter:116183000001";
    assert_eq!((v(i, "power"), v(i, "energy_today"), v(i, "energy_total"), v(i, "temperature")), (json!(612.4), json!(3.0), json!(1612.0), json!(36.4)));
    assert_eq!((v("pv:116183000001:1", "power"), v("pv:116183000001:1", "energy_today"), v("pv:116183000001:2", "inverter")), (json!(320.0), json!(1.52), json!(i)));
    assert_eq!(me.describe().unwrap().devices[1].name, "Garage Sud");
    assert_eq!(s.len(), 3, "no limit without the password");
    assert_eq!(OpenDtu::identify("192.168.1.90", None).unwrap().model, "OpenDTU");

    start(false);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, i, "power"), field(&s, i, "energy_today"), field(&s, "pv:116183000001:1", "power")), (&json!(0.0), &json!(3.0), &json!(0.0)));
}

#[test]
fn the_limit_with_the_password() {
    start(true);
    testing::respond("POST", "http://192.168.1.90/api/limit/config", |headers, body| {
        assert!(headers.contains(&("Authorization", "Basic YWRtaW46c2VjcmV0")));
        let body = String::from_utf8_lossy(body).to_string();
        assert!(body.starts_with("data=%7B") && body.contains("%22limit%5Ftype%22%3A1") && body.contains("116183000001"), "{body}");
        host::Answer { status: 200, body: br#"{"type":"success","message":"Settings saved!"}"#.to_vec(), headers: vec![] }
    });
    let me: OpenDtu = testing::open(json!({"host": "192.168.1.90"}), Some(json!({"password": "secret"})));
    let s = testing::check(&me, MANIFEST);
    assert_eq!(field(&s, "inverter:116183000001/limit", "value"), &json!(100.0));
    let set = |v: Value| me.act("inverter:116183000001/limit", "generic.number", "set", json!({ "value": v }).as_object().unwrap());
    set(json!(40)).unwrap();
    assert!(set(json!(140)).is_err());
    start(true);
    testing::answer("POST", "http://192.168.1.90/api/limit/config", 401, "");
    assert!(matches!(set(json!(40)), Err(Error::Invalid(_))));
}

#[test]
fn an_older_version_gives_everything_at_once() {
    testing::reset();
    testing::answer_json("GET", ALL, &json!({"inverters": [hms(true)], "total": {}}));
    let me: OpenDtu = testing::open(json!({"host": "192.168.1.90"}), None);
    assert_eq!(testing::check(&me, MANIFEST).len(), 3);
    assert_eq!(testing::requests().len(), 2, "one to describe, one to read");
}
