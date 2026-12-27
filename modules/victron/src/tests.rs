use super::*;
use breezone_module_sdk::testing;
use modbus::bench::{field, Device};
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// Units that do not exist are refused at once, as the GX does.
fn serve(device: Device) -> Rc<RefCell<Device>> {
    testing::reset();
    testing::set_now(1_766_800_000);
    let shared = Rc::new(RefCell::new(device));
    let answers = Rc::clone(&shared);
    testing::answer_sent(move |_, request| {
        let answer = answers.borrow_mut().tcp(request);
        if answer.is_empty() {
            vec![[&request[..4], &[0, 3, request[6], request[7] | 0x80, 10]].concat()]
        } else {
            answer
        }
    });
    shared
}

fn system() -> Device {
    let mut d = Device::default();
    d.text(SYSTEM, 800, "c0619ab6c1d2", 6);
    d.zero(SYSTEM, AC.0, AC.1);
    d.put(SYSTEM, 811, &[900]);
    d.put(SYSTEM, 820, &[(-650i16) as u16]);
    d.put(SYSTEM, 840, &[521, (-30i16) as u16, (-1560i16) as u16, 74]);
    d.put(SYSTEM, 850, &[1200, 230]);
    d
}

#[test]
fn an_installation_as_a_whole() {
    serve(system());
    let me: Victron = testing::open(json!({"host": "192.168.1.20"}), None);
    let d = me.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref(), d.devices.len()), ("Victron GX", Some("c0619ab6c1d2"), 3));
    let s = testing::check(&me, MANIFEST);
    assert_eq!(field(&s, "inverter", "power"), &json!(2100.0));
    assert_eq!((field(&s, "meter", "power"), field(&s, "meter", "power_a")), (&json!(-650.0), &Value::Null));
    assert_eq!((field(&s, "battery", "soc"), field(&s, "battery", "status"), field(&s, "battery", "output_power")), (&json!(74), &json!("discharging"), &json!(1560.0)));
}

#[test]
fn the_devices_behind() {
    let mut d = system();
    d.zero(226, CHARGER.0, CHARGER.1);
    d.put(226, 776, &[8550, 142]);
    d.put(226, 784, &[63]);
    d.put(226, 789, &[12_140, 21_500]);
    d.zero(20, PV_INVERTER.0, PV_INVERTER.1);
    d.put(20, 1027, &[2341, 40, 900, 100]);
    d.zero(20, PV_INVERTER_TOTALS.0, PV_INVERTER_TOTALS.1);
    d.u32(20, 1046, 456_789);
    d.u32(20, 1052, 900);
    d.zero(30, GRID_METER.0, GRID_METER.1);
    d.put(30, 2616, &[2305]);
    d.u32(30, 2634, 1_234_500);
    d.u32(30, 2636, 98_700);
    d.zero(SYSTEM, GRID_WIDE.0, GRID_WIDE.1);
    d.u32(SYSTEM, 908, 40_000);
    d.u32(SYSTEM, 910, (-1000i32) as u32);
    d.put(SYSTEM, 2901, &[300, 1]);
    let shared = serve(d);
    let me: Victron = testing::open(json!({"host": "192.168.1.20"}), None);
    let s = testing::check(&me, MANIFEST);
    let v = |r: &str, k: &str| field(&s, r, k).clone();
    assert_eq!((v("inverter:226", "power"), v("inverter:226", "energy_today"), v("inverter:226", "energy_total")), (json!(1214.0), json!(6.3), json!(2150.0)));
    assert_eq!((v("pv:226:1", "voltage"), v("pv:226:1", "current"), v("pv:226:1", "inverter")), (json!(85.5), json!(14.2), json!("inverter:226")));
    assert_eq!((v("inverter:20", "power"), v("inverter:20", "energy_total"), v("inverter:20", "voltage")), (json!(900.0), json!(4567.89), json!(234.1)));
    assert_eq!((v("meter", "power"), v("meter", "power_b"), v("meter", "energy_in"), v("meter", "energy_out")), (json!(39_000.0), json!(-1000.0), json!(12_345.0), json!(987.0)));
    assert_eq!((v("battery/mode", "value"), v("battery/reserve", "value")), (json!("Optimisé, sans BatteryLife"), json!(30.0)));

    let set = |r: &str, t: &str, x: Value| me.act(r, t, "set", json!({ "value": x }).as_object().unwrap());
    set("battery/mode", "generic.select", json!(MODES[2].1)).unwrap();
    set("battery/reserve", "generic.number", json!(45)).unwrap();
    assert_eq!((shared.borrow().regs[&(SYSTEM, MODE)], shared.borrow().regs[&(SYSTEM, MIN_SOC)]), (2, 450));
    assert!(set("battery/reserve", "generic.number", json!(130)).is_err());
    assert!(set("battery/reserve", "generic.number", json!(0)).is_err(), "the reserve and the mode would not be seen any more");

    // What was found is kept: another start does not look at all the units again.
    let before = testing::sent().len();
    let again: Victron = testing::open(json!({"host": "192.168.1.20"}), None);
    again.read().unwrap();
    assert!(testing::sent().len() - before < 15);
}

#[test]
fn a_device_added_later() {
    let shared = serve(system());
    let me: Victron = testing::open(json!({"host": "192.168.1.20"}), None);
    let has = |s: Vec<(String, State)>| s.iter().any(|(r, _)| r == "inverter:226");
    assert!(!has(me.read().unwrap()));
    shared.borrow_mut().zero(226, CHARGER.0, CHARGER.1);
    assert!(!has(me.read().unwrap()), "not looked for at each read");
    testing::set_now(1_766_800_000 + SCAN_EVERY_S);
    assert!(has(me.read().unwrap()));
    // Described again, the list is made again.
    shared.borrow_mut().zero(227, CHARGER.0, CHARGER.1);
    assert!(me.describe().unwrap().devices.iter().any(|d| d.reference == "inverter:227"));
}

#[test]
fn only_a_gx_is_recognised() {
    serve(system());
    let found = Victron::identify("192.168.1.20", None).unwrap();
    assert_eq!((found.model.as_str(), found.device_id.as_deref()), ("Victron GX", Some("c0619ab6c1d2")));
    let mut d = Device::default();
    d.text(SYSTEM, 800, "SUN2000", 6);
    serve(d);
    assert!(Victron::identify("192.168.1.20", None).is_none());
    serve(system());
    let other: Victron = testing::open(json!({"host": "192.168.1.20", "device_id": "c0619ab6ffff"}), None);
    assert!(matches!(other.describe(), Err(Error::Invalid(_))));
}
