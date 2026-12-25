use super::*;
use breezone_module_sdk::host::Answer;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn sessions(tv: &str, playing: bool) -> Value {
    let mut on = json!({"Id": format!("s-{tv}"), "DeviceId": format!("{tv}=="), "DeviceName": tv, "Client": "Jellyfin Android TV", "SupportsRemoteControl": true,
        "PlayState": {"VolumeLevel": 40, "IsMuted": false, "IsPaused": false}});
    if playing {
        on["NowPlayingItem"] = json!({"Id": "1", "Type": "Episode", "Name": "Pilot", "SeriesName": "Dark", "ParentIndexNumber": 1, "IndexNumber": 3});
    }
    json!([on, {"Id": "x", "DeviceId": "breezone", "DeviceName": "Breezone", "SupportsRemoteControl": true}, {"Id": "y", "DeviceId": "dash", "DeviceName": "Firefox", "SupportsRemoteControl": false}])
}

fn server(host_: &str, tv: &'static str) -> Rc<RefCell<Vec<String>>> {
    let base = format!("http://{host_}:8096");
    testing::answer_json("GET", &format!("{base}/System/Info"), &json!({"Id": host_, "ServerName": "Maison", "ProductName": "Jellyfin Server", "Version": "10.11.0"}));
    testing::answer_json("GET", &format!("{base}/Sessions"), &sessions(tv, true));
    let sent: Rc<RefCell<Vec<String>>> = Rc::default();
    let kept = Rc::clone(&sent);
    testing::respond("POST", &format!("{base}/Sessions/s-{tv}/Command"), move |headers, body| {
        assert!(headers.iter().any(|(n, v)| *n == "Authorization" && v.contains("Token=\"key1\"")));
        kept.borrow_mut().push(String::from_utf8_lossy(body).into_owned());
        Answer { status: 204, headers: vec![], body: vec![] }
    });
    testing::answer("POST", &format!("{base}/Sessions/s-{tv}/Playing/"), 204, "");
    sent
}

fn source(host_: &str) -> Jellyfin {
    testing::open(json!({"host": host_}), Some(json!({"api_key": "key1"})))
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn a_television_plays_an_episode() {
    testing::reset();
    server("10.0.2.1", "Salon");
    let j = source("10.0.2.1");
    let d = j.describe().unwrap();
    assert_eq!((d.model.as_str(), d.devices.len()), ("Jellyfin · Maison", 1), "neither Breezone nor a player that takes no command");
    let s = testing::check(&j, MANIFEST);
    assert_eq!(
        s[&d.devices[0].reference],
        params(json!({"on": true, "model": "Jellyfin Android TV", "volume": 40, "muted": false, "playing": true, "title": "Dark · S01E03 · Pilot"}))
    );
}

#[test]
fn commands_go_to_its_session() {
    testing::reset();
    let sent = server("10.0.2.2", "Salon");
    let j = source("10.0.2.2");
    let r = j.describe().unwrap().devices[0].reference.clone();
    j.act(&r, "media.tv", "set", &params(json!({"volume": 55}))).unwrap();
    j.act(&r, "media.tv", "key", &params(json!({"key": "home"}))).unwrap();
    j.act(&r, "media.tv", "key", &params(json!({"key": "play_pause"}))).unwrap();
    assert_eq!(*sent.borrow(), [r#"{"Arguments":{"Volume":"55"},"Name":"SetVolume"}"#, r#"{"Arguments":{},"Name":"GoHome"}"#]);
    assert!(testing::requests().iter().any(|q| q.ends_with("/Sessions/s-Salon/Playing/PlayPause")));
    assert!(matches!(j.act(&r, "media.tv", "set", &params(json!({"on": false}))), Err(Error::Unsupported(_))));
}

#[test]
fn a_player_no_longer_connected_stays_listed_off() {
    testing::reset();
    server("10.0.2.3", "Salon");
    let r = source("10.0.2.3").describe().unwrap().devices[0].reference.clone();
    testing::answer_json("GET", "http://10.0.2.3:8096/Sessions", &json!([]));
    // After a restart too.
    let j = source("10.0.2.3");
    assert_eq!(j.describe().unwrap().devices[0].name, "Salon");
    assert_eq!(j.read().unwrap(), [(r.clone(), params(json!({"on": false, "playing": false})))]);
    assert!(matches!(j.act(&r, "media.tv", "key", &params(json!({"key": "ok"}))), Err(Error::Unreachable(_))));
}

#[test]
fn a_refused_key_and_two_installations() {
    testing::reset();
    server("10.0.2.4", "Salon");
    let a = source("10.0.2.4").describe().unwrap();
    // Another installation has a store of its own.
    testing::swap_store(Default::default());
    server("10.0.2.5", "Chambre");
    let b = source("10.0.2.5").describe().unwrap();
    assert_eq!((a.devices[0].name.as_str(), b.devices.len(), b.devices[0].name.as_str()), ("Salon", 1, "Chambre"));
    testing::answer("GET", "http://10.0.2.6:8096/System/Info", 401, "");
    assert!(matches!(source("10.0.2.6").describe(), Err(Error::Invalid(_))));
}

#[test]
fn addresses() {
    assert_eq!(address("192.168.1.2").as_deref(), Some("http://192.168.1.2:8096"));
    assert_eq!(address("192.168.1.2:8920/").as_deref(), Some("http://192.168.1.2:8920"));
    assert_eq!(address("https://tv.example.com/jellyfin").as_deref(), Some("https://tv.example.com/jellyfin"));
    assert!(address("ftp://x").is_none() && address("").is_none());
}
