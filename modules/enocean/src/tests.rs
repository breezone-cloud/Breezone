use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
const BASE: u32 = 0xff9a_0000;

fn stick() {
    testing::reset();
    testing::set_now(1_000_000);
    testing::answer_sent(|_, p| match (p[4], p[6]) {
        (esp3::COMMAND, esp3::READ_BASE) => {
            let mut d = vec![0];
            d.extend(BASE.to_be_bytes());
            vec![esp3::build(esp3::RESPONSE, &d, &[10])]
        }
        _ => vec![],
    });
}

fn open(config: Value) -> Enocean {
    let mut c = json!({"host": "192.168.1.90"});
    c.as_object_mut().unwrap().extend(config.as_object().unwrap().clone());
    let e: Enocean = testing::open(c, None);
    e.read().unwrap();
    e
}

fn say(e: &Enocean, rorg: u8, payload: &[u8], sender: u32, status: u8) {
    e.on_message(e.socket.get().unwrap(), &esp3::radio(rorg, payload, sender, status, ALL)).unwrap();
}

fn radio_sent() -> Vec<Telegram> {
    let mut r = esp3::Reader::default();
    testing::sent().iter().flat_map(|(_, d)| r.feed(d)).filter_map(|p| p.telegram()).collect()
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone().into_iter().collect()
}

#[test]
fn the_packets() {
    // The example of the specification: CO_WR_RESET.
    assert_eq!(esp3::build(esp3::COMMAND, &[2], &[]), [0x55, 0, 1, 0, 5, 0x70, 2, 0x0e]);
    let mut r = esp3::Reader::default();
    let p = esp3::radio(esp3::RPS, &[0x70], 0x0012_3456, 0x30, ALL);
    let mut stream = vec![0x55, 1, 0x55];
    stream.extend(&p);
    stream.extend(&p[..5]);
    let first = r.feed(&stream);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].telegram().unwrap(), Telegram { rorg: esp3::RPS, payload: vec![0x70], sender: 0x0012_3456, status: 0x30 });
    assert_eq!(r.feed(&p[5..]).len(), 1);
}

#[test]
fn switches_handles_and_contacts_are_recognized() {
    stick();
    let e = open(json!({}));
    assert_eq!(testing::subscribed(), ["tcp://192.168.1.90:10001"]);
    say(&e, esp3::RPS, &[0x70], 0x11, 0x30);
    say(&e, esp3::RPS, &[0], 0x11, 0x20);
    say(&e, esp3::RPS, &[0x50], 0x11, 0x30);
    assert_eq!(testing::presses(), [("00000011".to_string(), 3, "single".to_string())]);
    for d in [0xf0, 0xd0] {
        say(&e, esp3::RPS, &[d], 0x12, 0x20);
    }
    for d in [9, 8] {
        say(&e, esp3::ONE_BYTE, &[d], 0x13, 0);
    }
    let s = testing::check(&e, MANIFEST);
    assert_eq!(
        (&s["00000011"]["last_button"], &s["00000012"]["open"], &s["00000012/position"]["text"], &s["00000013"]["open"]),
        (&json!(3), &json!(true), &json!("basculée"), &json!(true))
    );
    let again = open(json!({}));
    assert_eq!(testing::check(&again, MANIFEST).len(), s.len(), "kept between two starts");
}

#[test]
fn sensors_taught_or_declared() {
    stick();
    let e = open(json!({"devices": "05A1B2C3, A5-02-05, Cave\n"}));
    // Without its profile, a sensor says nothing.
    say(&e, esp3::FOUR_BYTES, &[0, 0x7d, 0x7d, 0x0a], 0x21, 0);
    assert!(e.describe().unwrap().devices.is_empty());
    // A5-04-01, taught.
    say(&e, esp3::FOUR_BYTES, &[0x10, 0x08, 0, 0x80], 0x21, 0);
    say(&e, esp3::FOUR_BYTES, &[0, 0x7d, 0x7d, 0x0a], 0x21, 0);
    say(&e, esp3::FOUR_BYTES, &[0, 0, 0x7f, 0x08], 0x05a1_b2c3, 0);
    let s = testing::check(&e, MANIFEST);
    assert_eq!(Value::from_iter(s["00000021"].clone()), json!({"humidity": 50.0, "temperature": 20.0}));
    assert_eq!(s["05A1B2C3"]["temperature"], 20.1);
    assert_eq!(e.describe().unwrap().devices[1].name, "Cave");
    assert!(<Enocean as Driver>::open(json!({"host": "a", "devices": "cave"}), None).is_err());
}

#[test]
fn what_the_profiles_measure() {
    let read = |p: &str, d: &[u8]| {
        let p = profile::parse(p).unwrap();
        let t = Telegram { rorg: p.0, payload: d.to_vec(), sender: 1, status: 0 };
        profile::read(p, &t).into_iter().map(|s| Value::from_iter(s.state)).collect::<Vec<_>>()
    };
    assert_eq!(read("A5-07-01", &[0, 0, 200, 8]), [json!({"motion": true})]);
    assert_eq!(read("A5-08-01", &[0, 100, 100, 0x0a]), [json!({"motion": false}), json!({"illuminance": 200.0, "temperature": 20.0})]);
    assert_eq!(read("A5-09-04", &[100, 80, 100, 0x0e]), [json!({"co2": 800.0, "humidity": 50.0, "temperature": 20.0})]);
    assert_eq!(read("A5-12-01", &[0, 0x30, 0x39, 0x09]), [json!({"energy_in": 1234.5})]);
    assert_eq!(read("A5-12-01", &[0, 1, 0, 0x0c]), [json!({"power": 256.0})]);
    assert_eq!(read("F6-05-01", &[0x11]), [json!({"leak": true})]);
    assert_eq!(read("A5-02-20", &[0, 3, 0xff, 8]), [json!({"temperature": -10.0})]);
    // 20.0 °C, 50 %, 100 lx, closed.
    let mut d = [0u8; 9];
    let mut put = |at: usize, size: usize, v: u32| (0..size).for_each(|i| d[(at + i) / 8] |= ((v >> (size - 1 - i) & 1) as u8) << (7 - (at + i) % 8));
    put(0, 10, 600);
    put(10, 8, 100);
    put(18, 17, 100);
    put(67, 1, 1);
    assert_eq!(read("D2-14-41", &d), [json!({"temperature": 20.0, "humidity": 50.0, "illuminance": 100.0}), json!({"open": false})]);
}

#[test]
fn a_module_is_paired_then_driven() {
    stick();
    let e = open(json!({}));
    // D2-01-0B with two channels, both ways, answer expected.
    let teach = [0xa0, 2, 0x46, 0, 0x0b, 1, 0xd2];
    say(&e, esp3::TEACH, &teach, 0x31, 0);
    let answer = radio_sent().pop().unwrap();
    assert_eq!((answer.rorg, answer.payload, answer.sender), (esp3::TEACH, vec![0x91, 2, 0x46, 0, 0x0b, 1, 0xd2], BASE));
    e.read().unwrap();
    assert!(radio_sent().iter().any(|t| t.payload == [3, 0x1e]), "asked what it is at");
    say(&e, SWITCH, &[4, 0x60, 0xe4], 0x31, 0);
    say(&e, SWITCH, &[4, 0x61, 0x80], 0x31, 0);
    say(&e, SWITCH, &[7, 0x60, 0, 0, 0, 60], 0x31, 0);
    let s = testing::check(&e, MANIFEST);
    assert_eq!((&s["00000031"]["on"], &s["00000031/1"]["on"], &s["00000031/power"]["power"]), (&json!(true), &json!(false), &json!(60.0)));
    e.act("00000031/1", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    assert_eq!(radio_sent().pop().unwrap().payload, [1, 1, 100]);
    assert!(e.act("00000099", "switch.relay", "set", &params(json!({"on": true}))).is_err());
    // A shutter and a pilot wire.
    say(&e, esp3::TEACH, &[0xa0, 1, 0x46, 0, 0, 5, 0xd2], 0x32, 0);
    say(&e, SWITCH, &[30, 127, 0, 4], 0x32, 0);
    say(&e, esp3::TEACH, &[0xa0, 1, 0x46, 0, 0x0c, 1, 0xd2], 0x33, 0);
    say(&e, SWITCH, &[10, 2], 0x33, 0);
    let s = testing::check(&e, MANIFEST);
    assert_eq!((&s["00000032"]["position"], &s["00000033"]["mode"]), (&json!(70), &json!("eco")));
    e.act("00000032", "cover.position", "set", &params(json!({"position": 100}))).unwrap();
    assert_eq!(radio_sent().pop().unwrap().payload, [0, 127, 0, 1]);
    e.act("00000033", "climate.heater", "set", &params(json!({"mode": "frost"}))).unwrap();
    assert_eq!(radio_sent().pop().unwrap().payload, [8, 3]);
}

#[test]
fn a_receiver_learns_the_switch_breezone_plays() {
    stick();
    let e = open(json!({"switches": "Garage, Cave", "shutters": "Volet"}));
    testing::check(&e, MANIFEST);
    let r = e.receivers[0].reference();
    e.act(&format!("{r}/pair"), "generic.button", "press", &State::new()).unwrap();
    e.act(&r, "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    let sent = radio_sent();
    let last = &sent[sent.len() - 2..];
    assert_eq!((&last[0].payload[..], last[0].status, &last[1].payload[..], last[1].status, last[0].sender), (&[0x70][..], 0x30, &[0][..], 0x20, BASE + e.receivers[0].sender));
    assert_eq!(testing::check(&e, MANIFEST)[&r]["on"], true);
    // Its own telegrams, repeated, are not a device.
    let n = e.describe().unwrap().devices.len();
    for _ in 0..2 {
        say(&e, esp3::RPS, &[0x70], BASE + 3, 0x30);
    }
    assert_eq!(e.describe().unwrap().devices.len(), n);
}

#[test]
fn a_lost_connection_is_opened_again() {
    stick();
    let e = open(json!({"switches": "Garage"}));
    let press = |e: &Enocean| e.act(&e.receivers[0].reference(), "switch.relay", "set", &params(json!({"on": true})));
    testing::fail_sends(true);
    assert!(press(&e).is_err());
    assert!(e.read().is_err(), "opened again, and lost at once");
    assert!(e.socket.get().is_none());
    testing::fail_sends(false);
    e.read().unwrap();
    press(&e).unwrap();
    assert_eq!(testing::subscribed().len(), 3);
}
