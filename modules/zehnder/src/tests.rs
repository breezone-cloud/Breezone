use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
const GATEWAY: Id = [7; 16];

fn value(id: u32, data: &[u8]) -> Vec<u8> {
    proto::frame(&GATEWAY, &APP, op::VALUE, 0, &Msg::default().int(1, u64::from(id)).bytes(2, data))
}

fn asked(p: &[u8]) -> Frame {
    proto::take(&mut p.to_vec()).unwrap().unwrap()
}

/// An answer to a request; `result` 0 when all is well.
fn confirm(f: &Frame, result: u64) -> Vec<u8> {
    let head = Msg::default().int(1, f.kind + 20).int(2, result).int(4, f.reference);
    let mut out = ((34 + head.0.len()) as u32).to_be_bytes().to_vec();
    out.extend(GATEWAY);
    out.extend(APP);
    out.extend((head.0.len() as u16).to_be_bytes());
    out.extend(head.0);
    out
}

fn bench(pin: u64) {
    testing::reset();
    testing::set_now(1_000_000);
    let found = Msg::default().bytes(1, b"192.168.1.50").bytes(2, &GATEWAY).int(3, 1);
    testing::answer_exchange("udp://192.168.1.50:56747", Msg::default().bytes(2, &found.0).0);
    testing::answer_sent(move |_, p| {
        let f = asked(p);
        match f.kind {
            op::REGISTER if f.body.int(2) != pin => vec![confirm(&f, NOT_ALLOWED)],
            op::START => vec![confirm(&f, 0), proto::frame(&GATEWAY, &APP, op::NODE, 0, &Msg::default().int(1, 1).int(2, 1).int(3, 1).int(4, 2))],
            op::SUBSCRIBE => {
                let id = f.body.int(1) as u32;
                let v: &[u8] = match id {
                    // No humidity of the outdoor air.
                    292 => return vec![confirm(&f, 7)],
                    PRESET_TIMER => &[255],
                    SPEED => &[2],
                    PROFILE => &[2],
                    EXHAUST_FLOW => &[150, 0],
                    SUPPLY_FLOW => &[144, 0],
                    POWER => &[29, 0],
                    ENERGY => &[0x10, 0x02],
                    FILTER_DAYS => &[130, 0],
                    BYPASS_OPEN => &[100],
                    BYPASS_TIMERS => &[0, 0, 0, 0],
                    274 => &[215, 0],
                    276 => &[0xe7, 0xff],
                    221 => &[190, 0],
                    275 => &[80, 0],
                    290..=294 => &[45],
                    _ => &[1],
                };
                vec![confirm(&f, 0), value(id, v)]
            }
            op::CLOSE => vec![],
            _ => vec![confirm(&f, 0)],
        }
    });
}

fn open(pin: &str) -> Zehnder {
    testing::open(json!({"host": "192.168.1.50", "pin": pin}), None)
}

fn set(z: &Zehnder, reference: &str, value: &str) -> Vec<Vec<u8>> {
    let before = testing::sent().len();
    z.act(reference, "generic.select", "set", &one("value", json!(value))).unwrap();
    testing::sent()[before..].iter().map(|(_, p)| asked(p)).filter(|f| f.kind == op::RMI).map(|f| f.body.bytes(2).to_vec()).collect()
}

#[test]
fn a_unit_is_read() {
    bench(0);
    let z = open("");
    let s = testing::check(&z, MANIFEST);
    assert_eq!(testing::subscribed(), ["tcp://192.168.1.50:56747"]);
    assert_eq!(s["unit"], json!({"flow": 150, "power": 29, "boost": false, "sensors": false}).as_object().unwrap().clone());
    assert_eq!(s["speed"]["value"], AUTO);
    assert_eq!(s["profile"]["value"], "Chaud");
    assert_eq!(s["bypass"]["value"], AUTO);
    assert_eq!(s["outdoor"], one("temperature", json!(-2.5)));
    assert_eq!(s["extract"]["humidity"], 45);
    assert_eq!(s["energy"]["energy_in"], 528);
    assert_eq!(s["filter"]["value"], 130);
    let d = z.describe().unwrap();
    assert_eq!(d.model, "Zehnder ComfoConnect LAN C");
    assert_eq!(d.identity.unwrap(), format!("comfoconnect-{}", "07".repeat(16)));

    // The values come by themselves, in pieces.
    let v = [value(PRESET_TIMER, &[6]), value(SPEED, &[3])].concat();
    z.on_message(1, &v[..20]).unwrap();
    assert_eq!(testing::changed_count(), 0);
    z.on_message(1, &v[20..]).unwrap();
    assert_eq!(testing::changed_count(), 1);
    let s: std::collections::HashMap<_, _> = z.read().unwrap().into_iter().collect();
    assert_eq!((&s["unit"]["boost"], &s["speed"]["value"]), (&json!(true), &json!("Grande vitesse")));
}

#[test]
fn a_unit_is_commanded() {
    bench(0);
    let z = open("0000");
    assert_eq!(set(&z, "speed", "Petite vitesse"), [[0x84, 0x15, 8, 1, 0, 0, 0, 0, 1, 0, 0, 0, 1], [0x84, 0x15, 1, 1, 0, 0, 0, 0, 1, 0, 0, 0, 1]]);
    assert_eq!(set(&z, "speed", AUTO), [[0x85, 0x15, 8, 1], [0x85, 0x15, 1, 1]]);
    assert_eq!(set(&z, "bypass", "Fermé"), [[0x84, 0x15, 2, 1, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 2]]);
    let before = testing::sent().len();
    z.act("unit", "ventilation.unit", "boost", &one("minutes", json!(30))).unwrap();
    let sent = testing::sent()[before..].iter().map(|(_, p)| asked(p)).find(|f| f.kind == op::RMI).unwrap();
    assert_eq!((sent.body.int(1), sent.body.bytes(2)), (1, &[0x84, 0x15, 1, 6, 0, 0, 0, 0, 8, 7, 0, 0, 3][..]));
    assert!(z.act("speed", "generic.select", "set", &one("value", json!("Turbo"))).is_err());
    assert!(z.act("filter", "generic.sensor", "set", &State::new()).is_err());
}

#[test]
fn a_wrong_pin_is_told_and_a_gateway_is_found() {
    bench(1234);
    assert!(matches!(open("").describe(), Err(Error::Invalid(e)) if e.contains("PIN")));
    assert!(open("1234").describe().is_ok());
    let found = Msg::default().bytes(1, b"192.168.1.50").bytes(2, &GATEWAY).int(3, 1).int(4, 2);
    let reply = hex(&Msg::default().bytes(2, &found.0).0);
    let f = Zehnder::identify("192.168.1.50", Some(&json!({"udp": {"reply": reply}}))).unwrap();
    assert_eq!(f.model, "Zehnder ComfoConnect Pro");
}
