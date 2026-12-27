use super::*;
use breezone_module_sdk::testing;
use modbus::bench::{field, Device};
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn station() -> Device {
    let mut d = Device::default();
    d.zero(1, ABOUT.0, ABOUT.1);
    d.put(1, 0, &[MAGIC]);
    d.text(1, at(40004), "HagerEnergy GmbH", 16);
    d.text(1, at(40020), "S10 E", 16);
    d.text(1, at(40036), "S10-431720001234", 16);
    d.text(1, at(40052), "S10_2023_026", 16);
    d.zero(1, VALUES.0, VALUES.1);
    let mut w = |n: u16, v: i32| d.u32_low(1, at(n), v as u32);
    w(40068, 6000);
    w(40070, 2000);
    w(40072, 1500);
    w(40074, -2500);
    d.put(1, at(40083), &[78]);
    d.put(1, at(40096), &[560, 540, 0, 535, 555, 0, 3000, 3000, 0]);
    d
}

fn serve(device: Device) -> Rc<RefCell<Device>> {
    testing::reset();
    testing::set_now(1_766_800_000);
    let shared = Rc::new(RefCell::new(device));
    let answers = Rc::clone(&shared);
    testing::answer_sent(move |_, request| answers.borrow_mut().tcp(request));
    shared
}

#[test]
fn a_station() {
    let shared = serve(station());
    let me: E3dc = testing::open(json!({"host": "192.168.1.60"}), None);
    let about = me.describe().unwrap();
    assert_eq!((about.model.as_str(), about.identity.as_deref(), about.firmware.as_deref()), ("E3/DC S10 E", Some("S10-431720001234"), Some("S10_2023_026")));
    testing::set_now(1_766_800_600);
    let s = testing::check(&me, MANIFEST);
    let v = |r: &str, k: &str| field(&s, r, k).clone();
    assert_eq!((v("inverter", "power"), v("inverter", "energy_today")), (json!(6000.0), json!(1.0)));
    assert_eq!((v("pv:1", "voltage"), v("pv:1", "current"), v("pv:1", "power")), (json!(560.0), json!(5.35), json!(3000.0)));
    assert_eq!((v("meter", "power"), v("meter", "energy_in")), (json!(-2500.0), Value::Null));
    assert_eq!((v("battery", "power"), v("battery", "soc"), v("battery", "status")), (json!(2000.0), json!(78), json!("charging")));

    // Another inverter, once seen, stays at night.
    shared.borrow_mut().u32_low(1, at(40076), (-800i32) as u32);
    assert_eq!(field(&testing::check(&me, MANIFEST), "inverter:2", "power"), &json!(800.0));
    shared.borrow_mut().u32_low(1, at(40076), 0);
    assert_eq!(field(&testing::check(&me, MANIFEST), "inverter:2", "power"), &json!(0.0));
}

#[test]
fn only_an_e3dc_is_recognised() {
    serve(station());
    assert_eq!(E3dc::identify("192.168.1.60", None).unwrap().model, "E3/DC S10 E");
    let mut d = station();
    d.put(1, 0, &[0x5375]);
    serve(d);
    assert!(E3dc::identify("192.168.1.60", None).is_none());
    let me: E3dc = testing::open(json!({"host": "192.168.1.60"}), None);
    assert!(matches!(me.describe(), Err(Error::Unsupported(_))));
}
