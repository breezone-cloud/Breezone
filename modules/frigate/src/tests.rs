#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
const JWT: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJhZG1pbiJ9.c2lnbmF0dXJl";

fn config() -> Value {
    json!({
        "go2rtc": {"streams": {"front_door": ["rtsp://…"], "garden_sub": ["rtsp://…"]}},
        "cameras": {
            "front_door": {"friendly_name": "Entrée", "enabled": true, "enabled_in_config": true, "objects": {"track": ["person", "car", "person"]}, "record": {"enabled": false, "enabled_in_config": true},
                "live": {"streams": {}}, "zones": {"street": {"friendly_name": null, "objects": ["car"]}, "steps": {"friendly_name": "Perron", "objects": []}}},
            "back_garden": {"enabled": true, "enabled_in_config": true, "objects": {"track": ["dog"]}, "record": {"enabled": false, "enabled_in_config": false}, "live": {"streams": {"Sub": "garden_sub"}}, "zones": {}},
            "old": {"enabled": false, "enabled_in_config": false, "objects": {"track": ["person"]}, "zones": {}}
        }
    })
}

/// A Frigate that asks for the session given; none for its open port.
fn server(base: &str, session: Option<&'static str>) {
    let pages = [
        ("/api/config", config().to_string().into_bytes()),
        (
            "/api/stats",
            json!({"cameras": {"front_door": {"camera_fps": 5.1}, "back_garden": {"camera_fps": 0.0}}, "service": {"version": "0.17.2-abcdef"}}).to_string().into_bytes(),
        ),
        ("/api/front_door/latest.jpg", b"\xff\xd8jpeg".to_vec()),
    ];
    for (path, body) in pages {
        testing::respond("GET", &format!("{base}{path}"), move |headers, _| {
            let ok = session.is_none_or(|s| headers.contains(&("Authorization", format!("Bearer {s}").as_str())));
            host::Answer { status: if ok { 200 } else { 401 }, headers: vec![], body: if ok { body.clone() } else { vec![] } }
        });
    }
    if session.is_some() {
        testing::respond("POST", &format!("{base}/api/login"), |_, body| {
            let ok = serde_json::from_slice::<Value>(body).unwrap() == json!({"user": "admin", "password": "secret"});
            let cookie = breezone_module_sdk::Header { name: "Set-Cookie".into(), value: format!("frigate_token={JWT}; HttpOnly; Path=/; SameSite=lax") };
            host::Answer { status: if ok { 200 } else { 401 }, headers: if ok { vec![cookie] } else { vec![] }, body: vec![] }
        });
    }
}

fn bench() {
    testing::reset();
    testing::set_now(10_000);
}

fn state(f: &Frigate, reference: &str) -> Option<State> {
    f.read().unwrap().into_iter().find(|(r, _)| r == reference).map(|(_, s)| s)
}

fn say(f: &Frigate, link: u32, topic: &str, payload: impl Into<Value>) {
    f.on_message(link, json!({"topic": topic, "payload": payload.into()}).to_string().as_bytes()).unwrap();
}

/// What Frigate tells when the link opens.
fn activity() -> String {
    json!({
        "front_door": {"config": {"detect": true, "record": false}, "motion": true, "objects": [{"label": "car", "stationary": true, "current_zones": ["street"]}]},
        "back_garden": {"config": {"detect": false, "record": false}, "motion": false, "objects": []}
    })
    .to_string()
}

#[test]
fn an_address_takes_the_port_of_its_sign_in() {
    for (typed, user, expected) in [
        ("192.168.1.20", false, "http://192.168.1.20:5000"),
        ("192.168.1.20", true, "https://192.168.1.20:8971"),
        ("nvr.local:8971", false, "https://nvr.local:8971"),
        ("192.168.1.20:5001/", true, "http://192.168.1.20:5001"),
        ("HTTP://192.168.1.20:8971", true, "http://192.168.1.20:8971"),
        ("https://frigate.example.com", true, "https://frigate.example.com"),
    ] {
        assert_eq!(base(typed, user).as_deref(), Some(expected), "{typed}");
    }
    assert_eq!((base("", false), base("rtsp://x", false), base("a b", true)), (None, None, None));
}

#[test]
fn cameras_zones_and_what_is_seen() {
    bench();
    server("http://192.168.1.20:5000", None);
    let f: Frigate = testing::open(json!({"host": "192.168.1.20"}), None);
    let d = f.describe().unwrap();
    assert_eq!(d.firmware.as_deref(), Some("0.17.2"));
    let names: Vec<(&str, &str)> = d.devices.iter().map(|d| (d.reference.as_str(), d.name.as_str())).collect();
    assert_eq!(
        names,
        [
            ("cam:back_garden", "Back garden"),
            ("see:back_garden:dog", "Back garden · chien"),
            ("cam:back_garden:detect", "Back garden · détection"),
            ("cam:front_door", "Entrée"),
            ("see:front_door:car", "Entrée · voiture"),
            ("see:front_door:person", "Entrée · personne"),
            ("see:steps:car", "Perron · voiture"),
            ("see:steps:person", "Perron · personne"),
            ("see:street:car", "Street · voiture"),
            ("cam:front_door:detect", "Entrée · détection"),
            ("cam:front_door:record", "Entrée · enregistrement"),
        ]
    );
    // The link opens at the first reading and asks what is seen.
    f.read().unwrap();
    assert_eq!(testing::subscribed(), ["ws://192.168.1.20:5000/ws"]);
    assert!(String::from_utf8(testing::sent()[0].1.clone()).unwrap().contains("onConnect"));
    say(&f, 1, "camera_activity", activity());
    let states = testing::check(&f, MANIFEST);
    assert_eq!((&states["cam:front_door"]["online"], &states["cam:front_door"]["motion"], &states["cam:front_door"]["live"]), (&json!(true), &json!(true), &json!(true)));
    assert_eq!((&states["cam:back_garden"]["online"], &states["cam:back_garden"]["live"]), (&json!(false), &json!(false)));
    // The car parked in the street, in the picture and in its zone.
    let mut present: Vec<&str> = states.iter().filter(|(_, s)| s.get("presence") == Some(&json!(true))).map(|(r, _)| r.as_str()).collect();
    present.sort_unstable();
    assert_eq!(present, ["see:front_door:car", "see:street:car"]);
    assert_eq!(
        (&states["cam:front_door:detect"]["on"], &states["cam:back_garden:detect"]["on"], &states["cam:front_door:record"]["on"]),
        (&json!(true), &json!(false), &json!(false))
    );

    // Then as it happens, numbers or texts.
    let before = testing::changed_count();
    say(&f, 1, "front_door/person", 1);
    say(&f, 1, "steps/person", "1");
    say(&f, 1, "events", json!({"type": "new", "after": {"camera": "front_door", "label": "person", "start_time": 9_990.5, "false_positive": false}}).to_string());
    say(&f, 1, "events", json!({"type": "end", "after": {"camera": "front_door", "label": "car", "start_time": 9_000.5}}).to_string());
    say(&f, 1, "front_door/motion", "OFF");
    assert_eq!(testing::changed_count() - before, 4);
    let camera = state(&f, "cam:front_door").unwrap();
    assert_eq!((&camera["motion"], &camera["last_event"], &camera["last_event_at"]), (&json!(false), &json!("person"), &json!(9_990)));
    assert_eq!(state(&f, "see:steps:person").unwrap()["presence"], true);
    say(&f, 1, "steps/person", 0);
    assert_eq!(state(&f, "see:steps:person").unwrap()["presence"], false);
    // The same again changes nothing, and what is not ours is left alone.
    let before = testing::changed_count();
    say(&f, 1, "steps/person", 0);
    say(&f, 1, "stats", "{}");
    say(&f, 1, "profile/state", "none");
    f.on_message(1, b"not json").unwrap();
    assert_eq!(testing::changed_count(), before);
    assert!(f.picture("cam:front_door").unwrap().data.starts_with(b"\xff\xd8"));
    assert!(f.picture("cam:other").is_err());
}

#[test]
fn a_silent_link_is_opened_again_and_says_nothing_meanwhile() {
    bench();
    server("http://192.168.1.20:5000", None);
    let f: Frigate = testing::open(json!({"host": "192.168.1.20"}), None);
    f.read().unwrap();
    say(&f, 1, "front_door/person", 1);
    testing::set_now(10_100);
    f.read().unwrap();
    assert_eq!(testing::subscribed().len(), 1);
    // Asked again what is seen: what was missed is made up for, once.
    assert_eq!(testing::sent().len(), 2);
    let before = testing::changed_count();
    say(&f, 1, "camera_activity", activity());
    say(&f, 1, "camera_activity", activity());
    assert_eq!(testing::changed_count() - before, 1);
    assert_eq!(state(&f, "see:front_door:person").unwrap()["presence"], false);
    assert_eq!(state(&f, "see:front_door:car").unwrap()["presence"], true);
    testing::set_now(10_100 + SILENT_S);
    assert_eq!(state(&f, "see:front_door:person").unwrap()["presence"], false, "told again by the new link");
    assert_eq!(testing::subscribed().len(), 2);
    say(&f, 1, "front_door/person", 1);
    assert_eq!(state(&f, "see:front_door:person").unwrap()["presence"], false, "the former link");
}

#[test]
fn the_sign_in_is_kept_renewed_and_not_insisted_on() {
    bench();
    server("https://192.168.1.20:8971", Some(JWT));
    let secret = |p: &str| Some(json!({"password": p}));
    let f: Frigate = testing::open(json!({"host": "192.168.1.20", "username": "admin"}), secret("secret"));
    f.describe().unwrap();
    f.read().unwrap();
    let logins = || testing::requests().iter().filter(|r| r.contains("/api/login")).count();
    assert_eq!(logins(), 1);
    assert!(testing::requests().contains(&"SUBSCRIBE wss://192.168.1.20:8971/ws Authorization".to_string()));
    // A session over: a new one, in the same reading.
    *f.token.borrow_mut() = Some("ey.old.token".into());
    f.read().unwrap();
    assert_eq!(logins(), 2);

    let f: Frigate = testing::open(json!({"host": "192.168.1.20", "username": "admin"}), secret("wrong"));
    for _ in 0..3 {
        assert!(matches!(f.read(), Err(Error::Invalid(_))));
    }
    assert_eq!(logins(), 3, "asked once, not at each reading");
    let f: Frigate = testing::open(json!({"host": "192.168.1.20:8971"}), None);
    let Err(Error::Invalid(m)) = f.read() else { panic!("refused") };
    assert!(m.contains("demande un utilisateur"), "{m}");
}

#[test]
fn the_switches_wait_for_the_answer() {
    bench();
    server("http://192.168.1.20:5000", None);
    let f: Frigate = testing::open(json!({"host": "192.168.1.20"}), None);
    f.read().unwrap();
    say(&f, 1, "camera_activity", activity());
    testing::answer_sent(|_, data| {
        let v: Value = serde_json::from_slice(data).unwrap();
        match v["topic"].as_str().unwrap().strip_suffix("/set") {
            Some(topic) if topic.starts_with("front_door") => {
                vec![
                    json!({"topic": "front_door/person", "payload": 1}).to_string().into_bytes(),
                    json!({"topic": format!("{topic}/state"), "payload": v["payload"]}).to_string().into_bytes(),
                ]
            }
            _ => vec![],
        }
    });
    let set = |reference: &str, on: bool| f.act(reference, "generic.switch", "set", &Map::from_iter([("on".to_string(), json!(on))]));
    set("cam:front_door:record", true).unwrap();
    assert_eq!(testing::sent().last().unwrap().1, message("front_door/recordings/set", "ON").as_bytes());
    assert_eq!(state(&f, "cam:front_door:record").unwrap()["on"], true);
    assert_eq!(state(&f, "see:front_door:person").unwrap()["presence"], true, "heard in between");
    let sent = testing::sent().len();
    set("cam:front_door:record", true).unwrap();
    assert_eq!(testing::sent().len(), sent, "already so");
    // No answer: a user that may not.
    assert!(matches!(set("cam:back_garden:detect", true), Err(Error::Invalid(_))));
    assert_eq!(state(&f, "cam:back_garden:detect").unwrap()["on"], false);
    for not in ["cam:front_door", "cam:old:detect", "see:front_door:person", "cam:front_door:zoom"] {
        assert!(set(not, true).is_err(), "{not}");
    }
}

#[test]
fn the_live_video_is_the_one_of_go2rtc() {
    bench();
    server("http://192.168.1.20:5000", None);
    let live = |reference: &str| <Frigate as Driver>::live_stream(json!({"host": "192.168.1.20"}), None, reference).map(|v| v["url"].clone());
    assert_eq!(live("cam:front_door").unwrap(), "rtsp://192.168.1.20:8554/front_door");
    assert_eq!(live("cam:back_garden").unwrap(), "rtsp://192.168.1.20:8554/garden_sub");
    assert!(live("cam:old").is_err() && live("see:front_door:person").is_err());
}

#[test]
fn the_scan_knows_both_ports() {
    bench();
    testing::answer("GET", "http://192.168.1.20:5000/api/", 200, "Frigate is running. Alive and healthy!");
    testing::answer("GET", "http://192.168.1.20:5000/api/version", 200, "0.17.2-abcdef");
    testing::answer("GET", "https://192.168.1.21:8971/login", 200, "<html><head><title>Frigate</title></head></html>");
    testing::answer("GET", "http://192.168.1.22:5000/api/", 200, "a NAS");
    let open = Frigate::identify("192.168.1.20", None).unwrap();
    assert_eq!((open.host.as_deref(), open.firmware.as_deref(), open.note), (Some("192.168.1.20:5000"), Some("0.17.2"), None));
    let closed = Frigate::identify("192.168.1.21", None).unwrap();
    assert_eq!((closed.host.as_deref(), closed.note.is_some()), (Some("192.168.1.21:8971"), true));
    assert!(Frigate::identify("192.168.1.22", None).is_none());
}
