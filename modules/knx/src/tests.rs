use super::*;
use breezone_module_sdk::testing;
use std::collections::HashMap;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const LINES: &str = "Lampe salon, lumière, 1/1/1, 1/1/2; Séjour, lumière, 1/1/3, 1/1/4, 1/1/5, 1/1/6
Prise bureau, prise, 1/2/1
Volet cuisine, volet, 2/1/1, 2/1/2, 2/1/3, 2/1/4
Store, store, 2/2/1, 2/2/2, 1.010
Séjour, thermostat, 3/1/1, 3/1/2, 3/1/3
Jardin, température, 3/2/1
Tableau, puissance, 4/1/1
Compteur, énergie, 4/1/2, 13.010
Porte, ouverture, 4/2/1
Soirée, scène, 5/0/1, 3
Entrée, bouton, 0/0/1";

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

/// A telegram of the bus, as the interface gives it.
fn from_bus(channel: u8, number: u8, code: u8, to: &str, what: What, data: &Data) -> Vec<u8> {
    let mut p = frame::tunnel(channel, number, plan::address(to).unwrap(), what, data);
    p[10] = code;
    p
}

/// An interface whose bus knows a few values.
fn interface() -> Knx {
    testing::reset();
    testing::set_now(1_000_000);
    let known: HashMap<u16, Data> = [
        ("1/1/2", Data::Small(1)),
        ("1/1/6", value::percent(40.0)),
        ("2/1/4", value::percent(100.0)),
        ("3/1/2", value::float(21.0)),
        ("3/1/3", value::float(19.5)),
        ("3/2/1", Data::Bytes(hex("8a 24"))),
        ("4/1/1", Data::Bytes(750.5_f32.to_be_bytes().to_vec())),
        ("4/1/2", Data::Bytes(1_234_567_i32.to_be_bytes().to_vec())),
        ("4/2/1", Data::Small(1)),
    ]
    .into_iter()
    .map(|(a, d)| (plan::address(a).unwrap(), d))
    .collect();
    let number = Rc::new(Cell::new(0_u8));
    testing::answer_sent(move |_, p| {
        let (service, b) = frame::open(p).unwrap();
        match service {
            frame::CONNECT => {
                number.set(0);
                vec![hex("06 10 02 06 00 14 07 00 08 01 C0 A8 2A 0A 0E 57 04 04 11 FF")]
            }
            frame::ALIVE => vec![frame::pack(frame::IS_ALIVE, &[b[0], 0])],
            frame::DESCRIBE => {
                let mut d = hex("36 01 02 00 11 01 00 00 00 c5 01 02 03 04 e0 00 17 0c 00 24 6d 00 00 01");
                d.extend(b"IP Interface N148");
                d.resize(54, 0);
                vec![frame::pack(frame::DESCRIPTION, &d)]
            }
            frame::TUNNEL => {
                let mut out = vec![frame::ack(b[1], b[2])];
                let to = u16::from_be_bytes([b[10], b[11]]);
                if let Some(d) = known.get(&to).filter(|_| b[14] == 0) {
                    out.push(from_bus(b[1], number.get(), 0x29, &plan::written(to, '/'), What::Response, d));
                    number.set(number.get().wrapping_add(1));
                }
                out
            }
            _ => vec![],
        }
    });
    testing::open(json!({"host": "192.168.1.90", "devices": LINES}), None)
}

fn read(k: &Knx) -> HashMap<String, State> {
    k.read().unwrap().into_iter().collect()
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone().into_iter().collect()
}

#[test]
fn the_packets_are_the_ones_of_the_standard() {
    let to = plan::address("9/0/8").unwrap();
    assert_eq!(frame::tunnel(1, 23, to, What::Write, &Data::Small(1)), hex("06 10 04 20 00 15 04 01 17 00 11 00 BC E0 00 00 48 08 01 00 81"));
    assert_eq!(frame::describe(), hex("06 10 02 03 00 0e 08 01 00 00 00 00 00 00"));
    let g = frame::telegram(&hex("29 00 BC E0 11 02 48 08 03 00 80 0c 1a")).unwrap();
    assert_eq!((g.to, g.what, &g.data, g.ours), (to, What::Write, &Data::Bytes(vec![0x0c, 0x1a]), false));
    assert_eq!(value::read(&g.data, None, 9), Some(21.0));
    for v in [21.5, -5.0, 0.0] {
        assert_eq!(value::read(&value::float(v), None, 9), Some(v));
    }
    assert_eq!(value::read(&Data::Bytes(vec![0x7f, 0xff]), None, 9), None);
}

#[test]
fn the_states_come_from_the_bus() {
    let k = interface();
    // The first reading asks; what is answered comes with it or after.
    k.read().unwrap();
    while let Some(t) = k.tunnel.get() {
        let Ok(p) = host::receive(t.socket, 10) else { break };
        k.on_message(t.socket, &p).unwrap();
    }
    let s = testing::check(&k, MANIFEST);
    assert_eq!((&s["1-1-1"]["on"], &s["1-1-3"]["on"], &s["1-1-3"]["brightness"]), (&json!(true), &json!(true), &json!(40)));
    assert_eq!((&s["1-2-1"]["on"], &s["2-1-1"]["position"], &s["2-2-1"]["position"]), (&json!(false), &json!(0), &json!(50)));
    assert_eq!((&s["3-1-1"]["setpoint"], &s["3-1-1"]["room_temp"], &s["3-1-1"]["demand"]), (&json!(21.0), &json!(19.5), &json!(true)));
    assert_eq!((&s["3-2-1"]["temperature"], &s["4-1-1"]["power"], &s["4-1-2"]["value"]), (&json!(-30.0), &json!(750.5), &json!(1234.567)));
    assert_eq!(s["4-2-1"]["open"], json!(true));
    let d = k.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("KNX · IP Interface N148", Some("knx-00c501020304")));
}

#[test]
fn a_wall_button_is_heard_and_acknowledged() {
    let k = interface();
    k.read().unwrap();
    let mut t = k.tunnel.get().unwrap();
    t.heard = 5;
    k.tunnel.set(Some(t));
    let before = testing::sent().len();
    let press = from_bus(7, 5, 0x29, "0/0/1", What::Write, &Data::Small(0));
    k.on_message(t.socket, &press).unwrap();
    // Sent again: it is acknowledged, and not taken twice.
    k.on_message(t.socket, &press).unwrap();
    assert_eq!(testing::presses(), [("0-0-1".to_string(), 2, "single".to_string())]);
    assert_eq!(testing::sent()[before..].iter().map(|(_, p)| p.clone()).collect::<Vec<_>>(), [frame::ack(7, 5), frame::ack(7, 5)]);
    k.on_message(t.socket, &from_bus(7, 6, 0x29, "1/2/1", What::Write, &Data::Small(1))).unwrap();
    assert_eq!(read(&k)["1-2-1"]["on"], json!(true), "switched from the wall");
    k.on_message(t.socket, &frame::about(frame::DISCONNECT, 7)).unwrap();
    assert!(k.tunnel.get().is_none(), "the interface ended it: the next reading opens another");
}

#[test]
fn the_commands() {
    let k = interface();
    k.read().unwrap();
    let before = testing::sent().len();
    let act = |r: &str, t: &str, a: &str, p: Value| k.act(r, t, a, &params(p)).unwrap();
    act("1-1-1", "light", "set", json!({"on": true}));
    act("1-1-3", "light", "set", json!({"brightness": 50}));
    act("2-1-1", "cover.position", "set", json!({"position": 100}));
    act("2-1-1", "cover.position", "set", json!({"position": 30}));
    act("2-1-1", "cover.position", "stop", json!({}));
    act("2-2-1", "cover.position", "stop", json!({}));
    act("3-1-1", "climate.zone", "set", json!({"setpoint": 20.5}));
    act("5-0-1-3", "generic.button", "press", json!({}));
    let writes: Vec<(String, Data)> = testing::sent()[before..]
        .iter()
        .filter_map(|(_, p)| {
            let (service, b) = frame::open(p)?;
            let mut c = (service == frame::TUNNEL).then(|| b[4..].to_vec())?;
            c[0] = 0x2e;
            frame::telegram(&c).filter(|g| g.what == What::Write).map(|g| (plan::written(g.to, '/'), g.data))
        })
        .collect();
    let of = |a: &str, d: Data| (a.to_string(), d);
    assert_eq!(
        writes,
        [
            of("1/1/1", Data::Small(1)),
            of("1/1/5", Data::Bytes(vec![128])),
            of("2/1/1", Data::Small(0)),
            of("2/1/3", Data::Bytes(vec![179])),
            of("2/1/2", Data::Small(1)),
            of("2/2/2", Data::Small(0)),
            of("3/1/1", value::float(20.5)),
            of("5/0/1", Data::Bytes(vec![2])),
        ]
    );
    assert!(k.act("1-2-1", "cover.position", "stop", &State::new()).is_err());
}

#[test]
fn the_export_of_ets_is_read() {
    let csv = r#""Group name";"Address";"Central";"Unfiltered";"Description";"DatapointType";"Security"
"Éclairage";"1/-/-";"";"";"";"";"Auto"
"Plafonnier salon - commande";"1/1/1";"";"";"";"DPST-1-1";"Auto"
"Plafonnier salon - état";"1/1/2";"";"";"";"DPST-1-1";"Auto"
"Plafonnier salon - valeur";"1/1/3";"";"";"";"DPST-5-1";"Auto"
"Prise TV";"1/1/9";"";"";"";"DPST-1-1";"Auto"
"Volet chambre montée/descente";"2/1/1";"";"";"";"DPST-1-8";"Auto"
"Volet chambre stop";"2/1/2";"";"";"";"DPST-1-7";"Auto"
"Volet chambre position état";"2/1/3";"";"";"";"DPST-5-1";"Auto"
"T° salon";"3/1/1";"";"";"";"DPST-9-1";"Auto"
"Réserve";"3/1/2";"";"";"";"";"Auto""#;
    let things = plan::read(csv).unwrap();
    let short: Vec<_> = things.iter().map(|t| (t.name.as_str(), t.kind, t.points.iter().map(|p| p.map(|p| plan::written(p.address, '/'))).collect::<Vec<_>>())).collect();
    let a = |s: &str| Some(s.to_string());
    assert_eq!(
        short,
        [
            ("Plafonnier salon", Kind::Light, vec![a("1/1/1"), a("1/1/2"), a("1/1/3"), None]),
            ("Prise TV", Kind::Relay, vec![a("1/1/9"), None, None, None]),
            ("Volet chambre", Kind::Cover("shutter"), vec![a("2/1/1"), a("2/1/2"), None, a("2/1/3")]),
            ("T° salon", Kind::Measure(Quantity::Temperature), vec![a("3/1/1")]),
        ]
    );
    assert!(plan::read("Lampe, lumière").is_err());
    assert!(plan::read("Lampe, soucoupe, 1/1/1").unwrap_err().contains("Lampe, soucoupe"));
    assert!(plan::read("").is_err());
}

#[test]
fn the_scan_and_an_interface_already_taken() {
    interface();
    let mut d = hex("36 01 02 00 11 01 00 00 00 c5 01 02 03 04 e0 00 17 0c 00 24 6d 00 00 01");
    d.extend(b"KNX IP Router");
    d.resize(54, 0);
    let reply: String = frame::pack(frame::DESCRIPTION, &d).iter().map(|b| format!("{b:02x}")).collect();
    let f = Knx::identify("192.168.1.90", Some(&json!({"udp": {"port": 3671, "reply": reply}}))).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref()), ("KNX · KNX IP Router", Some("knx-00c501020304")));
    let k = interface();
    testing::answer_sent(|_, _| vec![frame::pack(frame::CONNECTED, &[0, 0x24])]);
    assert!(matches!(k.read(), Err(Error::Unreachable(m)) if m.contains("no free connection")));
}

#[test]
fn the_heartbeat_does_not_wait_for_a_silence() {
    let k = interface();
    k.read().unwrap();
    let beats = || testing::sent().iter().filter(|(_, p)| frame::open(p).is_some_and(|(s, _)| s == frame::ALIVE)).count();
    for at in [30, 60, 90] {
        testing::set_now(1_000_000 + at);
        let t = k.tunnel.get().unwrap();
        k.on_message(t.socket, &from_bus(7, t.heard, 0x29, "1/2/1", What::Write, &Data::Small(1))).unwrap();
        k.act("1-2-1", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
        k.read().unwrap();
    }
    assert_eq!(beats(), 1, "at 60 s, though the bus never stopped");
}

#[test]
fn a_lost_connection_is_opened_again() {
    let k = interface();
    k.read().unwrap();
    testing::fail_sends(true);
    assert!(k.act("1-2-1", "switch.relay", "set", &params(json!({"on": true}))).is_err());
    assert!(k.tunnel.get().is_none());
    testing::fail_sends(false);
    k.act("1-2-1", "switch.relay", "set", &params(json!({"on": true}))).unwrap();
    // The same when the heartbeat fails.
    testing::fail_sends(true);
    testing::set_now(1_000_000 + ALIVE_S);
    assert!(k.read().is_err());
    assert!(k.tunnel.get().is_none());
}
