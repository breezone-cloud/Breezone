use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const HOST: &str = "192.168.1.80";
/// Made with `openssl`, not with this module.
const SEALED: &str =
    "0A1B2C3DC3C9FA77E5700B0893396BAC01C96CEB75C31FAECC0154443E4E689F4E91C83C4FC866443C049C46AB436A095969249C214449BD243DE4747BFE83FD8BC1B72EB7C4335339FBEDD1FC6339B024069107";

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn appliance(v: Value) -> Appliance {
    Appliance::new(v.as_object().unwrap().clone())
}

fn state_of(a: &Appliance, reference: &str) -> Value {
    a.read().into_iter().find(|(r, _)| r == reference).map(|(_, s)| Value::Object(s)).unwrap_or(Value::Null)
}

/// An appliance of each generation.
fn old() -> Value {
    json!({
        "name": "Salon", "type": "AC2729", "modelid": "AC2729/10", "swversion": "0.2.1", "DeviceId": "AABBCC", "pwr": "1", "mode": "P", "om": "1", "func": "PH", "rh": 47, "rhset": 50,
        "temp": 21, "pm25": 9, "iaql": 2, "wl": 100, "err": 0, "fltsts0": 287, "fltsts1": 1200, "flttotal1": 4800, "fltsts2": 2553, "cl": false
    })
}

fn newer() -> Value {
    json!({"D01-03": "Chambre", "D01-05": "AC1715/10", "D01-21": "0.2.4", "D03-02": "OFF", "D03-12": "Sleep", "D03-32": 1, "D03-33": 4, "D05-08": 4800, "D05-14": 2400})
}

fn heater() -> Value {
    json!({"D01S03": "Bureau", "D01S05": "CX5120/11", "D03102": 1, "D0310A": 3, "D0310C": 66, "D0310E": 21, "D0320F": 0, "D03224": 195, "D03130": 100})
}

#[test]
fn what_is_hidden_is_shown() {
    let shown = r#"{"state":{"reported":{"pwr":"1"}}}"#;
    assert_eq!(crypt::show(SEALED).as_deref(), Some(shown));
    assert_eq!(crypt::hide("0A1B2C3D", shown).as_deref(), Some(SEALED));
    for bad in ["", "00", &SEALED[2..], &SEALED.replacen('C', "D", 1)] {
        assert_eq!(crypt::show(bad), None);
    }
    assert_eq!(crypt::next("0A1B2C3D").as_deref(), Some("0A1B2C3E"));
    assert_eq!(crypt::next("FFFFFFFF").as_deref(), Some("00000000"));
    assert_eq!(crypt::next("?"), None);
}

#[test]
fn messages_are_written_and_read() {
    let hello = coap::request(coap::POST, 1, HELLO_TOKEN, SYNC, false, None, b"4252455A");
    assert!(MANIFEST.contains(&hex::encode(&hello)));
    // An observed state: the option without a value, then the path.
    assert_eq!(coap::request(coap::GET, 0x0102, b"ST", STATUS, true, None, &[]), b"\x52\x01\x01\x02ST\x60\x53sys\x03dev\x06status");
    // A piece: number 2, more to come, 512 bytes.
    let m = coap::read(b"\x42\x45\x00\x09AB\xd1\x0a\x2d\xffhi").unwrap();
    assert_eq!((m.id, m.code, m.token.as_slice(), m.block, m.payload.as_slice()), (9, 0x45, b"AB".as_slice(), Some((2, true, 5)), b"hi".as_slice()));
    assert_eq!(m.received().as_deref(), Some(b"\x60\x00\x00\x09".as_slice()));
    let asked = coap::read(&coap::request(coap::GET, 3, b"AB", STATUS, false, Some((3, 5)), &[])).unwrap();
    assert_eq!((asked.block, asked.received()), (Some((3, false, 5)), None));
    for bad in [b"".as_slice(), b"\x42\x45", b"\x42\x45\x00\x09A", b"\x42\x45\x00\x09AB\xf1", b"\x42\x45\x00\x09AB\x4a", b"\x00\x45\x00\x09"] {
        assert_eq!(coap::read(bad), None);
    }
}

#[test]
fn each_model_is_whole() {
    let table: Vec<Value> = serde_json::from_str(include_str!("models.json")).unwrap();
    assert_eq!(table.len(), 31);
    for m in &table {
        let power = m["power"][0].as_str().unwrap();
        for id in m["models"].as_array().unwrap() {
            // Every preset and every speed is read back once sent.
            let mut f = Fields::from_iter([(
                if power == "pwr" {
                    "modelid"
                } else if power == "D03-02" {
                    "D01-05"
                } else {
                    "D01S05"
                }
                .to_string(),
                id.clone(),
            )]);
            f.insert(power.into(), m["power"][2].clone());
            let a = Appliance::new(f.clone());
            assert!(!a.on(), "{id}");
            for p in m["presets"].as_array().unwrap() {
                let mut then = f.clone();
                then.extend(a.power(true));
                then.extend(a.change("fan", "fan", "set", &params(json!({"preset": p[0]}))).unwrap());
                let fan = state_of(&Appliance::new(then), "fan");
                assert_eq!((&fan["on"], &fan["preset"]), (&json!(true), &p[0]), "{id}");
            }
            let count = m["speeds"].as_array().unwrap().len();
            for i in 1..=count {
                let mut then = f.clone();
                then.extend(a.power(true));
                then.extend(a.change("fan", "fan", "set", &params(json!({"speed": i * 100 / count}))).unwrap());
                assert_eq!(state_of(&Appliance::new(then), "fan")["speed"], json!(i * 100 / count), "{id}");
            }
        }
    }
}

#[test]
fn a_purifier_with_water() {
    let a = appliance(old());
    let references: Vec<String> = a.devices().into_iter().map(|d| d.reference).collect();
    assert_eq!(references, ["fan", "humidifier", "humidity", "air", "pm25", "allergens", "water", "filter", "carbon"]);
    let fan = state_of(&a, "fan");
    assert_eq!((&fan["on"], &fan["preset"], &fan["speed"]), (&json!(true), &json!("auto"), &Value::Null));
    assert_eq!(state_of(&a, "humidifier"), json!({"on": true}));
    assert_eq!(state_of(&a, "humidity"), json!({"value": 50.0, "min": 40.0, "max": 70.0, "step": 10.0, "unit": "%"}));
    assert_eq!(state_of(&a, "air"), json!({"temperature": 21.0, "humidity": 47.0}));
    assert_eq!(state_of(&a, "filter"), json!({"value": 25.0, "unit": "%"}));
    assert_eq!(state_of(&a, "carbon"), json!({"value": 2553.0, "unit": "h"}));
    let set = |r: &str, t: &str, p: Value| Value::Object(a.change(r, t, "set", &params(p)).unwrap());
    assert_eq!(set("humidifier", "generic.switch", json!({"on": false})), json!({"func": "P"}));
    assert_eq!(set("humidity", "generic.number", json!({"value": 58})), json!({"rhset": 60}));
    assert_eq!(set("fan", "fan", json!({"on": true, "speed": 40})), json!({"pwr": "1", "mode": "M", "om": "1"}));
    assert_eq!(set("fan", "fan", json!({"speed": 0})), json!({"pwr": "0"}));
    let mut dry = old();
    dry["err"] = json!(49408);
    assert_eq!(state_of(&appliance(dry), "water")["value"], json!(0.0));
}

#[test]
fn a_purifier_of_the_second_generation() {
    let a = appliance(newer());
    assert_eq!((a.name().as_str(), a.model().as_str(), a.firmware().as_deref()), ("Chambre", "AC1715/10", Some("0.2.4")));
    let fan = state_of(&a, "fan");
    assert_eq!((&fan["on"], &fan["speed"]), (&json!(false), &Value::Null));
    assert_eq!(state_of(&a, "filter"), json!({"value": 50.0, "unit": "%"}));
    assert_eq!(Value::Object(a.power(true)), json!({"D03-02": "ON"}));
    assert_eq!(Value::Object(a.change("fan", "fan", "set", &params(json!({"on": true, "speed": 100}))).unwrap()), json!({"D03-02": "ON", "D03-12": "Turbo"}));
}

#[test]
fn a_heater() {
    let a = appliance(heater());
    assert_eq!(state_of(&a, "heat"), json!({"on": true, "mode": "heating", "setpoint": 21.0, "room_temp": 19.5, "demand": true}));
    let fan = state_of(&a, "fan");
    assert_eq!((&fan["speed"], &fan["oscillating"]), (&json!(50), &json!(false)));
    let heat = |p: Value| a.change("heat", "climate.zone", "set", &params(p));
    assert_eq!(Value::Object(heat(json!({"mode": "heating", "setpoint": 22.4})).unwrap()), json!({"D03102": 1, "D0310A": 3, "D0310C": 0, "D0310E": 22}));
    assert_eq!(Value::Object(heat(json!({"mode": "fan"})).unwrap()), json!({"D03102": 1, "D0310A": 1, "D0310C": -127}));
    assert_eq!(Value::Object(heat(json!({"mode": "stop"})).unwrap()), json!({"D03102": 0}));
    assert!(heat(json!({"mode": "cooling"})).is_err());
    assert_eq!(Value::Object(a.change("fan", "fan", "set", &params(json!({"oscillating": true}))).unwrap()), json!({"D0320F": 17222}));
}

#[test]
fn an_unknown_model_still_goes_on_and_off() {
    let a = appliance(json!({"modelid": "AC9999/10", "pwr": "0", "pm25": 3}));
    assert_eq!(state_of(&a, "fan"), json!({"on": false}));
    assert_eq!(Value::Object(a.change("fan", "fan", "set", &params(json!({"on": true}))).unwrap()), json!({"pwr": "1"}));
    assert!(a.change("fan", "fan", "set", &params(json!({"speed": 50}))).is_err());
}

struct Fake {
    state: Value,
    key: String,
    /// The bytes of a piece.
    piece: usize,
    orders: Vec<Value>,
    /// Requests left without an answer.
    lost: usize,
}

/// An appliance that keeps what it is told and cuts its state in pieces.
fn fake(state: Value) -> Rc<RefCell<Fake>> {
    testing::reset();
    let fake = Rc::new(RefCell::new(Fake { state, key: "00000010".into(), piece: 128, orders: vec![], lost: 0 }));
    let f = Rc::clone(&fake);
    testing::answer_sent(move |_, data| {
        let mut f = f.borrow_mut();
        if data[0] == 0x60 {
            return vec![];
        }
        if f.lost > 0 {
            f.lost -= 1;
            return vec![];
        }
        let m = coap::read(data).unwrap();
        let has = |t: &str| data.windows(t.len()).any(|w| w == t.as_bytes());
        // Confirmable, as some of them answer.
        let answer = |options: &[u8], payload: &[u8]| [&[0x42, 0x45, 0, 1], m.token.as_slice(), options, &[0xff], payload].concat();
        if has("sync") {
            assert_eq!(m.payload.len(), 8);
            f.key = "00000020".into();
            return vec![answer(&[], b"00000020")];
        }
        if has("control") {
            let text = String::from_utf8(m.payload.clone()).unwrap();
            if Some(&text[..8]) != crypt::next(&f.key).as_deref() {
                return vec![answer(&[], br#"{"status":"failed"}"#)];
            }
            f.key = text[..8].to_string();
            let v: Value = serde_json::from_str(&crypt::show(&text).unwrap()).unwrap();
            let mut order = v["state"]["desired"].as_object().unwrap().clone();
            assert_eq!(order.remove("CommandType"), Some(json!("app")));
            order.retain(|k, _| k != "DeviceId" && k != "EnduserId");
            f.state.as_object_mut().unwrap().extend(order.clone());
            f.orders.push(Value::Object(order));
            return vec![answer(&[], br#"{"status":"success"}"#)];
        }
        let whole = crypt::hide("0000ABCD", &json!({"state": {"reported": f.state}}).to_string()).unwrap().into_bytes();
        let number = m.block.map_or(0, |b| b.0) as usize;
        let more = whole.len() > (number + 1) * f.piece;
        let piece = whole.chunks(f.piece).nth(number).unwrap();
        vec![answer(&[0xd1, 10, (number as u8) << 4 | if more { 8 } else { 0 } | 3], piece)]
    });
    fake
}

fn open() -> PhilipsAir {
    testing::open(json!({"host": HOST}), None)
}

#[test]
fn an_appliance_is_read_and_driven() {
    let f = fake(old());
    let p = open();
    let d = p.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref(), d.devices[0].name.as_str()), ("Philips AC2729/10", Some("aabbcc"), "Salon"));
    testing::check(&p, MANIFEST);
    p.act("fan", "fan", "set", &params(json!({"preset": "turbo"}))).unwrap();
    assert_eq!(f.borrow().orders, [json!({"pwr": "1", "mode": "M", "om": "t"})]);
    // Another client changed the key: it is asked for again.
    f.borrow_mut().key = "00000099".into();
    p.act("fan", "fan", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(f.borrow().orders.len(), 2);
    let states: std::collections::HashMap<_, _> = p.read().unwrap().into_iter().collect();
    assert_eq!(states["fan"]["on"], json!(false));
    assert_eq!(testing::subscribed().len(), 1);
    // A lost message: asked again on another link.
    f.borrow_mut().lost = 1;
    p.read().unwrap();
    f.borrow_mut().lost = usize::MAX;
    assert!(matches!(p.read(), Err(Error::Unreachable(_))));
}

#[test]
fn one_model_takes_its_orders_one_by_one() {
    let mut state = old();
    state["modelid"] = json!("AC1214/10");
    state["pwr"] = json!("0");
    let f = fake(state);
    let p = open();
    p.act("fan", "fan", "set", &params(json!({"on": true, "speed": 100}))).unwrap();
    assert_eq!(f.borrow().orders, [json!({"pwr": "1"}), json!({"mode": "A"}), json!({"mode": "M", "om": "t"})]);
    f.borrow_mut().orders.clear();
    p.act("fan", "fan", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(f.borrow().orders, [json!({"pwr": "0"})]);
}

#[test]
fn the_search_finds_an_appliance() {
    fake(newer());
    let reply = [b"\x52\x45\x00\x01BZ\xff".as_slice(), b"00000020"].concat();
    let found = PhilipsAir::identify(HOST, Some(&json!({"udp": {"port": 5683, "reply": hex::encode(&reply)}}))).unwrap();
    assert_eq!((found.model.as_str(), found.note.as_deref()), ("Philips AC1715/10", Some("« Chambre »")));
    // Another CoAP device (a Shelly, a Thread border router).
    for other in [b"\x52\x84\x00\x01BZ".as_slice(), b"\x50\x45\x00\x01\xff00000020"] {
        assert_eq!(PhilipsAir::identify(HOST, Some(&json!({"udp": {"port": 5683, "reply": hex::encode(other)}}))), None);
    }
}
