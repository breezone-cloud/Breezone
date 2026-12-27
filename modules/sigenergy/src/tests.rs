use super::*;
use breezone_module_sdk::testing;
use modbus::bench::{field, Device};
use std::cell::RefCell;

const MANIFEST: &str = include_str!("../manifest.json");

fn station(battery: bool) -> Device {
    let mut d = Device::default();
    d.text(1, 30500, "SigenStor EC 8.0 TP", 15);
    d.text(1, 30515, "110A118B0028", 10);
    d.zero(1, OUTPUT.0, OUTPUT.1);
    d.put(1, 31002, &[4998, 387]);
    d.u32(1, 31011, 23_310);
    d.zero(1, STRINGS.0, STRINGS.1);
    d.put(1, 31025, &[2, 2, 4100, 550, 3900, 310]);
    d.zero(PLANT, GRID.0, GRID.1);
    d.u32(PLANT, 30005, (-1200i32) as u32);
    d.put(PLANT, 30014, &[873]);
    d.u32(PLANT, 30035, 3450);
    d.u32(PLANT, 30037, 1800);
    d.zero(PLANT, 30052, 6);
    d.u32(PLANT, 30052, (-1200i32) as u32);
    d.u32(PLANT, 30083, if battery { 1612 } else { 0 });
    d.zero(PLANT, 30088, 4);
    d.u32(PLANT, 30090, 1_234_567);
    d.zero(PLANT, 30216, 8);
    d.u32(PLANT, 30218, 45_600);
    d.u32(PLANT, 30222, 78_900);
    d.u32(PLANT, 30272, 1550);
    d
}

fn serve(device: Device) {
    testing::reset();
    testing::set_now(1_766_800_000);
    let device = RefCell::new(device);
    testing::answer_sent(move |_, request| device.borrow_mut().tcp(request));
}

#[test]
fn a_whole_installation() {
    serve(station(true));
    let me: Sigenergy = testing::open(json!({"host": "192.168.1.40"}), None);
    let about = me.describe().unwrap();
    assert_eq!((about.model.as_str(), about.identity.as_deref()), ("SigenStor EC 8.0 TP", Some("110A118B0028")));
    let s = testing::check(&me, MANIFEST);
    let v = |r: &str, k: &str| field(&s, r, k).clone();
    assert_eq!((v("inverter", "power"), v("inverter", "energy_today"), v("inverter", "energy_total")), (json!(3450.0), json!(15.5), json!(12_345.67)));
    assert_eq!((v("inverter", "voltage"), v("inverter", "temperature"), v("inverter", "frequency")), (json!(233.1), json!(38.7), json!(49.98)));
    assert_eq!((v("pv:1", "power"), v("pv:2", "current")), (json!(2255.0), json!(3.1)));
    assert_eq!((v("meter", "power"), v("meter", "energy_in"), v("meter", "energy_out"), v("meter", "power_a")), (json!(-1200.0), json!(456.0), json!(789.0), Value::Null));
    assert_eq!((v("battery", "soc"), v("battery", "power"), v("battery", "capacity")), (json!(87), json!(1800.0), json!(16.12)));
}

#[test]
fn without_a_battery_and_two_inverters() {
    let mut d = station(false);
    for (address, value) in d.regs.clone().into_iter().filter(|((u, _), _)| *u == 1).map(|((_, a), v)| (a, v)) {
        d.put(2, address, &[value]);
    }
    serve(d);
    let me: Sigenergy = testing::open(json!({"host": "192.168.1.40", "unit": "1, 2"}), None);
    let s = testing::check(&me, MANIFEST);
    assert!(!s.contains_key("battery"));
    assert_eq!((field(&s, "inverter", "power"), field(&s, "inverter:2", "power"), field(&s, "pv:2:1", "inverter")), (&json!(3464.0), &json!(3464.0), &json!("inverter:2")));
    assert_eq!(Sigenergy::identify("192.168.1.40", None).unwrap().device_id.as_deref(), Some("110A118B0028"));

    let mut d = Device::default();
    d.text(1, 30500, "SUN2000", 25);
    serve(d);
    assert!(Sigenergy::identify("192.168.1.41", None).is_none());
}
