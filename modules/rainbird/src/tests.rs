use super::*;
use breezone_module_sdk::testing;
use std::collections::HashMap;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const AT: &str = "http://192.168.1.70/stick";

type Asked = Rc<RefCell<Vec<String>>>;

/// A controller that answers the commands given; the others are refused (NACK).
fn controller(password: &'static str, answers: &[(&str, &str)]) -> (RainBird, Asked) {
    testing::reset();
    testing::set_now(1_000_000);
    let answers: HashMap<String, String> = answers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let asked = Asked::default();
    let log = Rc::clone(&asked);
    testing::respond("POST", AT, move |_, body| {
        let reply = |status, body| host::Answer { status, headers: vec![], body };
        let Ok(q) = seal::open(body, password) else { return reply(403, vec![]) };
        let result = if q["method"] == "getWifiParams" {
            json!({"macAddress": "4C:A1:61:00:11:22"})
        } else {
            let data = q["params"]["data"].as_str().unwrap().to_string();
            assert_eq!(q["params"]["length"].as_u64().unwrap() as usize, data.len() / 2, "{data}");
            log.borrow_mut().push(data.clone());
            json!({"length": 1, "data": answers.get(&data).cloned().unwrap_or_else(|| format!("00{}02", &data[..2]))})
        };
        reply(200, seal::seal(&json!({"jsonrpc": "2.0", "result": result, "id": q["id"]}).to_string(), password).unwrap())
    });
    (testing::open(json!({"host": "192.168.1.70"}), Some(json!({"password": "secret"}))), asked)
}

/// An ESP-TM2 with zones 1, 2, 3 and 9; zone 2 is being watered.
const TM2: &[(&str, &str)] =
    &[("02", "8200050209"), ("0300", "830007010000"), ("3F00", "BF0002000000"), ("3E", "BE01"), ("36", "B60002"), ("39000906", "0139"), ("40", "0140"), ("370005", "0137")];

fn set(r: &RainBird, zone: &str, on: bool) {
    r.act(zone, "generic.switch", "set", json!({"on": on}).as_object().unwrap()).unwrap();
}

#[test]
fn zones_rain_and_delay() {
    let (r, _) = controller("secret", TM2);
    let d = r.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("Rain Bird ESP-TM2", Some("rainbird-4ca161001122")));
    assert_eq!(d.devices.iter().map(|d| d.reference.as_str()).collect::<Vec<_>>(), ["zone1", "zone2", "zone3", "zone9", "rain", "delay"]);
    let all = testing::check(&r, MANIFEST);
    assert_eq!((&all["zone1"]["on"], &all["zone2"]["on"], &all["rain"]["code"], &all["delay"]["value"]), (&json!(false), &json!(true), &json!("yes"), &json!(2)));
}

#[test]
fn a_controller_without_sensor_nor_delay() {
    let (r, _) = controller("secret", &TM2[..3]);
    assert_eq!(r.describe().unwrap().devices.len(), 4);
    assert_eq!(testing::check(&r, MANIFEST).len(), 4);
}

#[test]
fn a_zone_is_watered_for_the_time_set_and_told_at_once() {
    let (r, asked) = controller("secret", TM2);
    set(&r, "zone9", true);
    assert_eq!(asked.borrow().last().unwrap(), "39000906", "6 minutes unless told");
    // The controller still says zone 2.
    let on: Vec<String> = r.read().unwrap().into_iter().filter(|(_, s)| s.get("on") == Some(&json!(true))).map(|(z, _)| z).collect();
    assert_eq!(on, ["zone9"]);
    testing::set_now(1_000_031);
    assert_eq!(r.read().unwrap()[1].1["on"], json!(true), "then what it says is believed");
    assert!(r.act("zone4", "generic.switch", "set", json!({"on": true}).as_object().unwrap()).is_err(), "no such zone");
}

#[test]
fn stopping_a_zone_already_stopped_does_not_end_another() {
    let (r, asked) = controller("secret", TM2);
    set(&r, "zone1", false);
    assert!(!asked.borrow().contains(&"40".to_string()));
    set(&r, "zone2", false);
    assert_eq!(asked.borrow().last().unwrap(), "40");
}

#[test]
fn a_wrong_password_is_not_tried_again() {
    let (r, asked) = controller("other", TM2);
    assert!(matches!(r.read(), Err(Error::Invalid(_))));
    let after = testing::requests().len();
    assert!(r.read().is_err());
    assert_eq!((testing::requests().len(), asked.borrow().len()), (after, 0));
}

#[test]
fn a_busy_controller_is_asked_once_more() {
    let (r, _) = controller("secret", TM2);
    let tries = Rc::new(Cell::new(0));
    let n = Rc::clone(&tries);
    testing::respond("POST", AT, move |_, _| {
        n.set(n.get() + 1);
        host::Answer { status: 503, headers: vec![], body: vec![] }
    });
    assert!(matches!(r.read(), Err(Error::Unreachable(_))));
    assert_eq!(tries.get(), 2);
}

#[test]
fn a_mask_of_zones() {
    assert_eq!(zones(0, "FF000000"), (1..=8).collect::<Vec<_>>());
    assert_eq!(zones(1, "01000080"), [33, 64]);
    assert_eq!(zones(0, ""), Vec::<u16>::new());
}

#[test]
fn a_text_of_whole_blocks_is_not_padded() {
    for (len, sealed) in [(15, 16), (16, 16), (17, 32)] {
        let text = format!("\"{}\"", "a".repeat(len - 2));
        let out = seal::seal(&text, "secret").unwrap();
        assert_eq!(out.len(), 48 + sealed, "{len}");
        assert_eq!(seal::open(&out, "secret").unwrap(), json!("a".repeat(len - 2)));
    }
}

#[test]
fn a_controller_out_of_reach_is_not_an_unknown_zone() {
    let (r, _) = controller("other", TM2);
    let on = json!({"on": true}).as_object().cloned().unwrap();
    assert!(matches!(r.act("zone3", "generic.switch", "set", &on), Err(Error::Invalid(m)) if m.contains("mot de passe")));
    let (r, _) = controller("secret", TM2);
    assert!(matches!(r.act("zone4", "generic.switch", "set", &on), Err(Error::Invalid(m)) if m.contains("unknown zone")));
}
