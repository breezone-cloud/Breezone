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

/// The objects of a BTHome message in clear.
fn values(service: &str) -> Vec<(u8, f64)> {
    bthome::objects(&hex(service)[1..]).iter().map(|o| (o.id, o.value)).collect()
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
    let key = bytes_of(KEY).map(Key::Full).unwrap();
    let read = |data: &[u8], key: Option<Key>| bthome::read(data, ADDRESS, |a| key.filter(|_| *a == ADDRESS));
    let data = hex(ENCRYPTED);
    let Some(Heard::Reading(r)) = read(&data, Some(key)) else { panic!("not opened") };
    assert_eq!((r.counter, r.values.iter().map(|v| v.2).collect::<Vec<_>>()), (Some(1_122_867), vec![25.06, 50.55]));
    assert_eq!(read(&data, None), Some(Heard::Locked(ADDRESS)));
    assert_eq!(read(&data, Some(Key::Full([0; 16]))), Some(Heard::WrongKey(ADDRESS)));
    let mut changed = data;
    changed[1] ^= 1;
    assert_eq!(read(&changed, Some(key)), Some(Heard::WrongKey(ADDRESS)));
    assert_eq!(read(&hex("40 0161"), Some(key)), Some(Heard::Unsafe(ADDRESS)), "in clear with its key known");
    assert_eq!(read(&hex("41 0011"), Some(key)), None, "too short");
    // The address the sensor gives goes before the one it was heard with.
    assert!(matches!(bthome::read(&hex("42 A5808FE64854 0161"), DOOR, |_| None), Some(Heard::Reading(r)) if r.address == ADDRESS));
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

fn shelly(bluetooth: Option<bool>, code: Option<&str>) -> Rc<RefCell<Fake>> {
    let fake = Rc::new(RefCell::new(Fake { code: code.map(str::to_string), running: code.is_some(), calls: vec![] }));
    let state = Rc::clone(&fake);
    testing::answer_json("GET", "http://192.168.1.80/shelly", &json!({"name": "Entrée", "id": "shellyplus1-aabbccddeeff", "gen": 2}));
    testing::answer_sent(move |_, data| {
        let q: Value = serde_json::from_slice(data).unwrap();
        let mut f = state.borrow_mut();
        let method = q["method"].as_str().unwrap();
        f.calls.push(method.to_string());
        let result = match method {
            "BLE.GetConfig" => bluetooth.map_or(json!({"rpc": {"enable": false}}), |on| json!({"enable": on, "rpc": {"enable": false}})),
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
    let fake = shelly(Some(true), None);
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
    let fake = shelly(Some(false), None);
    let b: Bluetooth = testing::open(json!({"host": "192.168.1.80"}), None);
    assert!(matches!(b.describe(), Err(Error::Invalid(m)) if m.contains("éteint")));
    assert_eq!(fake.borrow().calls, ["BLE.GetConfig"]);
    // The firmwares from 2.0 have no such setting.
    testing::reset();
    let fake = shelly(None, None);
    let b: Bluetooth = testing::open(json!({"host": "192.168.1.80"}), None);
    b.describe().unwrap();
    assert!(fake.borrow().running);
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

/// The service data of a sensor: `kind` is the service (`fe95`), as it is sent.
fn service(kind: u16, data: &[u8]) -> Vec<u8> {
    let mut out = vec![data.len() as u8 + 3, 0x16];
    out.extend(kind.to_le_bytes());
    out.extend(data);
    out
}

/// The data of a manufacturer, and the name.
fn maker(id: u16, data: &str, name: &str) -> Vec<u8> {
    let data = hex(data);
    let mut out = vec![data.len() as u8 + 3, 0xff];
    out.extend(id.to_le_bytes());
    out.extend(data);
    if !name.is_empty() {
        out.extend([name.len() as u8 + 1, 0x09]);
        out.extend(name.as_bytes());
    }
    out
}

fn address(text: &str) -> Address {
    address_of(text).unwrap()
}

/// What a Xiaomi sensor says: its values, its presses. `key`: in hexadecimal, or empty.
type Said = (Vec<(&'static str, f64)>, Vec<(u32, reading::Press)>);

fn xiaomi_says(from: &str, data: &str, key: &str) -> Said {
    let known = bytes_of(key).map(Key::Full).or_else(|| bytes_of(key).map(Key::Short));
    match xiaomi::read(&hex(data), address(from), |_| known) {
        Some(Heard::Reading(r)) => {
            assert_eq!(r.address, address(from));
            (r.values.iter().map(|v| (v.0, v.2)).collect(), r.presses)
        }
        other => panic!("{data}: {other:?}"),
    }
}

#[test]
fn xiaomi_sensors_in_clear_are_read() {
    // Messages recorded by others, from the tests of the reference implementation.
    for (from, data, expected) in [
        ("58:2D:34:3B:2E:BF", "5020aa01a3bf2e3b342d580d1004b40095020a10013b", vec![("temperature", 18.0), ("humidity", 66.1), ("battery", 59.0)]),
        ("C4:7C:8D:6B:4F:F3", "7120980012f34f6b8d7cc40d041002c400", vec![("temperature", 19.6)]),
        ("A4:C1:38:0A:03:D6", "5040d60301d6030a38c1a419100100", vec![("open", 1.0)]),
        ("A4:C1:38:07:F6:01", "5040f6070101f60738c1a40f0003640000", vec![("motion", 1.0), ("light", 1.0)]),
    ] {
        assert_eq!(xiaomi_says(from, data, "").0, expected, "{data}");
    }
    use reading::Press::{Double, Long, Single};
    // A remote, then switches of one and two buttons; both at once, held.
    for (from, data, expected) in [
        ("F8:24:41:E9:50:74", "503053013f7450e94124f8011003000000", vec![(1, Single)]),
        ("F8:24:41:E9:50:74", "503053013f7450e94124f8011003040002", vec![(5, Long)]),
        ("A4:C1:38:15:68:01", "50406815010168 1538c1a4011003000000", vec![(1, Single)]),
        ("A4:C1:38:15:69:01", "50406915010169 1538c1a4011003020000", vec![(1, Single), (2, Single)]),
        ("A4:C1:38:15:69:01", "50406915010169 1538c1a4011003010002", vec![(2, Double)]),
    ] {
        assert_eq!(xiaomi_says(from, data, "").1, expected, "{data}");
    }
    // Nothing said, a mesh device, the first format, cut short.
    for data in ["301058045a", "d04055045a", "105055045a", "5050", "505055045a0102"] {
        assert_eq!(xiaomi::read(&hex(data), DOOR, |_| None), None, "{data}");
    }
    // An object cut short, or known by no one, does not hide the others.
    assert_eq!(xiaomi_says("A4:C1:38:00:00:01", "40505b0501 0410 01b4 7777 0101 0610 02f401", "").0, [("humidity", 50.0)]);
    // A cube turned to the left is not a button pressed.
    assert!(matches!(xiaomi::read(&hex("5030e1048e54d3e63053e2011003010000"), DOOR, |_| None), Some(Heard::Reading(r)) if r.presses.is_empty() && r.buttons == 0));
}

#[test]
fn encrypted_xiaomi_sensors_open_with_their_key_only() {
    use reading::Press::{Double, Single};
    for (from, data, key, values, presses) in [
        ("A4:C1:38:02:83:F4", "58585b0550f4830238c1a495ef58763c26000097e2abb5", "e9ea895fac7cca6d30532432a516f3a8", vec![("humidity", 46.0)], vec![]),
        ("58:2D:34:12:20:89", "58586f0607892012342d585f176dd54f0200002fa453fa", "a3bfe9853dd85a620debe3620caaa351", vec![("temperature", 22.6)], vec![]),
        ("18:C2:3C:20:8E:77", "58598d0a8c778e203cc2185a273628ec32060000c4264015", "4960bb9f8711b4ffd7df1756d11427ae", vec![("motion", 1.0), ("light", 1.0)], vec![]),
        ("18:C2:3C:20:8E:77", "48598d0a927953750fed0f990600005cad2c29", "4960bb9f8711b4ffd7df1756d11427ae", vec![("motion", 0.0)], vec![]),
        ("DC:ED:83:87:12:73", "585949194f73128783eddc0b34380a0200008d49ae28", "b93eb3787eabda352edd94b667f5d5a9", vec![], vec![(2, Single)]),
        ("A4:C1:38:A1:FE:E6", "5859613ab4e6fea138c1a45905b5b90900006b8211cd", "8bdff7d0f70fa7f5c68f42157b5fd65b", vec![], vec![(1, Double)]),
        ("D0:7B:6F:27:D7:29", "4859044c019a80a275939010f0abc4fadc0600003d29c044", "653b1b10e1cb35e4ac5e60fa45f3bf29", vec![("weight", 62.25)], vec![]),
        ("8C:D0:B2:F6:BE:EF", "4859d53b0abc078ff2348c844138e930220000009e538599", "0728974d657a4b60964c1b1677f35f7c", vec![("weight", 69.9)], vec![]),
        // The first format, whose key is shorter.
        ("F8:24:41:C5:98:8B", "5830b603d28b98c54124f8c3491476757e00000099", "b853075158487ca39a5b5ea9", vec![], vec![(1, Single)]),
    ] {
        let (mut v, p) = xiaomi_says(from, data, key);
        // The impedance and the rest of a scale are left out.
        v.retain(|(k, _)| values.is_empty() || values.iter().any(|(e, _)| e == k));
        assert_eq!((v, p), (values, presses), "{data}");
        let read = |key: Option<Key>| xiaomi::read(&hex(data), address(from), |_| key);
        assert_eq!(read(None), Some(Heard::Locked(address(from))));
        assert_eq!(read(Some(Key::Full([7; 16]))), Some(Heard::WrongKey(address(from))));
        assert_eq!(read(Some(Key::Short([7; 12]))), Some(Heard::WrongKey(address(from))));
    }
    // A lock, a lamp: nothing to ask a key for.
    assert_eq!(xiaomi::read(&hex("5859e90450f4830238c1a495ef58763c26000097e2abb5"), DOOR, |_| None), None);
    assert_eq!(xiaomi::read(&hex("5040d60301d6030a38c1a419100100"), DOOR, |_| Some(Key::Full([0; 16]))), Some(Heard::Unsafe(address("A4:C1:38:0A:03:D6"))));
}

#[test]
fn the_scales_and_the_plant_sensor_have_their_own_format() {
    let scale = |kind, data: &str| xiaomi::scale(kind, &hex(data), DOOR).map(|(r, _)| r.values[0]);
    assert_eq!(scale(xiaomi::SCALE, "229e43e507040b101301"), Some(("weight", 1, 86.55)));
    assert_eq!(scale(xiaomi::BODY_SCALE, "0226b20705040f0201ac018642"), Some(("weight", 1, 85.15)));
    // In pounds; still moving; stepped off.
    assert_eq!(scale(xiaomi::SCALE, "231027e507040b101301"), Some(("weight", 1, 45.36)));
    assert_eq!((scale(xiaomi::SCALE, "029e43e507040b101301"), scale(xiaomi::SCALE, "a29e43e507040b101301")), (None, None));
    let (plant, _) = xiaomi::plant(&hex("0e006e0134a428005b"), DOOR).unwrap();
    let values: Vec<_> = plant.values.iter().map(|v| (v.0, v.2)).collect();
    assert_eq!(values, [("moisture", 14.0), ("temperature", 11.0), ("illuminance", 79012.0), ("battery", 40.0), ("conductivity", 91.0)]);
}

/// The values of a Govee sensor, with their rank, and the name it gets.
type Named = (Vec<(&'static str, u32, f64)>, String);

fn govee_says(name: &str, id: u16, data: &str) -> Option<Named> {
    let advert = maker(id, data, name);
    let own = advert::makers(&advert).next().unwrap();
    govee::read(name, own, &advert, DOOR).map(|(r, n)| (r.values, n))
}

#[test]
fn govee_thermometers_are_read() {
    let climate = |t, h, b| vec![("temperature", 1, t), ("humidity", 1, h), ("battery", 1, b)];
    for (name, id, data, values, called) in [
        // With a beacon glued to its end.
        ("GVH5075_2762", 0xec88, "000341c264004c000215494e54454c4c495f524f434b535f48575075f2ff0c", climate(21.3, 44.2, 100.0), "Govee H5075"),
        ("", 0xec88, "00034db26400", climate(21.6, 49.8, 100.0), "Govee H5075"),
        // Below zero.
        ("GVH5075_2762", 0xec88, "008041c26400", climate(-1.6, 83.4, 100.0), "Govee H5075"),
        ("Govee_H5074_5FF4", 0xec88, "00e609bc126402", climate(25.34, 47.96, 100.0), "Govee H5074"),
        ("GVH5100_7738", 1, "010103465464", climate(21.4, 61.2, 100.0), "Govee H5100"),
        ("GV51085242", 1, "010103c730640000", climate(24.7, 60.0, 100.0), "Govee H5108"),
        ("GV5140303A", 1, "0101033dee023e00", vec![("temperature", 1, 21.2), ("humidity", 1, 46.2), ("co2", 1, 574.0)], "Govee H5140"),
        ("GVH5106_4E05", 1, "01010ed13298", vec![("temperature", 1, 24.8), ("humidity", 1, 59.1), ("pm25", 1, 0.0)], "Govee H5106"),
        // What the station hears outside, and a sensor that fails: only its battery.
        ("B51782BC8", 1, "010101002af7640003", vec![("temperature", 2, 1.0), ("humidity", 2, 99.9), ("battery", 2, 100.0)], "Govee H5178"),
        ("GV51085242", 1, "010103c730e40000", vec![("battery", 1, 100.0)], "Govee H5108"),
    ] {
        assert_eq!(govee_says(name, id, data), Some((values, called.to_string())), "{name} {data}");
    }
    // Two of its six probes at a time; the third is not plugged in.
    let mut six = maker(0xaf2f, "5500644820 1a00ffffffff 20 1900 1400b1000000", "");
    six.extend([3, 0x03, 0x50, 0x55]);
    let own = advert::makers(&six).next().unwrap();
    let (r, name) = govee::read("", own, &six, DOOR).unwrap();
    assert_eq!((r.values, name.as_str()), (vec![("probe", 4, 25.0), ("battery", 1, 100.0)], "Govee H5055"));
    // A lamp of the same make, someone else's data.
    assert_eq!(govee_says("Govee_H16B0_5BB3", 0x8843, "ec0001030104"), None);
    assert_eq!(govee_says("", 0x004c, "0215"), None);
}

#[test]
fn govee_buttons_doors_and_movements_are_read() {
    let b = opened(json!({}));
    let say = |from: u8, name: &str, data: &str| b.on_message(1, &heard(&[([from; 6], maker(0xef88, data, name))])).unwrap();
    let state = |r: &str| b.read().unwrap().into_iter().find(|(x, _)| x == r).map(|(_, s)| Value::Object(s)).unwrap_or_default();
    let door = "3dec0000de4377d55e55f991496e36bdc67f8b2c27067497";
    say(1, "GV51230B3D", door);
    assert_eq!(state("010101010101"), json!({"open": true, "battery": 100.0}));
    say(1, "GV51230B3D", "3dec000159db6bd9bed7aff72a26aa4bd72dfa94573e5be9");
    // The first message again, from another relay.
    say(1, "GV51230B3D", door);
    assert_eq!(state("010101010101")["open"], false);
    // A button without its name, then its repeat much later: one press.
    let press = "f30a0024aaeaa5631b810899e1c4e1409883fe225935c464";
    say(2, "", press);
    testing::set_now(1_000_300);
    say(2, "", press);
    assert_eq!(testing::presses(), [("020202020202".to_string(), 1, "single".to_string())]);
    // A movement: its end is never told.
    say(3, "GV5121195A", "59940000f0b91937ae50b6372c866ac2f3d061e717c02cef");
    assert_eq!(state("030303030303")["motion"], true);
    testing::set_now(1_000_300 + 121);
    // A garbled one says nothing (the relay is still there).
    say(4, "GV5121195A", "59940000f0b91937ae50b6372c866ac2f3d061e717c00000");
    assert_eq!(state("030303030303")["motion"], false);
    let before = testing::changed_count();
    say(3, "GV5121195A", "59940006a3663665c8e6fd7604afe76bbfabebbfb3a3d519");
    assert_eq!((testing::changed_count(), &state("030303030303")["motion"]), (before + 1, &json!(true)), "told at once");
    assert_eq!(state("040404040404"), json!(null));
    testing::check(&b, MANIFEST);
}

#[test]
fn inkbird_and_thermopro_are_read() {
    let of = |id: u16, data: &str, name: &str| {
        let advert = maker(id, data, name);
        let own = advert::makers(&advert).next().unwrap().to_vec();
        let read = if thermopro::knows(name) { thermopro::read(name, &own, DOOR) } else { inkbird::read(name, &own, &advert, DOOR) };
        read.map(|(r, n)| (r.values.iter().map(|v| (v.0, v.1, v.2)).collect::<Vec<_>>(), n))
    };
    let climate = |t, h, b| vec![("temperature", 1, t), ("humidity", 1, h), ("battery", 1, b)];
    for (id, data, name, values, called) in [
        (2044, "c71200c83d5606", "sps", climate(20.44, 48.07, 86.0), "Inkbird IBS-TH"),
        // No humidity: an IBS-P01B.
        (2120, "000000c66e0d06", "tps", vec![("temperature", 1, 21.2), ("battery", 1, 13.0)], "Inkbird IBS-TH2"),
        (9289, "07110098d80013026401900400000000", "ITH-21-B", climate(21.6, 53.1, 100.0), "Inkbird ITH-21-B"),
        // Four probes, one below zero; two, one of them not plugged in.
        (0, "000030e2837db502ceff fa00 0401 fa00", "iBBQ", vec![("probe", 1, -5.0), ("probe", 2, 25.0), ("probe", 3, 26.0), ("probe", 4, 25.0)], "Inkbird iBBQ"),
        (1, "00005611000 07f73f800ffff", "xBBQ", vec![("probe", 1, 24.8)], "Inkbird iBBQ"),
    ] {
        assert_eq!(of(id, data, name), Some((values, called.to_string())), "{name}");
    }
    assert_eq!(of(2044, "ffff00c83d5606", "sps"), None, "a humidity that cannot be");
    let level = |b, t, h| vec![("battery", 1, b), ("temperature", 1, t), ("humidity", 1, h)];
    assert_eq!(of(61890, "001d022c", "TP357 (2142)"), Some((level(100.0, 24.1, 29.0), "ThermoPro TP357".into())));
    assert_eq!(of(65474, "ffff220b01", "TP357S (3C62)").map(|r| r.0), Some(vec![("battery", 1, 100.0)]), "nothing measured yet");
    // The probe, the air around it.
    let (values, _) = of(14848, "0030083800", "TP960R (0000)").unwrap();
    assert_eq!((values[0], values[2]), (("probe", 1, 28.0), ("probe_air", 1, 26.0)));
    let (values, _) = of(29184, "006a0a 33d3b842 0040ae42 6606ae42 6c54737744f8", "TP972S").unwrap();
    assert_eq!(values, [("probe_air", 1, 15.6), ("battery", 1, 90.0), ("probe", 1, 3.6), ("probe_middle", 1, 0.6), ("probe_end", 1, 0.6)]);
    assert_eq!(of(1, "001d022c", "TP-Link"), None);
}

#[test]
fn the_sensors_of_the_other_makers_become_devices() {
    let b = opened(json!({"sensor_keys": "F8:24:41:C5:98:8B=b853075158487ca39a5b5ea9"}));
    let say = |from: Address, data: Vec<u8>| b.on_message(1, &heard(&[(from, data)])).unwrap();
    // The address the sensor gives itself goes before the one it was heard with.
    say([9; 6], service(0xfe95, &hex("5020aa01a3bf2e3b342d580d1004b40095020a10013b")));
    say([8; 6], service(0xfe95, &hex("58585b0550f4830238c1a495ef58763c26000097e2abb5")));
    say([7; 6], service(0xfe95, &hex("5830b603d28b98c54124f8c3491476757e00000099")));
    // Its name comes alone, then its measures.
    let mut name = vec![5, 0x09];
    name.extend(b"iBBQ");
    say([6; 6], name);
    say([6; 6], maker(0, "000030e2837db5020401fa00", ""));
    let states = testing::check(&b, MANIFEST);
    let s = |x: &str| x.to_string();
    assert_eq!(
        names(&b),
        [
            (s("060606060606/probe"), s("generic.sensor"), s("Inkbird iBBQ 0606 · sonde")),
            (s("060606060606/probe_2"), s("generic.sensor"), s("Inkbird iBBQ 0606 · sonde 2")),
            (s("582d343b2ebf"), s("sensor"), s("Xiaomi LYWSDCGQ 2EBF")),
            (s("a4c1380283f4/locked"), s("generic.sensor"), s("Xiaomi LYWSD03MMC 83F4 · chiffré, clé à donner")),
            (s("f82441c5988b"), s("remote"), s("Yeelight YLKG07YL 988B")),
        ]
    );
    assert_eq!(states["060606060606/probe"], *json!({"value": 26.0, "unit": "°C"}).as_object().unwrap());
    assert_eq!(states["a4c1380283f4/locked"]["text"], "A4:C1:38:02:83:F4");
    assert_eq!(testing::presses(), [(s("f82441c5988b"), 1, s("single"))]);
}

#[test]
fn the_keys_of_xiaomi_sensors_come_from_the_account() {
    let b = opened(json!({}));
    let say = |from: &str, data: &str| b.on_message(1, &heard(&[(address(from), service(0xfe95, &hex(data)))])).unwrap();
    // A knob encrypted, and a thermometer in clear although the account has a key for it.
    let (knob, thermometer) = ("F8:24:41:C5:98:8B", "58:2D:34:3B:2E:BF");
    let clear = "5020aa01a3bf2e3b342d580d1004b40095020a10013b";
    say(knob, "5830b603d28b98c54124f8c3491476757e00000099");
    assert!(b.read().unwrap()[0].1.contains_key("text"), "it waits for its key");
    testing::account(
        "xiaomi_cloud",
        &json!({"devices": {
            "blt.3.a": {"mac": knob, "beaconkey": "b853075158487ca39a5b5ea9"},
            "blt.3.b": {"mac": thermometer, "beaconkey": "e9ea895fac7cca6d30532432a516f3a8"},
            "blt.3.c": {"mac": null, "beaconkey": null},
            "123": {"mac": "AA:BB:CC:00:11:22", "token": "t"}
        }}),
    );
    // The account linked meanwhile is read within a minute.
    testing::set_now(1_000_061);
    b.read().unwrap();
    say(knob, "5830b603d28b98c54124f8c3491476757e00000099");
    say(thermometer, clear);
    assert_eq!(testing::presses(), [("f82441c5988b".to_string(), 1, "single".to_string())]);
    let states = testing::check(&b, MANIFEST);
    assert_eq!(states["582d343b2ebf"]["temperature"], 18.0);
    assert!(!states.contains_key("f82441c5988b/locked"));
    // Once a sensor has spoken encrypted, someone else cannot speak for it in clear.
    let said = |from: &str, data: &str| b.understand(&relay::Advert { address: address(from), data: service(0xfe95, &hex(data)) }).map(|(h, _)| h);
    assert_eq!(said(knob, "5030b603d38b98c54124f8011003000000"), Some(Heard::Unsafe(address(knob))));
    assert!(!b.diagnostic().unwrap().to_string().contains("b8530751"), "no key in the diagnostic");
}
