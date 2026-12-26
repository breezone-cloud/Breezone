#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn frame(command: &str, data: &[u8]) -> Vec<u8> {
    let len = 13 + data.len() + 3;
    [format!("APS11{len:04}{command}").as_bytes(), data, b"END\n"].concat()
}

/// A gateway with a DS3 (two panels) and a QS1 (four), the second one asleep.
fn gateway(id: &'static str, watts: u16) {
    testing::answer_sent(move |_, q| {
        let q = String::from_utf8_lossy(q).into_owned();
        let whole = if q == ecu::ECU_QUERY {
            let mut d = [id.as_bytes(), b"01"].concat();
            for v in [12_345u32, 456, 321] {
                d.extend(v.to_be_bytes());
            }
            d.extend([0; 13]);
            d.extend(b"012ECU_B_1.2.24012Europe/Paris");
            frame("0001", &d)
        } else {
            assert_eq!(q, ecu::inverter_query(id));
            let mut d = b"0001".to_vec();
            d.extend([0, 2, 0x20, 0x26, 6, 0x15, 0x12, 0, 0]);
            let inverter = |uid: &[u8], on: u8, kind: &[u8], values: &[u16]| [uid, &[on], kind, &values.iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<_>>()].concat();
            d.extend(inverter(&[0x70, 0x30, 0, 1, 0x23, 0x45], 1, b"01", &[501, 141, watts, 231, 130, 0]));
            d.extend(inverter(&[0x80, 0x10, 0, 0, 0, 2], 0, b"03", &[0, 0, 9, 0, 9, 9, 9]));
            frame("0002", &d)
        };
        // In two pieces, as the network may bring them.
        let (a, b) = whole.split_at(7);
        vec![a.to_vec(), b.to_vec()]
    });
}

#[test]
fn an_ecu_with_its_panels() {
    testing::reset();
    testing::set_now(1_781_524_800);
    gateway("216300012345", 120);
    let a: ApSystems = testing::open(json!({"host": "192.168.1.40"}), None);
    let d = a.describe().unwrap();
    assert_eq!((d.model.as_str(), d.firmware.as_deref(), d.identity.as_deref()), ("APsystems ECU-B", Some("ECU_B_1.2.24"), Some("216300012345")));
    let s = testing::check(&a, MANIFEST);
    assert_eq!(
        Value::Object(s["inverter"].clone()),
        json!({"power": 456.0, "energy_today": 3.21, "energy_total": 1234.5, "panels": 6, "frequency": 50.1, "voltage": 231.0, "temperature": 41.0})
    );
    assert_eq!((&s["pv:703000012345:1"]["power"], &s["pv:703000012345:2"]["power"], &s["pv:801000000002:4"]["power"]), (&json!(120.0), &json!(130.0), &json!(0.0)));
    assert_eq!(testing::subscribed().len(), 2, "asked once for all of this");
    // Half an hour at 120 W, seen every five minutes.
    for n in 1..=6 {
        testing::set_now(1_781_524_800 + 300 * n);
        a.read().unwrap();
    }
    let s = testing::check(&a, MANIFEST);
    assert_eq!(s["pv:703000012345:1"]["energy_today"], 0.06);
    // The next day.
    testing::set_now(1_781_524_800 + 86_400);
    assert_eq!(testing::check(&a, MANIFEST)["pv:703000012345:1"]["energy_today"], 0.0);
    assert!(a.act("on", "generic.switch", "set", &State::from_iter([("on".to_string(), json!(true))])).is_err());
}

fn ez1_at(ip: &str, id: &str) {
    let ok = |data: Value| json!({"data": data, "message": "SUCCESS", "deviceId": id});
    let at = |path: &str| format!("http://{ip}:8050/{path}");
    testing::answer_json("GET", &at("getDeviceInfo"), &ok(json!({"deviceId": id, "devVer": "EZ1 1.7.0", "ssid": "home", "ipAddr": ip, "minPower": "30", "maxPower": "800"})));
    testing::answer_json("GET", &at("getOutputData"), &ok(json!({"p1": 210, "e1": 0.42, "te1": 12.5, "p2": 190, "e2": 0.38, "te2": 11.5})));
    testing::answer_json("GET", &at("getOnOff"), &ok(json!({"status": "0"})));
    testing::answer_json("GET", &at("getMaxPower"), &ok(json!({"maxPower": "600"})));
    testing::answer_json("GET", &at("setMaxPower"), &ok(json!({"maxPower": "400"})));
    testing::answer_json("GET", &at("setOnOff"), &ok(json!({"status": "1"})));
}

#[test]
fn an_ez1() {
    testing::reset();
    ez1_at("192.168.1.41", "E07000000001");
    let a: ApSystems = testing::open(json!({"host": "192.168.1.41"}), None);
    let s = testing::check(&a, MANIFEST);
    assert_eq!(Value::Object(s["inverter"].clone()), json!({"power": 400.0, "energy_today": 0.8, "energy_total": 24.0, "panels": 2}));
    assert_eq!((&s["on"]["on"], &s["max_power"]["value"], &s["max_power"]["max"]), (&json!(true), &json!(600.0), &json!(800.0)));
    let set = |r: &str, t: &str, k: &str, v: Value| a.act(r, t, "set", &State::from_iter([(k.to_string(), v)]));
    set("max_power", "generic.number", "value", json!(400)).unwrap();
    set("on", "generic.switch", "on", json!(false)).unwrap();
    assert!(set("max_power", "generic.number", "value", json!(900)).is_err());
    let r = testing::requests();
    assert_eq!(&r[r.len() - 2..], ["GET http://192.168.1.41:8050/setMaxPower?p=400", "GET http://192.168.1.41:8050/setOnOff?status=1"]);
    assert_eq!(ApSystems::identify("192.168.1.41", None).unwrap().device_id.as_deref(), Some("E07000000001"));
}

#[test]
fn nothing_of_another_installation() {
    testing::reset();
    ez1_at("192.168.1.41", "E07000000001");
    ez1_at("192.168.7.41", "E07000000002");
    let id = |ip: &str| testing::open::<ApSystems>(json!({"host": ip}), None).describe().unwrap().identity;
    assert_eq!((id("192.168.1.41").as_deref(), id("192.168.7.41").as_deref()), (Some("E07000000001"), Some("E07000000002")));
}

#[test]
fn what_is_not_apsystems_is_left_alone() {
    testing::reset();
    testing::answer_sent(|_, _| vec![vec![0xa5, 0x17, 0, 0x10, 0x45]]);
    assert!(ApSystems::identify("192.168.1.50", None).is_none());
    assert!(ecu::take(&mut b"APS110006".to_vec()).is_err());
    assert_eq!(ecu::take(&mut b"AP".to_vec()).unwrap(), None);
    let a: ApSystems = testing::open(json!({"host": "192.168.1.50"}), None);
    assert!(matches!(a.describe(), Err(Error::Unreachable(m)) if m.contains("local mode")));
}
