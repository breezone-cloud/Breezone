use super::*;
use breezone_module_sdk::testing;
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// A spa: buttons, water, target; it keeps what it was asked.
fn spa(host_: &str, uid: &'static str, buttons: u8, water: u8, target: u8) -> Rc<RefCell<Vec<String>>> {
    let asked = Rc::new(RefCell::new(vec![]));
    let kept = Rc::clone(&asked);
    let state = Cell::new((buttons, target));
    testing::respond_exchange(&format!("tcp://{host_}:8990"), move |line| {
        let v: Value = serde_json::from_slice(line).unwrap();
        let data = v["data"].as_str().unwrap().to_string();
        let answer = if v["type"] == 3 {
            json!({"ip": "x", "uid": uid, "dtype": "spa"}).to_string()
        } else {
            let (b, t) = state.get();
            let order = &data[..data.len() - 2];
            assert_eq!(data, with_checksum(order));
            if order != STATUS {
                kept.borrow_mut().push(order.to_string());
            }
            let bit = BUTTONS.iter().map(|(_, _, o, bit)| (*o, *bit)).chain([HEATER]).find(|(o, _)| *o == order);
            state.set((bit.map_or(b, |(_, bit)| b ^ 1 << bit), order.strip_prefix(TARGET).map_or(t, |h| u8::from_str_radix(h, 16).unwrap())));
            let (b, t) = state.get();
            format!("FFFF110F01{b:02X}00{water:02X}00000000808080{t:02X}000012")
        };
        format!("{}\n", json!({"sid": v["sid"], "result": "ok", "type": 2, "data": answer})).into_bytes()
    });
    asked
}

fn source(host_: &str) -> IntexSpa {
    testing::open(json!({"host": host_}), None)
}

fn set(s: &IntexSpa, reference: &str, v: Value) {
    s.act(reference, "t", "set", v.as_object().unwrap()).unwrap();
}

#[test]
fn the_checksum() {
    // As the Intex app sends it.
    assert_eq!(with_checksum(STATUS), "8888060FEE0F01DA");
    assert_eq!(Spa::parse("FFFF110F010700220000000080808022000012"), Some(Spa { buttons: 7, water: 0x22, target: 0x22 }));
    assert_eq!(Spa::parse("FFFF"), None);
}

#[test]
fn reads_the_spa() {
    testing::reset();
    spa("10.0.8.50", "u1", 0b111, 30, 36);
    let s = testing::check(&source("10.0.8.50"), MANIFEST);
    assert_eq!(s["water"], json!({"on": true, "mode": "heating", "setpoint": 36.0, "room_temp": 30.0, "demand": true}).as_object().unwrap().clone());
    assert_eq!((s["power"]["on"].clone(), s["filter"]["on"].clone(), s["bubbles"]["on"].clone()), (json!(true), json!(true), json!(false)));
    // In °F, with an error in place of the water temperature.
    spa("10.0.8.51", "u2", 1, 194, 104);
    let s = testing::check(&source("10.0.8.51"), MANIFEST);
    assert_eq!((s["water"]["setpoint"].clone(), s["water"].get("room_temp"), s["error"]["text"].clone()), (json!(40.0), None, json!("E94")));
}

#[test]
fn a_button_is_pressed_only_when_needed() {
    testing::reset();
    let asked = spa("10.0.8.52", "u1", 0, 20, 30);
    let s = source("10.0.8.52");
    // The spa is off: turned on first.
    set(&s, "bubbles", json!({"on": true}));
    set(&s, "bubbles", json!({"on": true}));
    set(&s, "water", json!({"on": true, "setpoint": 37.4}));
    set(&s, "water", json!({"mode": "stop"}));
    set(&s, "jets", json!({"on": false}));
    assert_eq!(*asked.borrow(), ["8888060F014000", "8888060F010400", "8888050F0C25", "8888060F010010", "8888060F010010"]);
}

#[test]
fn each_installation_has_its_own_spa() {
    testing::reset();
    let (first, second) = (spa("10.0.8.53", "u1", 1, 20, 30), spa("10.0.8.54", "u2", 1, 25, 30));
    let (a, b) = (source("10.0.8.53"), source("10.0.8.54"));
    assert_eq!((a.describe().unwrap().identity.unwrap(), b.describe().unwrap().identity.unwrap()), ("intex-u1".into(), "intex-u2".into()));
    set(&a, "jets", json!({"on": true}));
    assert_eq!((first.borrow().len(), second.borrow().len()), (1, 0));
    assert_eq!(b.read().unwrap()[0].1["room_temp"], 25.0);
}
