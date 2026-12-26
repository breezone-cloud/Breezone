use super::*;
use breezone_module_sdk::testing;
use modbus::bench::{field, Device};
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const LOGGER: u32 = 2_712_345_678;

/// A logger in front of `device`: its serial number on UDP, V5 on 8899. The input registers
/// (function 4) are those of unit 2 of the bench, the holding ones those of unit 1.
fn serve(device: Device) -> Rc<RefCell<Device>> {
    testing::reset();
    let shared = Rc::new(RefCell::new(device));
    let answers = Rc::clone(&shared);
    testing::answer_sent(move |s, request| {
        if testing::subscribed()[s as usize - 1].starts_with("udp://") {
            return vec![format!("192.168.1.80,98D863112233,{LOGGER}").into_bytes()];
        }
        let pdu = &request[27..request.len() - 4];
        let unit = if pdu[0] == 4 { 2 } else { 1 };
        let said = answers.borrow_mut().pdu(unit, pdu).unwrap_or_else(|| vec![pdu[0] | 0x80, 2]);
        let rtu = [&[1], &said[..]].concat();
        let payload = [&[2, 1][..], &[0; 12], &rtu, &v5::crc16(&rtu).to_le_bytes()].concat();
        vec![v5::wrap(0x47, 1, LOGGER, &[0]), v5::wrap(0x15, u16::from_le_bytes([request[5], 9]), LOGGER, &payload)]
    });
    shared
}

/// What a Deye says of itself: kind, serial number, power and inputs.
fn deye(d: &mut Device, kind: u16, watts: u32, inputs: u16) {
    d.zero(1, 0, 0x17);
    d.put(1, 0, &[kind]);
    d.text(1, 3, "2301154321", 5);
    let at = if matches!(kind, 2 | 3) { 0x10 } else { 0x14 };
    d.u32_low(1, at, watts * 10);
    d.put(1, at + 2, &[inputs << 8 | 1]);
}

fn blocks_at_zero(d: &mut Device, unit: u8, id: &str) {
    let p = profiles::profile(id).unwrap();
    for (start, count) in p.blocks.iter().chain(&p.more) {
        d.zero(unit, *start, *count);
    }
}

fn neg(v: i16) -> u16 {
    v as u16
}

#[test]
fn a_deye_hybrid_found_by_itself() {
    let mut d = Device::default();
    deye(&mut d, 3, 8000, 2);
    blocks_at_zero(&mut d, 1, "deye_hybrid");
    // Taken: 1 234.5 + 6 553.6 kWh, on both sides of the frequency.
    d.put(1, 0x4e, &[12345, 5001, 1, 4321, 0]);
    d.put(1, 0x5b, &[1423]);
    d.u32_low(1, 0x60, 98_765);
    d.put(1, 0x6c, &[153, 3805, 56]);
    d.put(1, 0xa9, &[neg(-650)]);
    d.put(1, 0xb8, &[72]);
    d.put(1, 0xba, &[2130, 1980]);
    d.put(1, 0xbe, &[neg(-1200)]);
    serve(d);
    let me: Solarman = testing::open(json!({"host": "192.168.1.80"}), None);
    let described = me.describe().unwrap();
    assert_eq!((described.model.as_str(), described.identity.as_deref()), ("Deye hybride monophasé (8 kW)", Some("2301154321")));
    assert_eq!(described.devices.len(), 5);
    let s = testing::check(&me, MANIFEST);
    let v = |k: &str| field(&s, "inverter", k).clone();
    assert_eq!((v("power"), v("energy_today"), v("energy_total")), (json!(4110.0), json!(15.3), json!(9876.5)));
    assert_eq!((v("temperature"), v("frequency"), v("panels")), (json!(42.3), json!(50.01), json!(2)));
    assert_eq!((field(&s, "pv:1", "voltage"), field(&s, "pv:1", "current"), field(&s, "pv:2", "power")), (&json!(380.5), &json!(5.6), &json!(1980.0)));
    assert_eq!((field(&s, "meter", "power"), field(&s, "meter", "energy_in"), field(&s, "meter", "energy_out")), (&json!(-650.0), &json!(7788.1), &json!(432.1)));
    assert_eq!((field(&s, "battery", "soc"), field(&s, "battery", "power"), field(&s, "battery", "status")), (&json!(72), &json!(1200.0), &json!("charging")));
    assert_eq!(testing::subscribed(), ["udp://192.168.1.80:48899", "tcp://192.168.1.80:8899"], "one connection, kept");
}

#[test]
fn the_three_phase_ones() {
    for (kind, watts) in [(5, 1.0), (6, 10.0)] {
        let mut d = Device::default();
        deye(&mut d, kind, 30_000, 6);
        blocks_at_zero(&mut d, 1, "deye_three_phase");
        d.put(1, 0x24c, &[55, 0, 300]);
        // -2 000 W on the grid, whose two words are far apart.
        d.put(1, 0x271, &[neg(-2000)]);
        d.put(1, 0x2b2, &[0xffff]);
        d.put(1, 0x2a0, &[400, 300]);
        d.put(1, 0x2d7, &[200, 100]);
        serve(d);
        let me: Solarman = testing::open(json!({"host": "192.168.1.80"}), None);
        let s = testing::check(&me, MANIFEST);
        assert_eq!(field(&s, "inverter", "power"), &json!(1000.0 * watts), "with the fifth and sixth inputs");
        assert_eq!((field(&s, "battery", "power"), field(&s, "battery", "status")), (&json!(-300.0 * watts), &json!("discharging")));
        assert_eq!(field(&s, "meter", "power"), &json!(-2000.0));
        assert!(field(&s, "inverter", "temperature").is_null(), "-100 °C is no temperature");
    }
}

#[test]
fn a_deye_without_a_battery() {
    let mut d = Device::default();
    deye(&mut d, 2, 5000, 1);
    blocks_at_zero(&mut d, 1, "deye_string");
    d.put(1, 0x3c, &[88]);
    d.u32_low(1, 0x56, 15_000);
    d.put(1, 0x6d, &[4000, 40]);
    serve(d);
    let me: Solarman = testing::open(json!({"host": "192.168.1.80"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!(s.len(), 2);
    assert_eq!((field(&s, "inverter", "power"), field(&s, "inverter", "energy_today"), field(&s, "pv:1", "power")), (&json!(1500.0), &json!(8.8), &json!(1600.0)));
}

#[test]
fn a_micro_inverter_is_left_to_its_module() {
    let mut d = Device::default();
    deye(&mut d, 4, 2000, 4);
    serve(d);
    assert_eq!(Solarman::identify("192.168.1.80", None), None);
    let me: Solarman = testing::open(json!({"host": "192.168.1.80"}), None);
    assert!(matches!(me.describe(), Err(Error::Unsupported(_))));
}

#[test]
fn a_sofar_with_and_without_its_battery() {
    let mut d = Device::default();
    d.text(1, 0x445, "SP1ES110N6A001", 8);
    blocks_at_zero(&mut d, 1, "sofar_hybrid");
    d.put(1, 0x41a, &[38]);
    d.put(1, 0x484, &[4998]);
    d.put(1, 0x488, &[neg(-120)]);
    d.put(1, 0x584, &[3900, 512, 200, 3800, 263, 100, 3700, 135, 50]);
    d.u32(1, 0x684, 1530);
    d.u32(1, 0x686, 123_456);
    d.u32(1, 0x68e, 5000);
    let shared = serve(d);
    let me: Solarman = testing::open(json!({"host": "192.168.1.80"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "inverter", "power"), field(&s, "inverter", "energy_today"), field(&s, "inverter", "energy_total")), (&json!(3500.0), &json!(15.3), &json!(12345.6)));
    assert_eq!((field(&s, "meter", "power"), field(&s, "meter", "energy_in"), field(&s, "pv:3", "power")), (&json!(1200.0), &json!(500.0), &json!(500.0)));
    assert!(!s.contains_key("battery"));

    shared.borrow_mut().put(1, 0x604, &[5120, 0, 90, 22, 64]);
    let found = Solarman::identify("192.168.1.80", None).unwrap();
    assert_eq!((found.model.as_str(), found.device_id.as_deref(), found.note.as_deref()), ("Sofar HYD hybride", Some("SP1ES110N6A001"), Some("boîtier Solarman 2712345678")));
    let me: Solarman = testing::open(json!({"host": "192.168.1.80"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "battery", "power"), field(&s, "battery", "soc")), (&json!(900.0), &json!(64)));
}

#[test]
fn the_two_kinds_of_solis() {
    let mut d = Device::default();
    d.zero(1, 0x7000, 1);
    blocks_at_zero(&mut d, 2, "solis");
    d.u32(2, 0xbbe, 2100);
    d.u32(2, 0xbc0, 8765);
    d.put(2, 0xbc6, &[74]);
    d.put(2, 0xbcd, &[3000, 40]);
    serve(d);
    let me: Solarman = testing::open(json!({"host": "192.168.1.80"}), None);
    assert_eq!(me.describe().unwrap().identity.as_deref(), Some("logger-2712345678"));
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "inverter", "power"), field(&s, "inverter", "energy_total"), field(&s, "pv:1", "power")), (&json!(2100.0), &json!(8765.0), &json!(1200.0)));

    let mut d = Device::default();
    d.zero(1, 0x7000, 1);
    blocks_at_zero(&mut d, 2, "solis_hybrid");
    d.u32(2, 0x8105, 4321);
    d.u32(2, 0x8121, 1800);
    d.put(2, 0x816f, &[1]);
    d.put(2, 0x8173, &[47]);
    d.u32(2, 0x817d, 650);
    d.u32(2, 0x81e9, 300);
    d.u32(2, 0x81eb, (-100i32) as u32);
    d.u32(2, 0x8191, 77);
    let shared = serve(d);
    let me: Solarman = testing::open(json!({"host": "192.168.1.80"}), None);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "inverter", "power"), field(&s, "meter", "power"), field(&s, "meter", "energy_in")), (&json!(1800.0), &json!(-200.0), &json!(77.0)));
    assert_eq!((field(&s, "battery", "power"), field(&s, "battery", "soc")), (&json!(-650.0), &json!(47)));
    // A battery that does not answer the inverter keeps its last values.
    shared.borrow_mut().put(2, 0x8173, &[0xffff]);
    assert!(me.read().unwrap().iter().all(|(r, _)| r != "battery"));
}

#[test]
fn a_model_that_is_chosen_and_an_inverter_not_known() {
    let mut d = Device::default();
    deye(&mut d, 0x42, 5000, 2);
    blocks_at_zero(&mut d, 1, "deye_hybrid");
    serve(d);
    let me: Solarman = testing::open(json!({"host": "192.168.1.80", "model": "auto"}), None);
    assert!(matches!(me.describe(), Err(Error::Unsupported(_))));
    let me: Solarman = testing::open(json!({"host": "192.168.1.80", "model": "deye_hybrid"}), None);
    assert_eq!(me.describe().unwrap().devices.len(), 5);
    assert!(Solarman::open(json!({"host": "192.168.1.80", "model": "other"}), None).is_err());
    assert!(Solarman::open(json!({"host": "192.168.1.80", "serial": "abc"}), None).is_err());
}

#[test]
fn the_serial_number_of_the_logger() {
    assert_eq!(logger_of(b"192.168.1.80,98D863112233,2712345678"), Some(LOGGER));
    assert_eq!(logger_of(b"192.168.1.81,98D863112233,Solar-WiFi21"), None, "the module of another maker");

    // UDP says nothing: the web page.
    testing::reset();
    testing::answer("GET", "/status.html", 200, r#"var webdata_sn = "x"; var cover_mid = "2712345678";"#);
    let me: Solarman = testing::open(json!({"host": "192.168.1.80"}), None);
    assert_eq!(me.logger().unwrap(), LOGGER);

    let mut d = Device::default();
    deye(&mut d, 3, 8000, 2);
    blocks_at_zero(&mut d, 1, "deye_hybrid");
    serve(d);
    let announced = json!({"udp": {"port": 48899, "reply": "3139322e3136382e312e38302c4d41432c32373132333435363738"}});
    let found = Solarman::identify("192.168.1.80", Some(&announced)).unwrap();
    assert_eq!((found.device_id.as_deref(), found.port), (Some("2301154321"), Some(8899)));
    let other: Solarman = testing::open(json!({"host": "192.168.1.80", "device_id": "1111111111"}), None);
    assert!(matches!(other.describe(), Err(Error::Invalid(_))));
}
