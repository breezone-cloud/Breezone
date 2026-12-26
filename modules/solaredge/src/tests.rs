use super::*;
use breezone_module_sdk::testing;
use modbus::bench::{field, Device};
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
/// 2026-06-21 12:00 UTC.
const NOON: i64 = 1_782_043_200;

const MINUS_1: u16 = -1i16 as u16;
const MINUS_2: u16 = -2i16 as u16;

fn common(d: &mut Device, unit: u8, at: u16, model: &str, option: &str, serial: &str) {
    d.put(unit, at, &[1, 65]);
    d.text(unit, at + 2, "SolarEdge", 16);
    d.text(unit, at + 18, model, 16);
    d.text(unit, at + 34, option, 8);
    d.text(unit, at + 42, "0004.0021.0030", 8);
    d.text(unit, at + 50, serial, 16);
    d.put(unit, at + 66, &[1]);
}

/// A single-phase inverter: gives 3 210.5 W, 12 345.678 kWh since it runs.
fn inverter(d: &mut Device, unit: u8, model: &str, serial: &str, dc: u16) {
    d.put(unit, 40000, &[0x5375, 0x6e53]);
    common(d, unit, 40002, model, "", serial);
    let at = INVERTER.0;
    d.zero(unit, at, INVERTER.1);
    d.put(unit, at, &[101, 50, 1402]);
    d.put(unit, at + 6, &[MINUS_2, 2301]);
    d.put(unit, at + 10, &[0xffff, 0xffff, 0xffff, MINUS_1, 32105, MINUS_1, 5001, MINUS_2]);
    d.u32(unit, at + 24, 12_345_678);
    d.put(unit, at + 31, &[dc, 0]);
    d.put(unit, at + 34, &[4512]);
    d.put(unit, at + 37, &[MINUS_2, 4]);
}

/// A meter on the grid that gives 1 500 W, 100 W on its first phase.
fn meter(d: &mut Device, unit: u8, at: u16, model: u16, option: &str) {
    common(d, unit, at, "WND-3Y-400-MB", option, "60031234");
    d.put(unit, at + 67, &[model, 105]);
    let v = at + 69;
    d.zero(unit, v, METER_VALUES.1);
    d.put(unit, v + 5, &[2310]);
    d.put(unit, v + 13, &[MINUS_1]);
    d.put(unit, v + 16, &[1500, 100, 700, 700, 0]);
    d.u32(unit, v + 36, 5_000_500);
    d.u32(unit, v + 44, 2_000_250);
}

/// A 9.7 kWh battery at 65 %, with this power (positive when it charges).
fn battery(d: &mut Device, unit: u8, status: u32, power: f32) {
    let at = BATTERIES[0];
    d.zero(unit, at, 0x90);
    d.text(unit, at, "LG", 16);
    d.text(unit, at + 0x10, "LGC RESU10", 16);
    d.f32_low(unit, at + 0x42, 9700.0);
    d.f32_low(unit, at + 0x6c + 8, power);
    d.f32_low(unit, at + 0x6c + 24, 65.4);
    d.u32_low(unit, at + 0x6c + 26, status);
    d.zero(unit, 0xe000, 18);
    d.f32_low(unit, RESERVE, 20.0);
}

/// Only port `port` answers.
fn serve(device: Device, port: u16) -> Rc<RefCell<Device>> {
    testing::reset();
    testing::set_now(NOON);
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
fn an_inverter_alone_then_its_energy_of_the_day() {
    let mut d = Device::default();
    inverter(&mut d, 1, "SE5000H-RW000BNN4", "7E123456", 3300);
    let shared = serve(d, 502);
    let me: SolarEdge = testing::open(json!({"host": "192.168.1.60"}), None);
    let described = me.describe().unwrap();
    assert_eq!((described.model.as_str(), described.identity.as_deref(), described.firmware.as_deref()), ("SolarEdge SE5000H-RW000BNN4", Some("7E123456"), Some("0004.0021.0030")));
    assert_eq!(described.devices.len(), 1);
    let s = testing::check(&me, MANIFEST);
    let v = |k: &str| field(&s, "inverter", k).clone();
    assert_eq!((v("power"), v("voltage"), v("current"), v("frequency"), v("temperature")), (json!(3210.5), json!(230.1), json!(14.02), json!(50.01), json!(45.1)));
    assert_eq!((v("energy_total"), v("energy_today")), (json!(12345.678), json!(0.0)));
    // An hour later.
    shared.borrow_mut().u32(1, INVERTER.0 + 24, 12_348_900);
    testing::set_now(NOON + 3600);
    assert_eq!(field(&me.read().unwrap().into_iter().collect(), "inverter", "energy_today"), &json!(3.222));
    let ports = testing::subscribed();
    assert_eq!(ports.last().map(String::as_str), Some("tcp://192.168.1.60:502"), "1502 did not answer");
}

#[test]
fn a_meter_and_a_battery() {
    let mut d = Device::default();
    // The panels give 4 300 W: 1 000 go to the battery, 3 300 enter the inverter.
    inverter(&mut d, 1, "SE10K-RWS48BNN4", "7E999999", 3300);
    meter(&mut d, 1, 40121, 203, "Export+Import");
    battery(&mut d, 1, 3, 1000.0);
    let shared = serve(d, 1502);
    let me: SolarEdge = testing::open(json!({"host": "192.168.1.60"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!(field(&s, "inverter", "power"), &json!(4300.0));
    let m = |k: &str| field(&s, "meter", k).clone();
    assert_eq!((m("power"), m("power_a"), m("energy_in"), m("energy_out"), m("voltage")), (json!(-1500.0), json!(-100.0), json!(2000.25), json!(5000.5), json!(231.0)));
    let b = |k: &str| field(&s, "battery", k).clone();
    assert_eq!((b("soc"), b("status"), b("power"), b("capacity"), b("output_power")), (json!(65), json!("charging"), json!(1000.0), json!(9.7), json!(0.0)));
    assert_eq!(field(&s, "battery/reserve", "value"), &json!(20.0));
    assert_eq!(
        me.describe().unwrap().devices.iter().map(|d| d.name.clone()).collect::<Vec<_>>(),
        ["SolarEdge SE10K-RWS48BNN4", "SolarEdge réseau", "LGC RESU10", "Réserve de la batterie"]
    );

    // The battery alone feeds the house at night: the panels give nothing.
    battery(&mut shared.borrow_mut(), 1, 4, -3310.0);
    let s = me.read().unwrap().into_iter().collect();
    assert_eq!((field(&s, "inverter", "power"), field(&s, "battery", "status")), (&json!(0.0), &json!("discharging")));

    let set = |v: Value| me.act("battery/reserve", "generic.number", "set", json!({"value": v}).as_object().unwrap());
    set(json!(35)).unwrap();
    let block = Block { start: RESERVE, regs: vec![shared.borrow().regs[&(1, RESERVE)], shared.borrow().regs[&(1, RESERVE + 1)]] };
    assert_eq!(block.f32_low(RESERVE), Some(35.0));
    assert!(set(json!(120)).is_err());
    assert!(me.act("battery", "generic.number", "set", &State::new()).is_err());
}

#[test]
fn a_battery_that_is_off_leaves_no_power() {
    let mut d = Device::default();
    inverter(&mut d, 1, "SE5000H", "7E123456", 0);
    battery(&mut d, 1, 1, 1234.0);
    serve(d, 1502);
    let me: SolarEdge = testing::open(json!({"host": "192.168.1.60", "port": "1502"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "battery", "power"), field(&s, "battery", "status")), (&json!(0.0), &json!("idle")));
}

#[test]
fn inputs_push_the_meters_further_and_a_follower_answers() {
    let mut d = Device::default();
    inverter(&mut d, 1, "SE30K", "7E000001", 3300);
    // Two inputs: 10 + 2 × 20 registers.
    d.zero(1, 40121, 50);
    d.put(1, 40121, &[160, 48, MINUS_2, MINUS_1, 0, 0]);
    d.put(1, 40129, &[2]);
    d.put(1, 40131 + 9, &[512, 7400, 3789]);
    d.put(1, 40151 + 9, &[100, 7300, 730]);
    meter(&mut d, 1, 40171, 201, "Consumption");
    inverter(&mut d, 2, "SE5000H", "7E000002", 3300);
    serve(d, 1502);
    let me: SolarEdge = testing::open(json!({"host": "192.168.1.60", "unit": "1, 2"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "pv:1", "power"), field(&s, "pv:1", "voltage"), field(&s, "pv:1", "current")), (&json!(3789.0), &json!(740.0), &json!(5.12)));
    assert_eq!((field(&s, "pv:2", "power"), field(&s, "pv:2", "inverter"), field(&s, "inverter", "panels")), (&json!(730.0), &json!("inverter"), &json!(2)));
    assert_eq!(field(&s, "u2.inverter", "power"), &json!(3210.5));
    assert!(field(&s, "meter", "power_a").is_null(), "one phase");
    assert!(me.describe().unwrap().devices.iter().any(|d| d.name == "SolarEdge consommation"));
}

#[test]
fn found_on_the_network_and_told_from_the_others() {
    let mut d = Device::default();
    inverter(&mut d, 1, "SE5000H", "7E123456", 3300);
    serve(d.clone(), 1502);
    let found = SolarEdge::identify("192.168.1.60", None).unwrap();
    assert_eq!((found.model.as_str(), found.device_id.as_deref(), found.port), ("SolarEdge SE5000H", Some("7E123456"), Some(1502)));
    let other: SolarEdge = testing::open(json!({"host": "192.168.1.60", "device_id": "7E000000"}), None);
    assert!(matches!(other.describe(), Err(Error::Invalid(_))));

    d.text(1, 40004, "Fronius", 16);
    serve(d, 502);
    assert_eq!(SolarEdge::identify("192.168.1.60", None), None);
    let fronius: SolarEdge = testing::open(json!({"host": "192.168.1.60"}), None);
    assert!(matches!(fronius.describe(), Err(Error::Unsupported(_))));
    assert!(SolarEdge::open(json!({"host": "192.168.1.60", "unit": "x"}), None).is_err());
}

#[test]
fn nothing_answers() {
    testing::reset();
    let me: SolarEdge = testing::open(json!({"host": "192.168.1.60"}), None);
    assert!(matches!(me.read(), Err(Error::Unreachable(m)) if m.contains("Modbus TCP")));
}
