use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::cell::RefCell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

type Calls = Rc<RefCell<Vec<Value>>>;

/// A Kodi that plays `item` (nothing when null), and the calls it received.
fn kodi(host_: &str, item: Value) -> Calls {
    let calls: Calls = Rc::default();
    let kept = Rc::clone(&calls);
    testing::respond("POST", &format!("http://{host_}:8080/jsonrpc"), move |headers, body| {
        if !headers.iter().any(|(n, v)| *n == "Authorization" && *v == "Basic a29kaTpzZWNyZXQ=") {
            return Answer { status: 401, headers: vec![], body: vec![] };
        }
        let q: Value = breezone_module_sdk::serde_json::from_slice(body).unwrap();
        kept.borrow_mut().push(json!([q["method"], q["params"]]));
        let result = match q["method"].as_str().unwrap() {
            "Application.GetProperties" => json!({"volume": 70, "muted": false, "name": "Kodi", "version": {"major": 21, "minor": 1}}),
            "Player.GetActivePlayers" if item.is_null() => json!([]),
            "Player.GetActivePlayers" => json!([{"playerid": 2, "type": "picture"}, {"playerid": 1, "type": "video"}]),
            "Player.GetProperties" => json!({"speed": 1}),
            "Player.GetItem" => json!({"item": item}),
            _ => json!("OK"),
        };
        Answer { status: 200, headers: vec![], body: json!({"id": 1, "jsonrpc": "2.0", "result": result}).to_string().into_bytes() }
    });
    calls
}

fn source(host_: &str) -> Kodi {
    testing::open(json!({"host": host_, "username": "kodi"}), Some(json!({"password": "secret"})))
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn an_episode_plays() {
    testing::reset();
    kodi("10.0.1.1", json!({"type": "episode", "title": "Pilot", "label": "Pilot", "showtitle": "The Expanse", "season": 1, "episode": 2, "artist": []}));
    let k = source("10.0.1.1");
    assert_eq!(k.describe().unwrap().firmware.as_deref(), Some("21.1"));
    let s = testing::check(&k, MANIFEST);
    assert_eq!(s[PLAYER], params(json!({"on": true, "model": "Kodi", "volume": 70, "muted": false, "playing": true, "title": "The Expanse · S01E02 · Pilot"})));
}

#[test]
fn titles_of_a_song_and_of_a_channel() {
    assert_eq!(title(&json!({"type": "song", "title": "Aerodynamic", "artist": ["Daft Punk"]})), "Aerodynamic — Daft Punk");
    assert_eq!(title(&json!({"type": "channel", "label": "Arte", "title": "Le journal"})), "Arte · Le journal");
    assert_eq!(title(&json!({"type": "unknown", "label": "film.mkv", "title": ""})), "film.mkv");
}

#[test]
fn volume_keys_and_nothing_playing() {
    testing::reset();
    let calls = kodi("10.0.1.2", Value::Null);
    let k = source("10.0.1.2");
    assert_eq!(k.read().unwrap()[0].1["playing"], json!(false));
    calls.borrow_mut().clear();
    k.act(PLAYER, "media.tv", "set", &params(json!({"volume": 35, "muted": true}))).unwrap();
    k.act(PLAYER, "media.tv", "key", &params(json!({"key": "ok"}))).unwrap();
    assert_eq!(*calls.borrow(), [json!(["Application.SetVolume", {"volume": 35}]), json!(["Application.SetMute", {"mute": true}]), json!(["Input.Select", {}])]);
    assert!(matches!(k.act(PLAYER, "media.tv", "key", &params(json!({"key": "play_pause"}))), Err(Error::Invalid(_))), "nothing to pause");
    assert!(matches!(k.act(PLAYER, "media.tv", "set", &params(json!({"on": false}))), Err(Error::Unsupported(_))));
}

#[test]
fn a_wrong_password_and_two_installations() {
    testing::reset();
    let (a, b) = (kodi("10.0.1.3", Value::Null), kodi("10.0.1.4", Value::Null));
    let wrong: Kodi = testing::open(json!({"host": "10.0.1.3"}), None);
    assert!(matches!(wrong.describe(), Err(Error::Invalid(_))));
    source("10.0.1.3").act(PLAYER, "media.tv", "key", &params(json!({"key": "home"}))).unwrap();
    assert_eq!((a.borrow().len(), b.borrow().len()), (1, 0));
}

#[test]
fn its_port_is_kept_when_found() {
    assert_eq!(address("192.168.1.9").as_deref(), Some("192.168.1.9:8080"));
    assert_eq!(address("http://kodi.local:8081/").as_deref(), Some("kodi.local:8081"));
    assert!(address("kodi local").is_none());
    let f = Kodi::identify("192.168.1.9", Some(&json!({"name": "Salon", "port": 8081}))).unwrap();
    assert_eq!(f.host.as_deref(), Some("192.168.1.9:8081"));
}
