use super::*;
use breezone_module_sdk::testing;
use modbus::bench::{field, Device};
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// Puts values by the numbers of the document.
struct Doc<'a>(&'a mut Device, u8);

impl Doc<'_> {
    fn none(&mut self, number: u16, count: u16) {
        self.0.put(self.1, number - 1, &vec![0xffff; count.into()]);
    }
    fn put(&mut self, number: u16, values: &[u16]) {
        self.0.put(self.1, number - 1, values);
    }
    fn wide(&mut self, number: u16, value: i32) {
        self.0.u32_low(self.1, number - 1, value as u32);
    }
}

fn serve(device: Device) -> Rc<RefCell<Device>> {
    testing::reset();
    testing::set_now(1_766_800_000);
    let shared = Rc::new(RefCell::new(device));
    let answers = Rc::clone(&shared);
    testing::answer_sent(move |_, request| answers.borrow_mut().tcp(request));
    shared
}

/// A hybrid inverter whose panels give 4 200 W: 1 500 to the battery, 700 to the grid.
fn hybrid_of(d: &mut Device, unit: u8) {
    d.text(unit, 4989, "A2212345678", 10);
    let mut p = Doc(d, unit);
    p.put(5000, &[0x0e03, 100]);
    p.none(5008, 12);
    p.put(5008, &[415]);
    p.put(5011, &[4205, 62, 3980, 41]);
    p.put(5019, &[2342]);
    p.wide(5017, 4200);
    p.put(5242, &[5001]);
    p.none(13000, 12);
    p.put(13001, &[0b11]);
    p.put(13002, &[213]);
    p.wide(13003, 123_456);
    p.wide(13010, 700);
    p.put(13020, &[2300]);
    p.none(13022, 26);
    p.put(13022, &[1500, 612]);
    p.wide(13037, 45_678);
    p.wide(13046, 98_765);
    p.put(5639, &[960]);
    p.put(MIN_SOC, &[100]);
}

#[test]
fn a_hybrid_inverter_and_its_battery() {
    let mut d = Device::default();
    hybrid_of(&mut d, 1);
    let shared = serve(d);
    let me: Sungrow = testing::open(json!({"host": "192.168.1.30"}), None);
    let about = me.describe().unwrap();
    assert_eq!((about.model.as_str(), about.identity.as_deref()), ("Sungrow SH10RT", Some("A2212345678")));
    let s = testing::check(&me, MANIFEST);
    let v = |r: &str, k: &str| field(&s, r, k).clone();
    assert_eq!((v("inverter", "power"), v("inverter", "energy_today"), v("inverter", "energy_total")), (json!(4200.0), json!(21.3), json!(12_345.6)));
    assert_eq!((v("inverter", "frequency"), v("inverter", "temperature"), v("inverter", "panels")), (json!(50.01), json!(41.5), json!(2)));
    assert_eq!((v("pv:1", "power"), v("pv:2", "voltage")), (json!(2607.1), json!(398.0)));
    assert_eq!((v("meter", "power"), v("meter", "energy_in"), v("meter", "energy_out")), (json!(-700.0), json!(4567.8), json!(9876.5)));
    assert_eq!((v("battery", "power"), v("battery", "soc"), v("battery", "capacity")), (json!(1500.0), json!(61), json!(9.6)));

    // The flows say it gives; then a firmware that signs it.
    Doc(&mut shared.borrow_mut(), 1).put(13001, &[0b101]);
    assert_eq!(field(&me.read().unwrap().into_iter().collect(), "battery", "power"), &json!(-1500.0));
    Doc(&mut shared.borrow_mut(), 1).wide(5214, -900);
    assert_eq!(field(&me.read().unwrap().into_iter().collect(), "battery", "power"), &json!(900.0));

    me.act("battery/reserve", "generic.number", "set", json!({"value": 25}).as_object().unwrap()).unwrap();
    assert_eq!(shared.borrow().regs[&(1, MIN_SOC - 1)], 250);
    assert!(me.act("battery/reserve", "generic.number", "set", json!({"value": 90}).as_object().unwrap()).is_err());
}

#[test]
fn a_string_inverter_with_and_without_a_meter() {
    let mut d = Device::default();
    d.text(1, 4989, "B1234567890", 10);
    let mut p = Doc(&mut d, 1);
    p.put(5000, &[0x2606, 50]);
    p.none(5003, 34);
    p.put(5003, &[85]);
    p.wide(5004, 3210);
    p.put(5011, &[3500, 50]);
    p.put(5019, &[2310]);
    p.wide(5031, 1720);
    p.put(5036, &[500]);
    p.none(5083, 18);
    let shared = serve(d);
    let me: Sungrow = testing::open(json!({"host": "192.168.1.30"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "inverter", "power"), field(&s, "inverter", "energy_total"), s.len()), (&json!(1720.0), &json!(3210.0), 2));

    let mut device = shared.borrow_mut();
    let mut p = Doc(&mut device, 1);
    p.wide(5144, 32_107);
    p.wide(5083, -640);
    p.wide(5085, -640);
    p.wide(5095, 5000);
    p.wide(5099, 7000);
    drop(device);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "meter", "power"), field(&s, "meter", "energy_in"), field(&s, "meter", "power_a")), (&json!(-640.0), &json!(700.0), &Value::Null));
    assert_eq!(field(&s, "inverter", "energy_total"), &json!(3210.7));
}

#[test]
fn two_inverters_and_what_is_not_one() {
    let mut d = Device::default();
    hybrid_of(&mut d, 1);
    hybrid_of(&mut d, 2);
    let shared = serve(d);
    let me: Sungrow = testing::open(json!({"host": "192.168.1.30", "unit": "1, 2"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "u2.battery", "soc"), field(&s, "u2.pv:1", "inverter")), (&json!(61), &json!("u2.inverter")));
    me.act("u2.battery/reserve", "generic.number", "set", json!({"value": 20}).as_object().unwrap()).unwrap();
    assert_eq!(shared.borrow().regs[&(2, MIN_SOC - 1)], 200);

    assert_eq!(Sungrow::identify("192.168.1.30", None).unwrap().device_id.as_deref(), Some("A2212345678"));
    let mut d = Device::default();
    d.zero(1, 4989, 20);
    serve(d);
    assert!(Sungrow::identify("192.168.1.31", None).is_none());
    assert_eq!(model_of(0x0eff, "A2212345678"), Some(("0x0EFF".into(), true)));
    assert_eq!(model_of(0x0eff, ""), None);
}
