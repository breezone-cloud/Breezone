//! The Google Cast module on the testing bench, against a device played by the bench.

use super::*;
use breezone_module_sdk::testing;
use std::cell::Cell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn say(from: &str, namespace: &str, payload: Value) -> Vec<u8> {
    Message { source: from.into(), destination: "*".into(), namespace: namespace.into(), payload: payload.to_string() }.framed()
}

fn receiver(id: &Value, app: Option<(&str, &str)>, control: &str) -> Value {
    let apps = match app {
        Some((id, name)) => json!([{"appId": id, "displayName": name, "transportId": format!("t-{id}"), "isIdleScreen": false, "namespaces": [{"name": MEDIA}]}]),
        None => json!([{"appId": "E8C28D3C", "displayName": "Backdrop", "transportId": "t-idle", "isIdleScreen": true, "namespaces": []}]),
    };
    json!({"type": "RECEIVER_STATUS", "requestId": id, "status": {"applications": apps, "volume": {"controlType": control, "level": 0.35, "muted": false}}})
}

fn media(id: &Value, state: &str) -> Value {
    json!({"type": "MEDIA_STATUS", "requestId": id, "status": [{"mediaSessionId": 7, "playerState": state, "currentTime": 12.4, "playbackRate": 1, "media": {
        "contentId": "spotify:track:1", "contentType": "audio/mpeg", "streamType": "BUFFERED", "duration": 200.5,
        "metadata": {"metadataType": 3, "title": "Une chanson", "artist": "Quelqu'un", "albumName": "Un album", "images": [{"url": "https://i.example/c.jpg"}]}}}]})
}

/// A device where `app` runs; the player of files starts when asked.
fn device_with(app: Option<(&'static str, &'static str)>, control: &'static str) {
    let launched = Rc::new(Cell::new(app));
    testing::answer_sent(move |_, data| {
        let m = wire::take(&mut data.to_vec()).unwrap().unwrap();
        let v: Value = serde_json::from_str(&m.payload).unwrap();
        let id = &v["requestId"];
        match (m.namespace.as_str(), v["type"].as_str().unwrap()) {
            (RECEIVER, "LAUNCH") => {
                launched.set(Some((PLAYER_APP, "Default Media Receiver")));
                vec![say(DEVICE, RECEIVER, receiver(id, launched.get(), control))]
            }
            (RECEIVER, _) => vec![say(DEVICE, RECEIVER, receiver(id, launched.get(), control))],
            (MEDIA, "GET_STATUS") if m.destination == format!("t-{PLAYER_APP}") => vec![say(&m.destination, MEDIA, json!({"type": "MEDIA_STATUS", "requestId": id, "status": []}))],
            (MEDIA, "PAUSE") => vec![say(&m.destination, MEDIA, media(id, "PAUSED"))],
            (MEDIA, _) if v["media"]["contentId"].as_str().is_some_and(|u| u.contains("missing")) => {
                vec![say(&m.destination, MEDIA, json!({"type": "LOAD_FAILED", "requestId": id}))]
            }
            (MEDIA, _) => vec![say(&m.destination, MEDIA, media(id, "PLAYING"))],
            _ => vec![],
        }
    });
}

/// The commands sent, by type, with where they went.
fn sent() -> Vec<(String, Value)> {
    testing::sent()
        .iter()
        .map(|(_, d)| {
            let m = wire::take(&mut d.to_vec()).unwrap().unwrap();
            (m.destination, serde_json::from_str(&m.payload).unwrap())
        })
        .collect()
}

fn open() -> Cast {
    testing::open(json!({"host": "192.0.2.10", "device_id": "abc"}), None)
}

#[test]
fn frames_go_through_in_pieces() {
    let m = Message { source: "a".into(), destination: "b".into(), namespace: "n".into(), payload: format!("{{\"é\":\"{}\"}}", "x".repeat(300)) };
    let mut stream = m.framed();
    stream.extend(m.framed());
    for cut in [1, 3, 4, 20, stream.len() / 2 - 1] {
        let mut buf = stream[..cut].to_vec();
        assert_eq!(wire::take(&mut buf), Ok(None));
        buf.extend(&stream[cut..]);
        assert_eq!(wire::take(&mut buf), Ok(Some(m.clone())));
        assert_eq!(wire::take(&mut buf), Ok(Some(m.clone())));
        assert!(buf.is_empty());
    }
    assert!(wire::take(&mut vec![0xff; 8]).is_err(), "a corrupt length");
    assert!(wire::take(&mut vec![0, 0, 0, 2, 0x12, 0x7f]).is_err(), "a field longer than its message");
}

#[test]
fn what_plays_is_read() {
    device_with(Some(("CC32E753", "Spotify")), "attenuation");
    testing::set_now(1000);
    let c = open();
    let s = testing::check(&c, MANIFEST).remove("player").unwrap();
    assert_eq!((s["playing"].clone(), s["volume"].clone(), s["muted"].clone()), (json!(true), json!(35), json!(false)));
    assert_eq!((s["title"].clone(), s["artist"].clone(), s["album"].clone()), (json!("Une chanson"), json!("Quelqu'un"), json!("Un album")));
    assert_eq!((s["station"].clone(), s["source"].clone(), s["art"].clone()), (json!("Spotify"), json!("music"), json!("https://i.example/c.jpg")));
    assert_eq!(testing::subscribed(), ["tls://192.0.2.10:8009"], "one connection for all the reads");
    testing::set_now(1010);
    let s = c.read().unwrap().remove(0).1;
    assert_eq!((s["track_position"].clone(), s["track_duration"].clone()), (json!(22), json!(200)));
}

#[test]
fn the_screen_saver_plays_nothing() {
    device_with(None, "attenuation");
    let c = open();
    let s = testing::check(&c, MANIFEST).remove("player").unwrap();
    assert_eq!(s["playing"], json!(false));
    assert!(!s.contains_key("title"));
    c.act("player", "media.player", "set", &params(json!({"playing": false}))).unwrap();
    assert!(matches!(c.act("player", "media.player", "set", &params(json!({"playing": true}))), Err(Error::Invalid(_))));
}

#[test]
fn the_pings_are_answered_and_the_changes_told() {
    device_with(Some(("CC32E753", "Spotify")), "attenuation");
    let c = open();
    c.read().unwrap();
    let told = testing::changed_count();
    c.on_message(1, &say(DEVICE, HEARTBEAT, json!({"type": "PING"}))).unwrap();
    assert_eq!(sent().last().unwrap().1, json!({"type": "PONG"}));
    assert_eq!(testing::changed_count(), told);
    // Paused from a phone, its media not told again: the title is kept.
    c.on_message(1, &say("t-CC32E753", MEDIA, json!({"type": "MEDIA_STATUS", "status": [{"mediaSessionId": 7, "playerState": "PAUSED", "currentTime": 30}]}))).unwrap();
    assert_eq!(testing::changed_count(), told + 1);
    let s = c.read().unwrap().remove(0).1;
    assert_eq!((s["playing"].clone(), s["title"].clone(), s["track_position"].clone()), (json!(false), json!("Une chanson"), json!(30)));
    // The app is left: nothing plays any more.
    c.on_message(1, &say(DEVICE, RECEIVER, receiver(&json!(0), None, "attenuation"))).unwrap();
    assert!(!c.read().unwrap().remove(0).1.contains_key("title"));
}

#[test]
fn a_silent_device_is_connected_again() {
    device_with(None, "attenuation");
    testing::set_now(1000);
    let c = open();
    c.read().unwrap();
    testing::set_now(1000 + SILENT_S);
    c.read().unwrap();
    assert_eq!(testing::subscribed().len(), 2);
    assert!(c.on_message(2, &say(DEVICE, CONNECTION, json!({"type": "CLOSE"}))).is_err());
    c.read().unwrap();
    assert_eq!(testing::subscribed().len(), 3);
}

#[test]
fn the_commands_go_to_the_app_that_plays() {
    device_with(Some(("CC32E753", "Spotify")), "attenuation");
    let c = open();
    let act = |a: &str, p: Value| c.act("player", "media.player", a, &params(p)).unwrap();
    act("set", json!({"playing": false}));
    assert_eq!(c.read().unwrap()[0].1["playing"], json!(false));
    act("next", json!({}));
    act("seek", json!({"position": 60}));
    act("set", json!({"volume": 20, "muted": true}));
    let all = sent();
    let find = |t: &str| all.iter().find(|(_, v)| v["type"] == t).cloned().unwrap();
    assert_eq!((find("PAUSE").0.as_str(), find("PAUSE").1["mediaSessionId"].clone()), ("t-CC32E753", json!(7)));
    assert_eq!(find("QUEUE_UPDATE").1["jump"], json!(1));
    assert_eq!(find("SEEK").1["currentTime"], json!(60));
    let volumes: Vec<Value> = all.iter().filter(|(to, v)| to == DEVICE && v["type"] == "SET_VOLUME").map(|(_, v)| v["volume"].clone()).collect();
    assert_eq!(volumes, [json!({"level": 0.2}), json!({"muted": true})]);
    assert!(c.act("player", "media.player", "clear_queue", &State::new()).is_err());
}

#[test]
fn a_fixed_volume_is_refused() {
    device_with(None, "fixed");
    let c = open();
    assert!(matches!(c.act("player", "media.player", "set", &params(json!({"volume": 20}))), Err(Error::Unsupported(_))));
    assert!(!sent().iter().any(|(_, v)| v["type"] == "SET_VOLUME"));
}

#[test]
fn a_file_starts_the_player() {
    device_with(None, "attenuation");
    testing::set_lan_base("http://192.0.2.2:8080");
    let c = open();
    let song = json!({"url": "/media/a/b.flac?sig=1", "title": "B", "artist": "A", "start_ms": 1500});
    c.act("player", "media.player", "play_url", &params(song.clone())).unwrap();
    c.act("player", "media.player", "queue_url", &params(song)).unwrap();
    let all = sent();
    let (to, load) = all.iter().find(|(_, v)| v["type"] == "LOAD").unwrap();
    assert_eq!(to, &format!("t-{PLAYER_APP}"));
    assert_eq!((load["media"]["contentId"].clone(), load["media"]["contentType"].clone()), (json!("http://192.0.2.2:8080/media/a/b.flac?sig=1"), json!("audio/flac")));
    assert_eq!((load["media"]["metadata"]["artist"].clone(), load["currentTime"].clone()), (json!("A"), json!(1.5)));
    assert_eq!(all.iter().filter(|(_, v)| v["type"] == "LAUNCH").count(), 1, "started once");
    assert!(all.iter().any(|(_, v)| v["type"] == "QUEUE_INSERT"));
    for wrong in ["file:///etc/passwd", "/api/users", ""] {
        assert!(c.act("player", "media.player", "play_url", &params(json!({ "url": wrong }))).is_err());
    }
    assert!(c.act("player", "media.player", "play_url", &params(json!({"url": "http://192.0.2.3/missing.mp3"}))).is_err());
}

#[test]
fn an_announce_is_identified() {
    let one = |port: u16, md: &str| Cast::identify("192.0.2.10", Some(&json!({"port": port, "txt": {"id": "abc", "md": md, "fn": "Salon"}}))).unwrap();
    let f = one(8009, "Nest Mini");
    assert_eq!((f.model.as_str(), f.note.as_deref(), f.host.as_deref(), f.device_id.as_deref()), ("Nest Mini", Some("« Salon »"), None, Some("abc")));
    // A group of speakers answers on its own port.
    assert_eq!(one(32187, "Google Cast Group").host.as_deref(), Some("192.0.2.10:32187"));
    assert!(Cast::identify("192.0.2.10", None).is_none());
}

#[test]
fn a_wrong_address_is_refused() {
    for host_ in ["", "a b", "x/y"] {
        assert!(Cast::open(json!({ "host": host_ }), None).is_err());
    }
}
