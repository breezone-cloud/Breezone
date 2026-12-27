use super::*;
use breezone_module_sdk::testing;
use modbus::bench::{field, Device};
use std::cell::RefCell;

const MANIFEST: &str = include_str!("../manifest.json");

fn put(d: &mut Device, straight: bool, address: u16, value: f32) {
    if straight {
        d.u32(UNIT, address, value.to_bits());
    } else {
        d.f32_low(UNIT, address, value);
    }
}

fn plenticore(battery: bool, straight: bool) -> Device {
    let mut d = Device::default();
    d.put(UNIT, ORDER, &[u16::from(straight)]);
    d.text(UNIT, 14, "90342KXU0001H", 8);
    d.put(UNIT, STRINGS, &[2]);
    d.text(UNIT, 768, "PLENTICORE plus", 32);
    d.text(UNIT, 800, "10.0", 32);
    for (at, count) in [RUNNING, METERED, INPUTS, YIELD] {
        d.zero(UNIT, at, count);
    }
    let mut f = |a: u16, v: f32| put(&mut d, straight, a, v);
    f(98, 41.2);
    f(100, 5200.0);
    f(152, 50.02);
    f(158, 231.4);
    f(172, 5000.0);
    f(224, -1500.0);
    f(230, 232.0);
    f(234, -400.0);
    f(244, 100.0);
    f(252, -1800.0);
    f(258, 6.1);
    f(260, 2700.0);
    f(266, 442.6);
    f(268, 5.4);
    f(270, 2500.0);
    f(276, 463.0);
    f(320, 12_345_678.0);
    f(322, 18_400.0);
    if battery {
        f(210, 64.0);
        f(216, 210.0);
        d.put(UNIT, 582, &[(-1250i16) as u16]);
        put(&mut d, straight, 1068, 10_240.0);
    }
    d
}

fn serve(device: Device) {
    testing::reset();
    testing::set_now(1_766_800_000);
    let device = RefCell::new(device);
    testing::answer_sent(move |_, request| device.borrow_mut().tcp(request));
}

#[test]
fn a_plenticore_in_both_orders() {
    for straight in [false, true] {
        serve(plenticore(true, straight));
        let me: Kostal = testing::open(json!({"host": "192.168.1.50"}), None);
        let about = me.describe().unwrap();
        assert_eq!((about.model.as_str(), about.identity.as_deref()), ("Kostal PLENTICORE plus 10.0", Some("90342KXU0001H")));
        assert_eq!(testing::subscribed(), ["tcp://192.168.1.50:1502"]);
        let s = testing::check(&me, MANIFEST);
        let v = |r: &str, k: &str| field(&s, r, k).clone();
        assert_eq!((v("inverter", "power"), v("inverter", "energy_today"), v("inverter", "temperature")), (json!(5200.0), json!(18.4), json!(41.2)));
        assert_eq!((v("pv:1", "power"), v("pv:2", "voltage"), v("inverter", "panels")), (json!(2700.0), json!(463.0), json!(2)));
        assert_eq!((v("meter", "power"), v("meter", "power_c"), v("meter", "voltage")), (json!(-1800.0), json!(100.0), json!(232.0)));
        assert_eq!((v("battery", "power"), v("battery", "soc"), v("battery", "capacity")), (json!(1250.0), json!(64), json!(10.24)));
    }
}

#[test]
fn without_a_battery_and_what_is_not_one() {
    serve(plenticore(false, false));
    let me: Kostal = testing::open(json!({"host": "192.168.1.50"}), None);
    assert!(!testing::check(&me, MANIFEST).contains_key("battery"));
    assert_eq!(Kostal::identify("192.168.1.50", None).unwrap().device_id.as_deref(), Some("90342KXU0001H"));
    let mut d = Device::default();
    d.text(UNIT, 768, "Other", 64);
    serve(d);
    assert!(Kostal::identify("192.168.1.51", None).is_none());
    let me: Kostal = testing::open(json!({"host": "192.168.1.51"}), None);
    assert!(matches!(me.describe(), Err(Error::Unsupported(_))));
}
