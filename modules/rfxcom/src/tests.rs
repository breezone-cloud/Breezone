use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
const STATUS_ANSWER: [u8; 21] = [0x14, 1, 0, 1, 2, 0x53, 0x5e, 8, 2, 0x25, 0, 1, 1, 0x1c, 3, 0, 0, 0, 0, 0, 0];
const OREGON: [u8; 11] = [0x0a, 0x52, 0x03, 0x04, 0xaf, 0x01, 0x00, 0x90, 0x36, 0x02, 0x59];
const DIO_ON: [u8; 12] = [0x0b, 0x11, 0, 2, 0xc3, 0x9a, 0xc7, 0xa1, 1, 1, 0x0f, 0xf0];

fn transceiver() {
    testing::reset();
    testing::set_now(1_000_000);
    testing::answer_sent(|_, p| match (p[1], p[4]) {
        (packet::CONTROL, packet::STATUS) => vec![STATUS_ANSWER[..9].to_vec(), STATUS_ANSWER[9..].to_vec()],
        (packet::CONTROL, packet::START) => {
            let mut a = vec![0x14, 1, 7, p[3], 7];
            a.extend(b"Copyright RFXCOM");
            vec![a]
        }
        (packet::CONTROL, _) => vec![],
        _ => vec![vec![4, 2, 1, p[3], 0]],
    });
}

fn rfx() -> Rfxcom {
    testing::open(json!({"host": "192.168.1.80", "shutters": "Volet salon, Volet chambre", "plugs": "Lampe", "lights": "Halogène"}), None)
}

fn say(r: &Rfxcom, p: &[u8]) {
    r.on_message(r.socket.get().unwrap(), p).unwrap();
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone().into_iter().collect()
}

#[test]
fn an_emitter_shows_from_its_second_packet_and_stays() {
    transceiver();
    let r = rfx();
    testing::check(&r, MANIFEST);
    assert_eq!(testing::subscribed(), ["tcp://192.168.1.80:10001"]);
    assert_eq!(r.describe().unwrap().firmware.as_deref(), Some("1094"));
    say(&r, &OREGON[..4]);
    say(&r, &OREGON[4..]);
    assert!(r.read().unwrap().iter().all(|(k, _)| k != "5203-AF01"));
    say(&r, &OREGON);
    let s = testing::check(&r, MANIFEST);
    assert_eq!(Value::from_iter(s["5203-AF01"].clone()), json!({"temperature": 14.4, "humidity": 54, "battery": 100}));
    let again = rfx();
    assert!(testing::check(&again, MANIFEST).contains_key("5203-AF01"), "kept between two starts");
    testing::set_now(1_000_000 + SILENT_S + 1);
    assert!(again.read().unwrap().iter().all(|(k, _)| k != "5203-AF01"), "a silent sensor is no longer there");
}

#[test]
fn a_remote_and_its_buttons() {
    transceiver();
    let r = rfx();
    r.read().unwrap();
    say(&r, &DIO_ON);
    say(&r, &DIO_ON);
    assert!(testing::presses().is_empty(), "the repeats of the first press");
    testing::set_now(1_000_010);
    let mut off = DIO_ON;
    off[9] = 0;
    say(&r, &off);
    say(&r, &off);
    assert_eq!(testing::presses(), [("1100-039AC7A1".to_string(), 2, "single".to_string())]);
    let s = testing::check(&r, MANIFEST);
    assert_eq!((&s["1100-039AC7A1"]["buttons"], &s["1100-039AC7A1"]["labels"]), (&json!(2), &json!(["1 ON", "1 OFF"])));
}

#[test]
fn the_detectors_and_the_meters() {
    transceiver();
    let r = rfx();
    r.read().unwrap();
    for _ in 0..2 {
        say(&r, &[8, 0x20, 0, 0, 0xff, 0xaa, 0, 2, 0x89]);
        say(&r, &[8, 0x20, 5, 0x10, 0xd8, 0x15, 0x40, 0x84, 0x69]);
        say(&r, &[8, 0x20, 3, 2, 0x12, 0x34, 0, 6, 0x89]);
        say(&r, &[0x11, 0x5a, 1, 7, 0x1a, 0x73, 0, 0, 0, 3, 0xf6, 0, 0, 0, 0, 0x35, 0x0b, 0x89]);
        say(&r, &[0x0b, 0x55, 2, 0x17, 0xb6, 0, 0, 0, 0, 0x4d, 0x3c, 0x69]);
        say(&r, &[0x10, 0x56, 2, 0x12, 0x2f, 0, 0, 0x87, 0, 10, 0, 20, 0, 0, 0, 0, 0x59]);
        say(&r, &[8, 0x50, 1, 1, 0xfa, 0xaf, 0x80, 0x14, 0x9f]);
    }
    let s = testing::check(&r, MANIFEST);
    assert_eq!((&s["2000-FF00"]["open"], &s["2005-D81540"]["motion"], &s["2003-1234"]["smoke"]), (&json!(true), &json!(true), &json!(true)));
    assert_eq!((&s["5a01-1A73"]["power"], &s["5a01-1A73"]["energy_in"]), (&json!(1014), &json!(0.061)));
    assert_eq!((&s["5502-B600/total"]["value"], &s["5602-2F00/wind"]["value"], &s["5602-2F00/direction"]["value"]), (&json!(1977.2), &json!(3.6), &json!(135.0)));
    assert_eq!(s["5001-FAAF"]["temperature"], json!(-2.0));
    testing::set_now(1_000_200);
    let s = testing::check(&r, MANIFEST);
    assert_eq!((&s["2000-FF00"]["open"], &s["2005-D81540"]["motion"]), (&json!(true), &json!(false)));
}

#[test]
fn the_receivers_are_driven() {
    transceiver();
    let r = rfx();
    r.read().unwrap();
    let of = |name: &str| r.receivers.iter().find(|r| r.name == name).unwrap().reference();
    let before = testing::sent().len();
    r.act(&format!("{}/pair", of("Volet salon")), "generic.button", "press", &State::new()).unwrap();
    r.act(&of("Volet salon"), "cover.position", "set", &params(json!({"position": 0}))).unwrap();
    r.act(&of("Lampe"), "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    r.act(&of("Halogène"), "light", "set", &params(json!({"brightness": 40}))).unwrap();
    let sent: Vec<Vec<u8>> = testing::sent()[before..].iter().map(|(_, p)| p.clone()).collect();
    assert_eq!((sent[0].len(), sent[0][1], sent[0][8], sent[1][8]), (13, packet::RFY, 7, 3));
    assert_eq!(sent[0][4..8], sent[1][4..8], "the same remote each time");
    assert_eq!((sent[2].len(), sent[2][9], sent[3][9], sent[3][10]), (12, 1, 2, 6));
    let s = testing::check(&r, MANIFEST);
    assert_eq!((&s[&of("Volet salon")]["position"], &s[&of("Lampe")]["on"], &s[&of("Halogène")]["brightness"]), (&json!(0), &json!(true), &json!(40)));
    assert_eq!(s[&of("Volet chambre")]["position"], json!(50), "never driven: unknown");
}

#[test]
fn it_says_what_is_wrong() {
    transceiver();
    let r = rfx();
    r.read().unwrap();
    testing::answer_sent(|_, p| vec![vec![4, 2, 1, p[3], 2]]);
    let of = r.receivers[0].reference();
    assert!(matches!(r.act(&of, "cover.position", "stop", &State::new()), Err(Error::Invalid(_))));
    testing::answer_sent(|_, _| vec![]);
    assert!(matches!(r.act(&of, "cover.position", "stop", &State::new()), Err(Error::Unreachable(_))));
    assert!(r.socket.get().is_none());
}
