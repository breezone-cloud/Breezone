use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// The path of a question.
fn path_of(q: &[u8]) -> String {
    let (mut at, mut parts) = (6, vec![]);
    while at < q.len() && q[at] != 0xff {
        let (delta, len) = (q[at] >> 4, usize::from(q[at] & 0xf));
        if delta == 12 {
            break;
        }
        parts.push(String::from_utf8_lossy(&q[at + 1..at + 1 + len]).into_owned());
        at += 1 + len;
    }
    parts.join("/")
}

/// A gateway with a lamp of each sort, a plug, a blind and a remote.
fn gateway(q: &[u8]) -> Vec<Vec<u8>> {
    let payload = q.iter().position(|b| *b == 0xff).map(|i| &q[i + 1..]).unwrap_or_default();
    if q[1] == coap::PUT {
        let mut all = host::store_get("put").unwrap_or_default();
        all.extend(path_of(q).as_bytes());
        all.push(b' ');
        all.extend(payload);
        all.push(b'\n');
        host::store_set("put", Some(&all));
        return vec![coap::answer(q, 0x44, None, b"")];
    }
    let v = match path_of(q).as_str() {
        ACCOUNT => json!({"9091": "k3yOfBreezone", "9029": "1.19.32"}),
        GATEWAY => json!({"9029": "1.19.32", "9081": "7e0000000001"}),
        // In two parts.
        DEVICES if q.last() == Some(&0x10) => return vec![coap::answer(q, 0x45, Some(0x10), b"65540,65541]")],
        DEVICES => return vec![coap::answer(q, 0x45, Some(0x08), b"[65537,65538,65539,")],
        "15001/65537" => json!({"9001": "Salon", "9003": 65537, "9019": 1, "3311": [{"5850": 1, "5851": 127, "5711": 370, "5706": "f1e0b5", "9003": 0}]}),
        "15001/65538" => json!({"9001": "Bureau", "9003": 65538, "9019": 0, "3311": [{"5850": 0, "5851": 254, "5707": 43690, "5708": 65279}]}),
        "15001/65539" => json!({"9001": "Télé", "9003": 65539, "9019": 1, "3312": [{"5850": 1}]}),
        "15001/65540" => json!({"9001": "Store", "9003": 65540, "9019": 1, "15015": [{"5536": 30.0}]}),
        "15001/65541" => json!({"9001": "Télécommande", "9003": 65541, "15009": [{"9003": 0}]}),
        GROUPS => json!([131073]),
        "15004/131073" => json!({"9001": "Séjour", "9018": {"15002": {"9003": [65537, 65539, 65541]}}}),
        _ => return vec![coap::answer(q, 0x84, None, b"")],
    };
    vec![coap::answer(q, 0x45, None, v.to_string().as_bytes())]
}

fn start() -> Tradfri {
    testing::reset();
    testing::set_now(1_798_000_000);
    testing::answer_sent(|_, q| gateway(q));
    testing::open(json!({"host": "192.168.1.64"}), Some(json!({"code": "abcdEFGH12345678"})))
}

fn put() -> Vec<String> {
    let all = String::from_utf8(host::store_get("put").unwrap_or_default()).unwrap();
    host::store_set("put", None);
    all.lines().map(str::to_string).collect()
}

#[test]
fn the_devices_of_a_gateway() {
    let me = start();
    let s = testing::check(&me, MANIFEST);
    assert_eq!(s.len(), 4, "a remote is not shown");
    let lamp = &s["lamp:65537"];
    assert_eq!((&lamp["on"], &lamp["brightness"], &lamp["color_temp"], &lamp["mode"]), (&json!(true), &json!(50), &json!(2703), &json!("white")));
    let lamp = &s["lamp:65538"];
    assert_eq!((&lamp["color"], &lamp["reachable"], lamp.contains_key("color_temp_min")), (&json!("#0000ff"), &json!(false), false));
    assert_eq!((&s["plug:65539"]["on"], &s["blind:65540"]["position"]), (&json!(true), &json!(70)));
    assert_eq!(testing::subscribed().len(), 2, "one link for the key, one with it");
    let rooms = me.rooms().unwrap();
    assert_eq!((rooms[0].name.as_str(), rooms[0].references.as_slice()), ("Séjour", &["lamp:65537".to_string(), "plug:65539".to_string()][..]));

    // The key is kept: the code is not used again.
    let again: Tradfri = testing::open(json!({"host": "192.168.1.64"}), Some(json!({"code": "abcdEFGH12345678"})));
    again.read().unwrap();
    assert_eq!(testing::subscribed().len(), 3);
}

#[test]
fn orders_to_the_devices() {
    let me = start();
    let act = |r: &str, t: &str, a: &str, v: Value| {
        me.act(r, t, a, v.as_object().unwrap()).unwrap();
        put()
    };
    assert_eq!(
        act("lamp:65537", "light", "set", json!({"brightness": 50, "color_temp": 2700, "transition_ms": 1000})),
        [r#"15001/65537 {"3311":[{"5712":10,"5851":127}]}"#, r#"15001/65537 {"3311":[{"5711":370,"5712":10}]}"#]
    );
    assert_eq!(act("lamp:65538", "light", "set", json!({"color": "#ff0000"})), [r#"15001/65538 {"3311":[{"5850":1}]}"#, r#"15001/65538 {"3311":[{"5707":0,"5708":65279}]}"#]);
    assert_eq!(act("lamp:65537", "light", "set", json!({"on": false})), [r#"15001/65537 {"3311":[{"5850":0}]}"#]);
    assert_eq!(act("plug:65539", "switch.relay", "set", json!({"on": false})), [r#"15001/65539 {"3312":[{"5850":0}]}"#]);
    assert_eq!(act("blind:65540", "cover.position", "set", json!({"position": 100})), [r#"15001/65540 {"15015":[{"5536":0.0}]}"#]);
    assert_eq!(act("blind:65540", "cover.position", "stop", json!({})), [r#"15001/65540 {"15015":[{"5523":0}]}"#]);
}

#[test]
fn a_gateway_that_forgot_the_link() {
    let me = start();
    me.read().unwrap();
    testing::answer_sent(|line, q| if line == 2 { vec![] } else { gateway(q) });
    me.read().unwrap();
    assert_eq!(testing::subscribed().len(), 3);
    testing::answer_sent(|_, _| vec![]);
    assert!(matches!(me.read(), Err(Error::Unreachable(_))));
    let found = |n: &str| Tradfri::identify("192.168.1.64", Some(&json!({"service": "_coap._udp.local.", "name": n})));
    assert!(found("gw-b072bf257a41").is_some() && found("autre").is_none());
}

#[test]
fn a_gateway_that_was_reset() {
    let me = start();
    me.read().unwrap();
    let key = || String::from_utf8(host::store_get(KEY).unwrap()).unwrap();
    let old = key();
    // Off: the key stays, and another one is not asked at each read.
    testing::answer_sent(|_, _| vec![]);
    testing::set_now(1_798_000_100);
    assert!(me.read().is_err());
    let links = testing::subscribed().len();
    assert!(me.read().is_err());
    assert_eq!((key(), testing::subscribed().len()), (old.clone(), links + 1));

    // Back, without the keys it had given: the link with the old one opens nothing.
    testing::set_now(1_798_000_100 + RENEW_S);
    let old_link = links as u32 + 2;
    testing::answer_sent(move |line, q| if line == old_link { vec![] } else { gateway(q) });
    assert_eq!(me.read().unwrap().len(), 4);
    assert_ne!(key(), old);
}
