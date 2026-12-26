use super::*;
use breezone_module_sdk::testing;
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn item(id: u8, name: &str, t: u16, state: u8, current: u16, target: u16) -> Vec<u8> {
    let mut p = vec![id, 0, 0, 0];
    p.extend(name.as_bytes());
    p.resize(69, 0);
    p.extend(t.to_be_bytes());
    p.resize(84, 0);
    p.push(state);
    p.extend(current.to_be_bytes());
    p.extend(target.to_be_bytes());
    p.resize(124, 0);
    p
}

type Asked = Rc<RefCell<Vec<(u16, Vec<u8>)>>>;

/// A KLF 200 whose password is « secret »; what it is asked is kept.
fn gateway() -> Asked {
    testing::reset();
    testing::set_now(1_000_000);
    let asked: Asked = Rc::default();
    let kept = Rc::clone(&asked);
    testing::answer_sent(move |_, data| {
        let mut out = vec![];
        for (c, p) in Reader::default().feed(data) {
            kept.borrow_mut().push((c, p.clone()));
            match c {
                PASSWORD => out.push(pack(0x3001, &[u8::from(!p.starts_with(b"secret\0"))])),
                LIST => {
                    out.push(pack(LISTED, &[0, 5]));
                    out.push(pack(LIST_ITEM, &item(0, "Velux cuisine", 0x0101, 5, FULL, FULL)));
                    out.push(pack(LIST_ITEM, &item(1, "Volet salon", 0x0080, 4, 0x3200, 0)));
                    out.push(pack(LIST_ITEM, &item(2, "Brise-soleil", 0x0440, 0, 0xf7ff, 0xf7ff)));
                    out.push(pack(LIST_ITEM, &item(3, "Terrasse", 0x0180, 5, 0x6400, 0x6400)));
                    out.push(pack(LIST_ITEM, &item(4, "Balise", 0x0300, 0, 0, 0)));
                    out.push(pack(LIST_END, &[]));
                }
                LIMITS => {
                    out.push(pack(LIMITS + 1, &[p[0], p[1], 1]));
                    out.push(pack(LIMIT, &[p[0], p[1], p[3], 0, 0xba, 0, 0xc8, 0, 2, 0]));
                }
                COMMAND => out.push(pack(COMMAND + 1, &[p[0], p[1], 1])),
                SCENES => {
                    let mut s = vec![1, 7];
                    s.extend(b"Bonne nuit");
                    s.resize(66, 0);
                    s.push(0);
                    out.push(pack(SCENES + 1, &[1]));
                    out.push(pack(SCENES_ITEM, &s));
                }
                RUN_SCENE => out.push(pack(RUN_SCENE + 1, &[0, p[0], p[1]])),
                GET_VERSION => out.push(pack(GET_VERSION + 1, &[0, 2, 0, 0, 71, 0, 1, 14, 3])),
                c => out.push(pack(c + 1, &[])),
            }
        }
        // The stream cuts the frames anywhere.
        out.concat().chunks(50).map(<[u8]>::to_vec).collect()
    });
    asked
}

fn klf() -> Klf200 {
    testing::open(json!({"host": "192.168.1.70"}), Some(json!({"password": "secret"})))
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone().into_iter().collect()
}

#[test]
fn the_frames_are_the_ones_of_the_gateway() {
    assert_eq!(pack(0x0008, &[]), [0xc0, 0x00, 0x03, 0x00, 0x08, 0x0b, 0xc0]);
    let sent = pack(0x0300, &[0xc0, 0xdb, 1]);
    let mut r = Reader::default();
    assert!(r.feed(&sent[..6]).is_empty());
    assert_eq!(r.feed(&sent[6..]), [(0x0300, vec![0xc0, 0xdb, 1])]);
    assert!(r.feed(&[0xc0, 0, 3, 0, 8, 0x0c, 0xc0]).is_empty(), "a wrong sum is dropped");
}

#[test]
fn the_products_and_what_they_do() {
    gateway();
    let k = klf();
    let s = testing::check(&k, MANIFEST);
    assert_eq!((&s["node0"]["position"], &s["node0/rain"]["code"]), (&json!(0), &json!("yes")));
    assert_eq!((&s["node1"]["position"], &s["node1"]["target"], &s["node1"]["moving"]), (&json!(75), &json!(100), &json!("opening")));
    assert_eq!(s["node2"]["position"], json!(50), "it does not know where the blind is");
    assert!(s.contains_key("node2/slats"));
    assert_eq!((&s["node3"]["on"], &s["node3"]["brightness"]), (&json!(true), &json!(50)));
    assert!(!s.contains_key("node4"), "a beacon is not driven");
    assert_eq!(testing::subscribed().len(), 1, "one connection for everything");
}

#[test]
fn it_tells_what_moves() {
    gateway();
    let k = klf();
    k.read().unwrap();
    let mut p = vec![1, 5, 0, 0, 0, 0];
    p.resize(20, 0);
    let frame = pack(MOVED, &p);
    k.on_message(k.socket.get().unwrap(), &frame[..9]).unwrap();
    k.on_message(k.socket.get().unwrap(), &frame[9..]).unwrap();
    let s: std::collections::HashMap<_, _> = k.read().unwrap().into_iter().collect();
    assert_eq!((&s["node1"]["position"], &s["node1"]["moving"]), (&json!(100), &json!("stopped")));
}

#[test]
fn the_commands() {
    let asked = gateway();
    let k = klf();
    k.act("node1", "cover.position", "set", &params(json!({"position": 25}))).unwrap();
    k.act("node1", "cover.position", "stop", &State::new()).unwrap();
    k.act("node2", "cover.position", "set", &params(json!({"position": 100}))).unwrap();
    k.act("node2/slats", "generic.number", "set", &params(json!({"value": 50}))).unwrap();
    k.act("node3", "light", "set", &params(json!({"on": false}))).unwrap();
    let sent: Vec<Vec<u8>> = asked.borrow().iter().filter(|(c, _)| *c == COMMAND).map(|(_, p)| p.clone()).collect();
    assert!(sent.iter().all(|p| p.len() == 66 && p[2..5] == [1, 3, 0] && p[41] == 1));
    let short: Vec<_> = sent.iter().map(|p| (p[42], p[5], u16::from_be_bytes([p[7], p[8]]), u16::from_be_bytes([p[13], p[14]]))).collect();
    assert_eq!(short, [(1, 0, 0x9600, 0), (1, 0, CURRENT, 0), (2, 0x20, 0, 0), (2, 0x20, IGNORE, 0x6400), (3, 0, FULL, 0)]);
    assert!(k.act("node9", "cover.position", "stop", &State::new()).is_err());
    assert!(matches!(k.act("node1/slats", "generic.number", "set", &params(json!({"value": 5}))), Err(Error::Unsupported(_))));
}

#[test]
fn the_programs_run() {
    let asked = gateway();
    let k = klf();
    let scenes = k.scenes().unwrap();
    assert_eq!((scenes.len(), scenes[0].id.as_str(), scenes[0].name.as_str()), (1, "7", "Bonne nuit"));
    k.activate_scene("7").unwrap();
    assert_eq!(asked.borrow().last().unwrap().1[2..], [1, 3, 7, 0]);
}

#[test]
fn a_wrong_password_and_the_scan() {
    gateway();
    let k: Klf200 = testing::open(json!({"host": "192.168.1.70"}), Some(json!({"password": "other"})));
    assert!(matches!(k.read(), Err(Error::Invalid(_))));
    assert!(k.socket.get().is_none(), "the connection is given back");
    assert_eq!(Klf200::identify("192.168.1.70", None).unwrap().model, "VELUX KLF 200");
    assert!(Klf200::open(json!({"host": "192.168.1.70"}), None).is_err());
}
