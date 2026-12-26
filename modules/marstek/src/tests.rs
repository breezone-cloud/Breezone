#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

type Told = Rc<RefCell<Vec<Value>>>;

/// Batteries by address: (ip, mac, charge). Those with `old` know neither the meter nor the power
/// of the battery.
fn batteries(list: &'static [(&'static str, &'static str, i64, bool)]) -> Told {
    let told = Told::default();
    let kept = Rc::clone(&told);
    testing::answer_sent(move |s, data| {
        let at = testing::subscribed()[s as usize - 1].clone();
        let (_, mac, soc, old) = *list.iter().find(|(ip, ..)| at == format!("udp://{ip}:30000")).unwrap();
        let q: Value = serde_json::from_slice(data).unwrap();
        let result = match q["method"].as_str().unwrap() {
            "Marstek.GetDevice" => json!({"device": if old { "VenusE" } else { "VenusE 3.0" }, "ver": if old { 154 } else { 1512 }, "ble_mac": mac, "wifi_mac": "aabbccddeeff"}),
            "ES.GetStatus" if old => json!({"bat_soc": soc, "bat_cap": 5120, "pv_power": 0, "ongrid_power": -800, "offgrid_power": 0}),
            "ES.GetStatus" => json!({"bat_soc": soc, "bat_cap": 5120, "bat_power": -600, "pv_power": 0, "ongrid_power": 590, "offgrid_power": 65526}),
            "ES.GetMode" => json!({"mode": "Auto", "bat_soc": soc}),
            "EM.GetStatus" => json!({"ct_state": 1, "a_power": 120, "b_power": 0, "c_power": 0, "total_power": 120, "input_energy": 12_345_670, "output_energy": 50_000}),
            "ES.SetMode" => {
                kept.borrow_mut().push(q["params"]["config"].clone());
                json!({"set_result": true})
            }
            _ => return vec![json!({"id": q["id"], "error": {"code": -32601, "message": "Method not found"}}).to_string().into_bytes()],
        };
        // A late answer to another question first.
        vec![br#"{"id": 9999, "result": {}}"#.to_vec(), json!({"id": q["id"], "src": format!("VenusE 3.0-{mac}"), "result": result}).to_string().into_bytes()]
    });
    told
}

fn source(ip: &str) -> Marstek {
    testing::open(json!({"host": ip}), None)
}

#[test]
fn a_battery_its_meter_and_its_modes() {
    testing::reset();
    let told = batteries(&[("192.168.1.30", "24:21:5E:DB:17:8F", 55, false)]);
    let m = source("192.168.1.30");
    let d = m.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref(), d.devices.len()), ("Marstek Venus E 3.0", Some("24215edb178f"), 4));
    let s = testing::check(&m, MANIFEST);
    assert_eq!(Value::Object(s["battery"].clone()), json!({"soc": 55, "status": "discharging", "power": -600.0, "output_power": 580.0, "capacity": 5.12}));
    assert_eq!(Value::Object(s["meter"].clone()), json!({"power": 120.0, "energy_in": 1234.567, "energy_out": 5.0}));
    assert_eq!(s["mode"]["value"], "Autoconsommation");
    let set = |r: &str, t: &str, v: Value| m.act(r, t, "set", &State::from_iter([("value".to_string(), v)]));
    set("forced", "generic.number", json!(1500)).unwrap();
    set("mode", "generic.select", json!("Autoconsommation")).unwrap();
    assert!(set("mode", "generic.select", json!("Manuel")).is_err() && set("forced", "generic.number", json!(9000)).is_err());
    assert_eq!(
        *told.borrow(),
        [json!({"mode": "Passive", "passive_cfg": {"power": -1500.0, "cd_time": 14400}}), json!({"mode": "Auto", "auto_cfg": {"enable": 1}})],
        "charging is negative for Marstek"
    );
    assert!(testing::waited_ms() >= 2000, "a pause between two questions");
}

#[test]
fn an_older_battery_without_a_meter() {
    testing::reset();
    batteries(&[("192.168.1.31", "24215edb1790", 12, true)]);
    let m = source("192.168.1.31");
    let s = testing::check(&m, MANIFEST);
    assert_eq!((&s["battery"]["power"], &s["battery"]["status"]), (&json!(800.0), &json!("charging")));
    assert!(!s.contains_key("meter"));
}

#[test]
fn found_by_its_answer_to_the_search() {
    testing::reset();
    let reply = json!({"id": 1, "src": "VenusD-24215edb1791", "result": {"device": "VenusD", "ver": 150}}).to_string();
    let hex: String = reply.bytes().map(|b| format!("{b:02x}")).collect();
    let f = Marstek::identify("192.168.1.32", Some(&json!({"udp": {"port": 30000, "reply": hex}}))).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref()), ("Marstek Venus D", Some("24215edb1791")));
    assert!(testing::sent().is_empty());
}

#[test]
fn nothing_of_another_installation() {
    testing::reset();
    batteries(&[("192.168.1.30", "24215edb178f", 55, false), ("192.168.7.30", "24215edb0000", 90, false)]);
    let (a, b) = (source("192.168.1.30"), source("192.168.7.30"));
    assert_eq!((testing::check(&a, MANIFEST)["battery"]["soc"].clone(), testing::check(&b, MANIFEST)["battery"]["soc"].clone()), (json!(55), json!(90)));
    let wrong: Marstek = testing::open(json!({"host": "192.168.7.30", "device_id": "24215edb178f"}), None);
    assert!(matches!(wrong.describe(), Err(Error::Invalid(_))));
}
