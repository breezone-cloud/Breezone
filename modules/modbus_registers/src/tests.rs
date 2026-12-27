#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;
use modbus::bench;
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn serve(list: Vec<(&'static str, bench::Device)>) -> Rc<RefCell<Vec<(&'static str, bench::Device)>>> {
    let list = Rc::new(RefCell::new(list));
    let kept = Rc::clone(&list);
    testing::answer_sent(move |s, q| {
        let at = testing::subscribed()[s as usize - 1].clone();
        kept.borrow_mut().iter_mut().find(|(ip, _)| at == format!("tcp://{ip}:502")).map(|(_, d)| d.tcp(q)).unwrap_or_default()
    });
    list
}

const LIST: &str = "Ballon, 100, int16, 0.1, °C\nConsigne, h210, uint16, 0.1, °C, 5..30, write; Pompe, c12, écriture\nDéfaut, h40.3\nVanne, h40.1, write\nPuissance, i300, int32, swap, kW, x0.001\nPorte, d7";

fn heat_pump() -> bench::Device {
    let mut d = bench::Device::default();
    d.put(1, 100, &[(-55i16) as u16]);
    d.put(1, 210, &[215]);
    d.put(1, 12, &[1]);
    d.put(1, 40, &[0b1001]);
    d.u32_low(1, 300, 1_250);
    d.put(1, 7, &[0]);
    d
}

#[test]
fn the_registers_listed() {
    testing::reset();
    let devices = serve(vec![("192.168.1.90", heat_pump())]);
    let m: Modbus = testing::open(json!({"host": "192.168.1.90", "registers": LIST}), None);
    let s = testing::check(&m, MANIFEST);
    assert_eq!(Value::Object(s["h100"].clone()), json!({"value": -5.5, "unit": "°C"}));
    assert_eq!(Value::Object(s["h210"].clone()), json!({"value": 21.5, "unit": "°C", "min": 5.0, "max": 30.0, "step": 0.1}));
    assert_eq!(
        (&s["c12"]["on"], &s["h40.3"]["code"], &s["h40.1"]["on"], &s["i300"]["power"], &s["d7"]["code"]),
        (&json!(true), &json!("yes"), &json!(false), &json!(1250.0), &json!("no"))
    );
    let act = |r: &str, t: &str, k: &str, v: Value| m.act(r, t, "set", &State::from_iter([(k.to_string(), v)]));
    act("h210", "generic.number", "value", json!(19.5)).unwrap();
    act("c12", "generic.switch", "on", json!(false)).unwrap();
    act("h40.1", "generic.switch", "on", json!(true)).unwrap();
    assert!(act("h210", "generic.number", "value", json!(60)).is_err() && act("h100", "generic.number", "value", json!(1)).is_err());
    let d = &devices.borrow()[0].1;
    assert_eq!((d.regs[&(1, 210)], d.regs[&(1, 12)], d.regs[&(1, 40)]), (195, 0, 0b1011));
}

#[test]
fn a_meter_behind_a_gateway() {
    testing::reset();
    let mut d = bench::Device::default();
    d.zero(4, 0, 0x50);
    for (address, v) in [(0u16, 231.2f32), (0x0c, 400.0), (0x0e, 300.0), (0x10, -900.0), (0x34, -200.0), (0x48, 1234.5), (0x4a, 67.25)] {
        d.u32(4, address, v.to_bits());
    }
    serve(vec![("192.168.1.91", d)]);
    let m: Modbus = testing::open(json!({"host": "192.168.1.91", "unit": "4", "model": "sdm630"}), None);
    let s = testing::check(&m, MANIFEST);
    assert_eq!(
        Value::Object(s["meter"].clone()),
        json!({"power": -200.0, "power_a": 400.0, "power_b": 300.0, "power_c": -900.0, "voltage": 231.2, "energy_in": 1234.5, "energy_out": 67.25})
    );
}

#[test]
fn a_mistake_is_told_with_its_line() {
    testing::reset();
    let refused = |list: &str| match Modbus::open(json!({"host": "192.168.1.90", "registers": list}), None) {
        Err(Error::Invalid(m)) => m,
        _ => panic!("{list}"),
    };
    assert!(refused("A, 70000").starts_with("« A, 70000 »"));
    for wrong in ["", "Seul", "A, 5, write", "A, i5, 0..9, write", "A, 5; B, h5", "A, 5.16", "A, 5, 0", "A, 65535, int32", "A, 5.1, int32"] {
        refused(wrong);
    }
    // A register the device does not have is told by its name.
    serve(vec![("192.168.1.90", heat_pump())]);
    let m: Modbus = testing::open(json!({"host": "192.168.1.90", "registers": "Inconnu, 5000"}), None);
    assert!(matches!(m.describe(), Err(Error::Invalid(m)) if m.contains("Inconnu")));
}

#[test]
fn values_go_there_and_back() {
    for (kind, v) in [("int16", -12.0), ("uint32", 70_000.0), ("int32, swap", -70_000.0), ("float32", 2.5), ("float32, swap", -2.5), ("int64", -5e9), ("uint64, swap", 5e9)] {
        let l = &line::parse(&format!("A, 5, {kind}")).unwrap()[0];
        assert_eq!(l.decode(&l.encode(v)), v, "{kind}");
    }
}

#[test]
fn a_value_the_register_cannot_hold_is_refused() {
    testing::reset();
    let mut d = bench::Device::default();
    d.put(1, 5, &[7]);
    d.put(1, 6, &[7]);
    let devices = serve(vec![("192.168.1.90", d)]);
    let list = "A, 5, uint16, -10..100000, write; B, 6, int16, 0.1, -5000..5000, write";
    let m: Modbus = testing::open(json!({"host": "192.168.1.90", "registers": list}), None);
    let set = |r: &str, v: f64| m.act(r, "generic.number", "set", &State::from_iter([("value".to_string(), json!(v))]));
    for (r, v) in [("h5", 70_000.0), ("h5", -1.0), ("h6", 4_000.0), ("h6", -4_000.0)] {
        assert!(matches!(set(r, v), Err(Error::Invalid(_))), "{r} {v}");
    }
    assert_eq!((devices.borrow()[0].1.regs[&(1, 5)], devices.borrow()[0].1.regs[&(1, 6)]), (7, 7), "nothing is written");
    set("h5", 65_535.0).unwrap();
    set("h6", -3_276.8).unwrap();
    assert_eq!((devices.borrow()[0].1.regs[&(1, 5)], devices.borrow()[0].1.regs[&(1, 6)]), (65_535, 0x8000));
    let shown = m.read().unwrap();
    assert_eq!((&shown[0].1["min"], &shown[0].1["max"]), (&json!(0.0), &json!(65_535.0)));
}

#[test]
fn nothing_of_another_installation() {
    testing::reset();
    let mut other = heat_pump();
    other.put(1, 100, &[400]);
    let devices = serve(vec![("192.168.1.90", heat_pump()), ("192.168.7.90", other)]);
    let of = |ip: &str| testing::open::<Modbus>(json!({"host": ip, "registers": "Ballon, 100, int16, 0.1; Pompe, c12, write"}), None);
    let (a, b) = (of("192.168.1.90"), of("192.168.7.90"));
    assert_eq!((a.read().unwrap()[0].1["value"].clone(), b.read().unwrap()[0].1["value"].clone()), (json!(-5.5), json!(40.0)));
    b.act("c12", "generic.switch", "set", &State::from_iter([("on".to_string(), json!(false))])).unwrap();
    assert_eq!((devices.borrow()[0].1.regs[&(1, 12)], devices.borrow()[1].1.regs[&(1, 12)]), (1, 0));
}
