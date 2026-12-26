use super::*;
use breezone_module_sdk::testing;
use modbus::bench::{field, Device};
use std::cell::RefCell;

const MANIFEST: &str = include_str!("../manifest.json");

/// A single-phase inverter with two strings: gives 2 950 W, its panels 3 100.
fn inverter(d: &mut Device, unit: u8, model: &str, serial: &str) {
    d.text(unit, 30000, model, 15);
    d.text(unit, 30015, serial, 10);
    d.put(unit, STRINGS_COUNT, &[2]);
    d.put(unit, STRINGS, &[3805, 512, 3750, 307]);
    d.zero(unit, VALUES.0, VALUES.1);
    d.u32(unit, 32064, 3100);
    d.put(unit, 32066, &[2315]);
    d.u32(unit, 32080, 2950);
    d.put(unit, 32085, &[5000, 9860, 423, 5000, 0x0200]);
    d.u32(unit, TOTAL, 1_234_567);
    d.u32(unit, TODAY, 1234);
    // Neither a meter nor a battery: the registers are there, at zero.
    d.zero(unit, METER.0, METER.1);
    d.zero(unit, BATTERY.0, BATTERY.1);
}

/// A three-phase meter that gives 800 W to the grid.
fn meter(d: &mut Device, unit: u8) {
    d.put(unit, 37100, &[1]);
    d.u32(unit, 37101, 2320);
    d.u32(unit, 37113, 800);
    d.u32(unit, 37119, 55_550);
    d.u32(unit, 37121, 120_025);
    d.put(unit, 37125, &[1]);
    d.u32(unit, 37132, 900);
    d.u32(unit, 37134, (-300i32) as u32);
    d.u32(unit, 37136, 200);
}

/// A 10 kWh battery at 54.3 %, with this power (positive when it charges).
fn battery(d: &mut Device, unit: u8, power: i32, mode: u16) {
    d.u32(unit, 37758, 10_000);
    d.put(unit, 37760, &[543, 0, 2]);
    d.u32(unit, 37765, power as u32);
    d.put(unit, MODE, &[mode]);
}

/// Only port `port` answers.
fn serve(device: Device, port: u16) -> Rc<RefCell<Device>> {
    testing::reset();
    let shared = Rc::new(RefCell::new(device));
    let answers = Rc::clone(&shared);
    testing::answer_sent(move |s, request| {
        let to = testing::subscribed()[s as usize - 1].clone();
        if to.ends_with(&format!(":{port}")) {
            answers.borrow_mut().tcp(request)
        } else {
            vec![]
        }
    });
    shared
}

#[test]
fn an_inverter_alone_found_at_its_unit() {
    let mut d = Device::default();
    inverter(&mut d, 100, "SUN2000-6KTL-L1", "HV1234567890");
    serve(d, 502);
    let me: Huawei = testing::open(json!({"host": "192.168.1.70"}), None);
    let described = me.describe().unwrap();
    assert_eq!((described.model.as_str(), described.identity.as_deref(), described.devices.len()), ("Huawei SUN2000-6KTL-L1", Some("HV1234567890"), 3));
    let s = testing::check(&me, MANIFEST);
    let v = |k: &str| field(&s, "inverter", k).clone();
    assert_eq!((v("power"), v("voltage"), v("frequency"), v("temperature")), (json!(2950.0), json!(231.5), json!(50.0), json!(42.3)));
    assert_eq!((v("energy_today"), v("energy_total"), v("panels")), (json!(12.34), json!(12345.67), json!(2)));
    assert_eq!((field(&s, "pv:1", "power"), field(&s, "pv:2", "voltage"), field(&s, "pv:2", "current")), (&json!(1948.2), &json!(375.0), &json!(3.07)));

    // The unit found is tried first the next time.
    let again: Huawei = testing::open(json!({"host": "192.168.1.70"}), None);
    let before = testing::sent().len();
    again.read().unwrap();
    assert_eq!(testing::sent()[before].1[6], 100);
}

#[test]
fn a_meter_and_a_battery() {
    let mut d = Device::default();
    inverter(&mut d, 1, "SUN2000-10KTL-M1", "HV1234567890");
    meter(&mut d, 1);
    battery(&mut d, 1, 1500, 2);
    let shared = serve(d, 502);
    let me: Huawei = testing::open(json!({"host": "192.168.1.70", "unit": "1"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!(field(&s, "inverter", "power"), &json!(3100.0), "what enters, with a battery");
    let m = |k: &str| field(&s, "meter", k).clone();
    assert_eq!((m("power"), m("power_a"), m("power_b"), m("voltage")), (json!(-800.0), json!(-900.0), json!(300.0), json!(232.0)));
    assert_eq!((m("energy_in"), m("energy_out")), (json!(1200.25), json!(555.5)));
    let b = |k: &str| field(&s, "battery", k).clone();
    assert_eq!((b("soc"), b("status"), b("power"), b("capacity")), (json!(54), json!("charging"), json!(1500.0), json!(10.0)));
    assert_eq!(field(&s, "battery/mode", "value"), &json!("Autoconsommation"));

    let set = |v: &str| me.act("battery/mode", "generic.select", "set", json!({"value": v}).as_object().unwrap());
    set("Tout au réseau").unwrap();
    assert_eq!(shared.borrow().regs[&(1, MODE)], 4);
    assert!(set("Adaptatif").is_err());
    // A mode Breezone does not set is shown.
    battery(&mut shared.borrow_mut(), 1, -700, 1);
    let s = me.read().unwrap().into_iter().collect();
    assert_eq!((field(&s, "battery", "status"), field(&s, "battery/mode", "value")), (&json!("discharging"), &json!("Puissance fixe")));
    assert_eq!(field(&s, "battery/mode", "options").as_array().map(Vec::len), Some(4));
}

#[test]
fn values_that_say_nothing() {
    let mut d = Device::default();
    inverter(&mut d, 1, "SUN2000-5KTL-L1", "HV1");
    meter(&mut d, 1);
    d.u32(1, 32080, 0x7fff_ffff);
    d.put(1, 32087, &[0x7fff]);
    d.u32(1, 37113, 0x7fff_ffff);
    d.u32(1, 37119, (-55_550i32) as u32);
    serve(d, 502);
    let me: Huawei = testing::open(json!({"host": "192.168.1.70"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "inverter", "power"), field(&s, "meter", "power")), (&json!(0.0), &json!(0.0)));
    assert!(field(&s, "inverter", "temperature").is_null());
    assert_eq!(field(&s, "meter", "energy_out"), &json!(555.5));
}

#[test]
fn two_inverters_and_the_wifi_of_the_inverter() {
    let mut d = Device::default();
    inverter(&mut d, 1, "SUN2000-5KTL-L1", "HV1");
    inverter(&mut d, 2, "SUN2000-3KTL-L1", "HV2");
    serve(d, 502);
    let me: Huawei = testing::open(json!({"host": "192.168.1.70", "unit": "1 2"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "u2.inverter", "power"), field(&s, "u2.pv:1", "inverter")), (&json!(2950.0), &json!("u2.inverter")));

    let mut d = Device::default();
    inverter(&mut d, 0, "SUN2000-5KTL-L1", "HV1");
    serve(d, 6607);
    let found = Huawei::identify("192.168.200.1", None).unwrap();
    assert_eq!((found.model.as_str(), found.port, found.device_id.as_deref()), ("Huawei SUN2000-5KTL-L1", Some(6607), Some("HV1")));
    let me: Huawei = testing::open(json!({"host": "192.168.200.1", "port": 6607, "device_id": "HV1"}), None);
    assert_eq!(me.read().unwrap().len(), 3);
    let other: Huawei = testing::open(json!({"host": "192.168.200.1", "port": 6607, "device_id": "HV9"}), None);
    assert!(matches!(other.describe(), Err(Error::Invalid(_))));
}

#[test]
fn another_inverter_on_port_502_is_not_claimed() {
    let mut d = Device::default();
    d.text(1, 40000, "SunS", 2);
    serve(d, 502);
    assert_eq!(Huawei::identify("192.168.1.70", None), None);
    let me: Huawei = testing::open(json!({"host": "192.168.1.70", "port": "502", "unit": "1"}), None);
    assert!(me.describe().is_err());
}
