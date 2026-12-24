use super::*;
use breezone_module_esphome_api::{decode, put_varint, take_frame, Fields, Frame, Msg};
use breezone_module_sdk::{serde_json, testing};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
/// The example of <https://bthome.io/encryption/>.
const ADDRESS: Address = [0x54, 0x48, 0xe6, 0x8f, 0x80, 0xa5];
const KEY: &str = "231d39c1d7cc1ab1aee224cd096db932";
const ENCRYPTED: &str = "41e445f3c9962b332211006c7c4519";
const DOOR: Address = [0xa4, 0xc1, 0x38, 0, 0, 1];

fn hex(text: &str) -> Vec<u8> {
    let t: String = text.split_whitespace().collect();
    (0..t.len()).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).unwrap()).collect()
}

/// An advertisement: flags, the service data (in hexadecimal, without its identifier), a name.
fn advert(service: &str, name: &str) -> Vec<u8> {
    let mut out = vec![2, 0x01, 0x06];
    let service = hex(service);
    out.extend([service.len() as u8 + 3, 0x16, 0xd2, 0xfc]);
    out.extend(service);
    if !name.is_empty() {
        out.extend([name.len() as u8 + 1, 0x09]);
        out.extend(name.as_bytes());
    }
    out
}

fn framed(kind: u16, m: &[u8]) -> Vec<u8> {
    let mut f = vec![0x00];
    put_varint(&mut f, m.len() as u64);
    put_varint(&mut f, u64::from(kind));
    f.extend_from_slice(m);
    f
}

/// What a proxy sends for the advertisements it heard.
fn heard(adverts: &[(Address, Vec<u8>)]) -> Vec<u8> {
    let list = adverts.iter().fold(Msg::default(), |m, (address, data)| {
        let number = address.iter().fold(0u64, |v, b| (v << 8) | u64::from(*b));
        m.bytes(1, &Msg::default().varint(1, number).varint(2, 119).varint(3, 0).bytes(4, data).0)
    });
    framed(93, &list.0)
}

/// An ESP32 in clear, that passes the Bluetooth on (or not).
fn proxy(flags: u64) {
    testing::answer_sent(move |_, data| {
        let (mut buf, mut out) = (data.to_vec(), vec![]);
        while let Ok(Some(Frame::Plain(kind, msg))) = take_frame(&mut buf) {
            match kind {
                1 => out.push(framed(2, &Msg::default().varint(1, 1).varint(2, 10).string(4, "couloir").0)),
                9 => out.push(framed(10, &Msg::default().string(2, "couloir").varint(15, flags).0)),
                66 => assert_eq!(Fields(decode(&msg)).uint(1), 1, "raw advertisements"),
                _ => {}
            }
        }
        out
    });
}

fn opened(secret: Value) -> Bluetooth {
    testing::reset();
    testing::set_now(1_000_000);
    proxy(0b110_0001);
    let b: Bluetooth = testing::open(json!({"host": "192.168.1.70"}), Some(secret));
    b.describe().unwrap();
    b
}

fn say(b: &Bluetooth, address: Address, service: &str) {
    b.on_message(1, &heard(&[(address, advert(service, ""))])).unwrap();
}

fn names(b: &Bluetooth) -> Vec<(String, String, String)> {
    b.describe().unwrap().devices.into_iter().map(|d| (d.reference, d.kind, d.name)).collect()
}

#[test]
fn an_advertisement_is_cut_in_its_structures() {
    let data = advert("40 02CA09", "SBHT-003C");
    assert_eq!(advert::service(&data, bthome::SERVICE), Some(&hex("4002CA09")[..]));
    assert_eq!(advert::service(&data, 0xfe95), None);
    assert_eq!(advert::name(&data).as_deref(), Some("SBHT-003C"));
    // Padded before the answer to the scan, or cut short.
    let mut padded = vec![2, 1, 6, 0, 0, 0];
    padded.extend([4, 0x08, b'a', b'b', b'c', 9, 0x16, 0xd2]);
    assert_eq!((advert::name(&padded).as_deref(), advert::service(&padded, bthome::SERVICE)), (Some("abc"), None));
    assert_eq!(address_of("54:48:e6:8F-80a5"), Some(ADDRESS));
    assert_eq!((address_of("54:48:E6"), address_of("+4:48:E6:8F:80:A5")), (None, None));
}

fn values(service: &str) -> Vec<(u8, f64)> {
    match bthome::read(&hex(service), DOOR, |_| None) {
        Some(bthome::Heard::Reading(r)) => r.objects.iter().map(|o| (o.id, o.value)).collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_examples_of_the_format_are_read() {
    // Each example of the page of the format: object, value.
    for (data, value) in [
        ("0161", 97.0),
        ("02CA09", 25.06),
        ("451101", 27.3),
        ("57EA", -22.0),
        ("58EA", -7.7),
        ("03BF13", 50.55),
        ("2E23", 35.0),
        ("04138A01", 1008.83),
        ("05138A14", 13460.67),
        ("12E204", 1250.0),
        ("0A138A14", 1346.067),
        ("0B021B00", 69.14),
        ("5C02FBFFFF", -12.78),
        ("4D12138A14", 344_593.17),
        ("0C020C", 3.074),
        ("5D02EA", -5.63),
        ("3F020C", 307.4),
        ("1A01", 1.0),
    ] {
        assert_eq!(values(&format!("40{data}")), [(u8::from_str_radix(&data[..2], 16).unwrap(), value)], "{data}");
    }
    // A text and a command are passed over; an object not known ends the list.
    assert_eq!(values("40 0161 530548656C6C6F 3B0201AABB 2E23"), [(0x01, 97.0), (0x2e, 35.0)]);
    assert_eq!(values("40 0161 EE01 2E23"), [(0x01, 97.0)]);
    assert_eq!(values("40 0161 02CA"), [(0x01, 97.0)], "cut short");
    assert_eq!(bthome::read(&hex("20 0161"), DOOR, |_| None), None, "version 1");
    assert_eq!(bthome::read(&[], DOOR, |_| None), None);
}

#[test]
fn an_encrypted_sensor_opens_with_its_key_only() {
    let key: bthome::Key = bytes_of(KEY).unwrap();
    let read = |data: &[u8], key: Option<bthome::Key>| bthome::read(data, ADDRESS, |a| key.filter(|_| *a == ADDRESS));
    let data = hex(ENCRYPTED);
    let Some(bthome::Heard::Reading(r)) = read(&data, Some(key)) else { panic!("not opened") };
    assert_eq!((r.counter, r.objects.iter().map(|o| o.value).collect::<Vec<_>>()), (Some(1_122_867), vec![25.06, 50.55]));
    assert_eq!(read(&data, None), Some(bthome::Heard::Locked(ADDRESS)));
    assert_eq!(read(&data, Some([0; 16])), Some(bthome::Heard::WrongKey(ADDRESS)));
    let mut changed = data;
    changed[1] ^= 1;
    assert_eq!(read(&changed, Some(key)), Some(bthome::Heard::WrongKey(ADDRESS)));
    assert_eq!(read(&hex("40 0161"), Some(key)), Some(bthome::Heard::Unsafe(ADDRESS)), "in clear with its key known");
    assert_eq!(read(&hex("41 0011"), Some(key)), None, "too short");
    // The address the sensor gives goes before the one it was heard with.
    assert!(matches!(bthome::read(&hex("42 A5808FE64854 0161"), DOOR, |_| None), Some(bthome::Heard::Reading(r)) if r.address == ADDRESS));
}

#[test]
fn a_proxy_gives_the_sensors_it_hears() {
    let b = opened(json!({}));
    assert_eq!(testing::subscribed(), ["tcp://192.168.1.70:6053"]);
    let d = b.describe().unwrap();
    assert_eq!((d.model.as_str(), d.devices.len()), ("Bluetooth · couloir", 0));
    // A thermometer, a door, and a phone that is no sensor, in two pieces.
    let all = heard(&[(ADDRESS, advert("40 0009 0161 02CA09 03BF13", "ATC_8F80A5")), (DOOR, advert("44 0001 0164 05E80300 2D01 3F0000", "SBDW-002C")), ([1; 6], vec![2, 1, 6])]);
    b.on_message(1, &all[..20]).unwrap();
    b.on_message(1, &all[20..]).unwrap();
    assert_eq!(testing::changed_count(), 1);
    let states = testing::check(&b, MANIFEST);
    assert_eq!(states["5448e68f80a5"], *json!({"temperature": 25.06, "humidity": 50.55, "battery": 97.0}).as_object().unwrap());
    assert_eq!(states["a4c138000001"], *json!({"open": true, "illuminance": 10.0, "battery": 100.0}).as_object().unwrap());
    let s = |x: &str| x.to_string();
    assert_eq!(
        names(&b),
        [
            (s("5448e68f80a5"), s("sensor"), s("ATC_8F80A5")),
            (s("a4c138000001"), s("sensor"), s("Shelly BLU Door/Window 0001")),
            (s("a4c138000001/rotation"), s("generic.sensor"), s("Shelly BLU Door/Window 0001 · inclinaison")),
        ]
    );
    // The same values again: nothing to tell.
    say(&b, ADDRESS, "40 000A 0161 02CA09 03BF13");
    assert_eq!(testing::changed_count(), 1);
}

#[test]
fn what_no_trait_describes_makes_devices_of_its_own() {
    let b = opened(json!({}));
    // A plant sensor, a probe with two temperatures, a meter, a carbon monoxide alarm.
    say(&b, [1; 6], "40 0150 142003 566400");
    say(&b, [2; 6], "40 02CA09 02D007 0C B80B");
    say(&b, [3; 6], "40 0A138A14 0B021B00 0C D659 4302 01");
    say(&b, [4; 6], "40 1700 2901");
    let states = testing::check(&b, MANIFEST);
    let of = |r: &str| Value::Object(states.get(r).cloned().unwrap_or_default());
    assert_eq!(of("010101010101/moisture"), json!({"value": 8.0, "unit": "%"}));
    assert_eq!(of("010101010101/battery"), json!({"value": 80.0, "unit": "%"}));
    assert_eq!(of("010101010101"), json!({}), "nothing of its own");
    assert_eq!((of("020202020202"), of("020202020202/temperature_2")), (json!({"temperature": 25.06}), json!({"value": 20.0, "unit": "°C"})));
    assert_eq!(of("030303030303"), json!({"power": 69.14, "energy_in": 1346.067, "voltage": 22.998, "current": 0.258}));
    assert_eq!((of("040404040404"), of("040404040404/co_alarm")), (json!({"smoke": true}), json!({"code": "no"})));
    assert_eq!(states.len(), 8);
}

#[test]
fn a_press_is_told_once_whatever_its_repeats() {
    let b = opened(json!({}));
    say(&b, DOOR, "44 0001 0164 3A01");
    // The same packet repeated, then heard late by another relay after the next one.
    say(&b, DOOR, "44 0001 0164 3A01");
    say(&b, DOOR, "44 0002 0164 3A02");
    say(&b, DOOR, "44 0001 0164 3A01");
    // Held: told once until let go. Three presses are not a press Breezone knows.
    say(&b, DOOR, "44 0003 0164 3A80");
    say(&b, DOOR, "44 0004 0164 3A80");
    say(&b, DOOR, "44 0005 0164 3A81");
    say(&b, DOOR, "44 0006 0164 3A03");
    let r = "a4c138000001".to_string();
    assert_eq!(testing::presses(), [(r.clone(), 1, "single".to_string()), (r.clone(), 1, "double".into()), (r.clone(), 1, "long".into())]);
    // The numbers go round, and one heard again much later is another press.
    say(&b, DOOR, "44 0007 3A01");
    testing::set_now(1_000_060);
    say(&b, DOOR, "44 0007 3A01");
    assert_eq!(testing::presses().len(), 5);
    let states = testing::check(&b, MANIFEST);
    assert_eq!((states[&r]["buttons"].clone(), states["a4c138000001/battery"]["value"].clone()), (json!(1), json!(100.0)));
    assert_eq!(names(&b)[0].1, "remote");
    // Four buttons, the third pressed; a thermometer whose button says nothing has none.
    say(&b, [4; 6], "44 0001 3A00 3A00 3A01 3A00");
    assert_eq!(testing::presses().last().unwrap(), &("040404040404".to_string(), 3, "single".to_string()));
    say(&b, [5; 6], "44 0001 2E23 3A00");
    let d = b.describe().unwrap().devices;
    assert_eq!(d.iter().find(|d| d.reference == "050505050505").unwrap().traits, ["environment.sensor@1"]);
}

#[test]
fn an_encrypted_sensor_without_its_key_says_so_with_its_address() {
    let b = opened(json!({}));
    say(&b, ADDRESS, ENCRYPTED);
    let states = testing::check(&b, MANIFEST);
    assert_eq!(states["5448e68f80a5/locked"]["text"], "54:48:E6:8F:80:A5");
    b.close();
    // Its key given: the sensor itself, in place of the notice.
    let b: Bluetooth = testing::open(json!({"host": "192.168.1.70"}), Some(json!({"sensor_keys": format!("54:48:E6:8F:80:A5={KEY}")})));
    b.describe().unwrap();
    b.on_message(2, &heard(&[(ADDRESS, advert(ENCRYPTED, ""))])).unwrap();
    let states = testing::check(&b, MANIFEST);
    assert_eq!((states.len(), &states["5448e68f80a5"]["temperature"]), (1, &json!(25.06)));
    // Sent again as it was, or in clear by someone else: nothing new.
    let before = testing::changed_count();
    b.on_message(2, &heard(&[(ADDRESS, advert(ENCRYPTED, "")), (ADDRESS, advert("40 020000", ""))])).unwrap();
    assert_eq!((testing::changed_count(), &b.read().unwrap()[0].1["temperature"]), (before, &json!(25.06)));
    // One garbled advertisement does not take the key back, three do.
    let garbled = ENCRYPTED.replacen("e4", "e5", 1);
    for _ in 0..2 {
        b.on_message(2, &heard(&[(ADDRESS, advert(&garbled, ""))])).unwrap();
    }
    assert!(b.read().unwrap()[0].1.contains_key("temperature"));
    b.on_message(2, &heard(&[(ADDRESS, advert(&garbled, ""))])).unwrap();
    assert!(b.read().unwrap()[0].1.contains_key("text"));
}

#[test]
fn sensors_are_kept_with_their_source_only() {
    let b = opened(json!({}));
    say(&b, DOOR, "44 0001 0164 2D01");
    say(&b, ADDRESS, "40 02CA09");
    b.close();
    let kept = testing::swap_store(HashMap::new());
    let other: Bluetooth = testing::open(json!({"host": "192.168.1.70"}), None);
    assert!(other.describe().unwrap().devices.is_empty(), "another home has none of them");
    testing::swap_store(kept);
    // Later: a door that has not moved still says how it is, a silent thermometer nothing.
    testing::set_now(1_000_000 + 7_200);
    let b: Bluetooth = testing::open(json!({"host": "192.168.1.70"}), None);
    assert_eq!(b.describe().unwrap().devices.len(), 2);
    let states = testing::check(&b, MANIFEST);
    assert_eq!((states.len(), &states["a4c138000001"]["open"]), (1, &json!(true)));
    // What is kept and cannot be read is left out.
    assert!(Sensors::from_bytes(b"{").devices().is_empty());
    assert!(Sensors::from_bytes(br#"{"zz": {}, "54:48:E6:8F:80:A5": 3}"#).devices().is_empty());
}

#[test]
fn a_relay_that_cannot_hear_says_why() {
    testing::reset();
    proxy(0);
    let b: Bluetooth = testing::open(json!({"host": "192.168.1.70"}), None);
    assert!(matches!(b.describe(), Err(Error::Unsupported(m)) if m.contains("bluetooth_proxy")));
    // An encrypted one, without its key.
    testing::reset();
    testing::answer_sent(|_, _| vec![vec![0x01, 0x00, 0x01, 0x00]]);
    let b: Bluetooth = testing::open(json!({"host": "192.168.1.70"}), None);
    assert!(matches!(b.describe(), Err(Error::Invalid(m)) if m.contains("clé d'API")));
    // A Shelly of the first generation.
    testing::reset();
    testing::answer_json("GET", "http://192.168.1.71/shelly", &json!({"type": "SHSW-1", "mac": "AABBCCDDEEFF"}));
    let b: Bluetooth = testing::open(json!({"host": "192.168.1.71"}), None);
    assert!(matches!(b.describe(), Err(Error::Unsupported(m)) if m.contains("première génération")));
    for (config, secret) in
        [(json!({"host": " , "}), json!({})), (json!({"host": "a"}), json!({"key": "court"})), (json!({"host": "a"}), json!({"sensor_keys": "54:48:E6:8F:80:A5=12"}))]
    {
        assert!(matches!(Bluetooth::open(config, Some(secret)), Err(Error::Invalid(_))));
    }
}

/// A Shelly, its scripts as its RPC gives them.
#[derive(Default)]
struct Fake {
    code: Option<String>,
    running: bool,
    calls: Vec<String>,
}

fn shelly(bluetooth: bool, code: Option<&str>) -> Rc<RefCell<Fake>> {
    let fake = Rc::new(RefCell::new(Fake { code: code.map(str::to_string), running: code.is_some(), calls: vec![] }));
    let state = Rc::clone(&fake);
    testing::answer_json("GET", "http://192.168.1.80/shelly", &json!({"name": "Entrée", "id": "shellyplus1-aabbccddeeff", "gen": 2}));
    testing::answer_sent(move |_, data| {
        let q: Value = serde_json::from_slice(data).unwrap();
        let mut f = state.borrow_mut();
        let method = q["method"].as_str().unwrap();
        f.calls.push(method.to_string());
        let result = match method {
            "BLE.GetConfig" => json!({"enable": bluetooth}),
            "Script.List" => {
                json!({"scripts": f.code.iter().map(|_| json!({"id": 3, "name": "breezone-bluetooth", "running": f.running})).chain([json!({"id": 1, "name": "à moi", "running": true})]).collect::<Vec<_>>()})
            }
            "Script.Create" => {
                f.code = Some(String::new());
                json!({"id": 3})
            }
            "Script.GetCode" => {
                let code = f.code.clone().unwrap_or_default();
                if code.is_empty() {
                    return vec![json!({"id": q["id"], "error": {"code": -103, "message": "no code"}}).to_string().into_bytes()];
                }
                let from = q["params"]["offset"].as_u64().unwrap() as usize;
                let end = (from + 500).min(code.len());
                json!({"data": code[from..end], "left": code.len() - end})
            }
            "Script.PutCode" => {
                assert!(!f.running, "it must be stopped first");
                let part = q["params"]["code"].as_str().unwrap();
                let mut code = if q["params"]["append"] == true { f.code.clone().unwrap_or_default() } else { String::new() };
                code.push_str(part);
                f.code = Some(code);
                json!({"len": 1})
            }
            "Script.Start" | "Script.Stop" => {
                f.running = method == "Script.Start";
                json!({"was_running": !f.running})
            }
            "Script.Delete" => {
                assert_eq!(q["params"]["id"], 3);
                f.code = None;
                json!(null)
            }
            "Script.GetStatus" => json!({"id": 3, "running": f.running}),
            other => panic!("{other}"),
        };
        // An event may come before the answer.
        vec![br#"{"method":"NotifyStatus","params":{}}"#.to_vec(), json!({"id": q["id"], "result": result}).to_string().into_bytes()]
    });
    fake
}

#[test]
fn a_shelly_passes_on_what_it_hears_through_a_script() {
    testing::reset();
    testing::set_now(1_000_000);
    let fake = shelly(true, None);
    let config = json!({"host": "192.168.1.80"});
    let b: Bluetooth = testing::open(config.clone(), None);
    assert_eq!(b.describe().unwrap().model, "Bluetooth · Entrée");
    assert_eq!(testing::subscribed(), ["ws://192.168.1.80/rpc"]);
    assert_eq!(fake.borrow().code.as_deref(), Some(include_str!("relay.js")));
    assert!(fake.borrow().running);
    let event = |name: &str| {
        let data = STANDARD.encode(advert("44 0001 0164 2D00", ""));
        json!({"src": "shellyplus1", "method": "NotifyEvent", "params": {"events": [{"component": "script:3", "event": name, "data": [["a4:c1:38:00:00:01", data, ""], ["?", "?", ""]]}]}}).to_string()
    };
    b.on_message(1, event("autre").as_bytes()).unwrap();
    assert!(b.read().unwrap().is_empty(), "the event of another script");
    b.on_message(1, event("breezone-bluetooth").as_bytes()).unwrap();
    assert_eq!(testing::check(&b, MANIFEST)["a4c138000001"]["open"], false);
    // Its script stopped by someone: noticed, then started again.
    fake.borrow_mut().running = false;
    testing::set_now(1_000_031);
    b.read().unwrap();
    while let Ok(m) = host::receive(1, 0) {
        b.on_message(1, &m).unwrap();
    }
    b.read().unwrap();
    assert!(fake.borrow().running);
    // Already there and the same: not written again. An older one: replaced.
    let writes = |f: &Rc<RefCell<Fake>>| f.borrow().calls.iter().filter(|c| *c == "Script.PutCode").count();
    let before = writes(&fake);
    testing::open::<Bluetooth>(config.clone(), None).describe().unwrap();
    assert_eq!(writes(&fake), before);
    fake.borrow_mut().code = Some("let old;".into());
    testing::open::<Bluetooth>(config.clone(), None).describe().unwrap();
    assert_eq!(fake.borrow().code.as_deref(), Some(include_str!("relay.js")));
    // The source removed: the script goes, the user's stays.
    Bluetooth::forget(config, None).unwrap();
    assert_eq!(fake.borrow().code, None);
}

#[test]
fn a_shelly_whose_bluetooth_is_off_is_left_as_it_is() {
    testing::reset();
    let fake = shelly(false, None);
    let b: Bluetooth = testing::open(json!({"host": "192.168.1.80"}), None);
    assert!(matches!(b.describe(), Err(Error::Invalid(m)) if m.contains("éteint")));
    assert_eq!(fake.borrow().calls, ["BLE.GetConfig"]);
}

#[test]
fn two_relays_make_one_sensor_and_one_alone_is_enough() {
    testing::reset();
    testing::set_now(1_000_000);
    proxy(0b110_0001);
    let b: Bluetooth = testing::open(json!({"host": "192.168.1.70, http://192.168.1.71/, 192.168.1.70"}), None);
    assert_eq!(b.describe().unwrap().model, "Bluetooth · couloir, couloir");
    for line in [1, 2] {
        b.on_message(line, &heard(&[(DOOR, advert("44 0001 3A01", ""))])).unwrap();
    }
    assert_eq!((testing::presses().len(), names(&b).len()), (1, 1));
    // One leaves: the other still hears.
    b.on_message(1, &framed(5, &[])).unwrap();
    b.on_message(1, &heard(&[(ADDRESS, advert("40 02CA09", ""))])).unwrap();
    assert_eq!(names(&b).len(), 1, "its line is closed");
    b.on_message(2, &heard(&[(ADDRESS, advert("40 02CA09", ""))])).unwrap();
    assert_eq!(names(&b).len(), 2);
}
