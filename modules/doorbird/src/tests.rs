use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn station(host_: &str, mac: &str, relays: Value, password: &'static str) {
    let info = json!({"BHA": {"RETURNCODE": "1", "VERSION": [{"FIRMWARE": "000125", "WIFI_MAC_ADDR": mac, "RELAYS": relays, "DEVICE-TYPE": "DoorBird D101"}]}});
    for (path, body) in [
        ("info.cgi", info.to_string().into_bytes()),
        ("image.cgi", b"\xff\xd8jpeg".to_vec()),
        ("light-on.cgi", br#"{"BHA":{"RETURNCODE":"1"}}"#.to_vec()),
        ("open-door.cgi?r=1", br#"{"BHA":{"RETURNCODE":"1"}}"#.to_vec()),
    ] {
        let wanted = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("abcd0001:{password}")));
        testing::respond("GET", &format!("http://{host_}/bha-api/{path}"), move |headers, _| {
            let ok = headers.contains(&("Authorization", wanted.as_str()));
            host::Answer { status: if ok { 200 } else { 401 }, headers: vec![], body: if ok { body.clone() } else { vec![] } }
        });
    }
}

fn source(host_: &str, password: &str) -> DoorBird {
    testing::open(json!({"host": host_, "username": "abcd0001"}), Some(json!({"password": password})))
}

fn door(d: &DoorBird) -> State {
    d.read().unwrap().into_iter().find(|(r, _)| r == "door").unwrap().1
}

#[test]
fn ring_and_motion_as_they_happen() {
    testing::reset();
    testing::set_now(1_000);
    station("10.0.8.30", "1CCAE3700001", json!(["1", "2"]), "pw");
    let d = source("10.0.8.30", "pw");
    let s = testing::check(&d, MANIFEST);
    assert_eq!(s.keys().filter(|k| k.starts_with("relay-")).count(), 2);
    assert!(String::from_utf8_lossy(&testing::sent()[0].1).starts_with("GET /bha-api/monitor.cgi?ring=doorbell,motionsensor HTTP/1.1\r\nHost: 10.0.8.30\r\n"));
    // Cut anywhere.
    d.on_message(1, b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace\r\n\r\n--ioboundary\r\nContent-Type: text/plain\r\n\r\nmotionsen").unwrap();
    d.on_message(1, b"sor:H\r\n\r\n--ioboundary\r\n\r\ndoorbell:L\r\n").unwrap();
    assert_eq!((door(&d)["motion"].clone(), door(&d)["last_event"].clone()), (json!(true), json!("motion")));
    assert!(testing::presses().is_empty());
    d.on_message(1, b"doorbell:H\r\ndoorbell:H\r\n").unwrap();
    assert_eq!(testing::presses().len(), 1, "one ring");
    assert_eq!(door(&d)["last_event"], "ring");
    d.on_message(1, b"doorbell:L\r\nmotionsensor:L\r\n").unwrap();
    assert_eq!(door(&d)["motion"], false);
    // Silent: opened again.
    testing::set_now(1_300);
    d.read().unwrap();
    assert_eq!(testing::subscribed().len(), 2);
}

#[test]
fn a_refused_stream_is_not_asked_at_each_reading() {
    testing::reset();
    testing::set_now(1_000);
    station("10.0.8.31", "1CCAE3700001", json!([]), "pw");
    let d = source("10.0.8.31", "pw");
    d.read().unwrap();
    d.on_message(1, b"HTTP/1.1 403 Forbidden\r\n\r\n").unwrap();
    d.read().unwrap();
    assert_eq!(testing::subscribed().len(), 1);
    testing::set_now(1_061);
    d.read().unwrap();
    assert_eq!(testing::subscribed().len(), 2);
}

#[test]
fn door_light_picture_and_live() {
    testing::reset();
    station("10.0.8.32", "1CCAE3700001", json!(["1"]), "pw");
    let d = source("10.0.8.32", "pw");
    d.act("relay-1", "lock", "set", &State::from_iter([("locked".to_string(), json!(true))])).unwrap();
    assert!(testing::requests().is_empty(), "locking opens nothing");
    d.act("relay-1", "lock", "open", &State::new()).unwrap();
    d.act("light", "generic.button", "press", &State::new()).unwrap();
    assert!(d.act("relay-1&x=2", "lock", "open", &State::new()).is_err());
    assert_eq!(testing::requests().len(), 2);
    assert_eq!(d.picture("door").unwrap().media_type, "image/jpeg");
    let live = DoorBird::live_stream(json!({"host": "10.0.8.32:8080", "username": "abcd0001"}), Some(json!({"password": "pw"})), "door").unwrap();
    assert_eq!(live, json!({"url": "rtsp://10.0.8.32/mpeg/media.amp", "username": "abcd0001", "password": "pw"}));
}

#[test]
fn each_installation_has_its_own_station() {
    testing::reset();
    testing::set_now(1_000);
    station("10.0.8.33", "1CCAE3700001", json!(["1"]), "pw");
    station("10.0.8.34", "1CCAE3700002", json!(["1"]), "other");
    let (a, b) = (source("10.0.8.33", "pw"), source("10.0.8.34", "other"));
    a.read().unwrap();
    b.read().unwrap();
    a.on_message(1, b"motionsensor:H\n").unwrap();
    b.on_message(1, b"motionsensor:H\n").unwrap();
    assert_eq!((door(&a)["motion"].clone(), door(&b)["motion"].clone()), (json!(true), json!(false)));
    assert_ne!(a.describe().unwrap().identity, b.describe().unwrap().identity);
    assert!(matches!(source("10.0.8.34", "pw").describe(), Err(Error::Invalid(_))));
    assert!(DoorBird::identify("10.0.8.40", Some(&json!({"txt": {"macaddress": "1C:CA:E3:70:00:02"}}))).is_some_and(|f| f.mac.as_deref() == Some("1ccae3700002")));
    assert!(DoorBird::identify("10.0.8.41", Some(&json!({"name": "AXIS M1065"}))).is_none());
}
