use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn speaker(host_: &str, serial: &str, name: &str) {
    let base = format!("http://{host_}/ipcontrol/v1");
    testing::answer("POST", &base, 200, "{}");
    testing::answer_json(
        "GET",
        &format!("{base}/devices/current"),
        &json!({"serial": serial, "deviceId": "dev-left", "deviceName": "gauche", "model": "Phantom I", "role": "FrontLeft", "release": {"version": "2.16.1"}}),
    );
    testing::answer_json("GET", &format!("{base}/systems/current"), &json!({"systemName": name}));
    testing::answer_json("GET", &format!("{base}/{VOLUME}"), &json!({"volume": 32}));
    let sources = json!({"sources": [{"sourceId": "s1", "deviceId": "dev-left", "type": "spotifyconnect"}, {"sourceId": "s2", "deviceId": "dev-left", "type": "optical"},
        {"sourceId": "s3", "deviceId": "dev-right", "type": "optical"}, {"sourceId": "s4", "deviceId": "dev-left", "type": "new_thing"}]});
    testing::answer_json("GET", &format!("{base}/{GROUP}"), &sources);
    let current = json!({"playingState": "playing", "muteState": "unmuted", "metadata": {"title": "Aerodynamic", "artist": "Daft Punk", "album": "", "coverArtUrl": "https://i.scdn.co/x"}, "source": {"sourceId": "s1", "deviceId": "dev-left"}});
    testing::answer_json("GET", &format!("{base}/{GROUP}/current"), &current);
}

fn source(host_: &str) -> Devialet {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn given(host_: &str) -> Vec<String> {
    testing::requests().iter().filter_map(|r| r.strip_prefix(&format!("POST http://{host_}/ipcontrol/v1/"))).map(str::to_string).collect()
}

#[test]
fn a_stereo_pair_plays() {
    testing::reset();
    speaker("10.0.5.1", "L09P00000XX11", "Salon");
    let d = source("10.0.5.1");
    let x = d.describe().unwrap();
    assert_eq!((x.model.as_str(), x.devices[0].name.as_str()), ("Devialet Phantom I", "Salon"));
    let s = testing::check(&d, MANIFEST);
    assert_eq!(
        s["L09P00000XX11"],
        params(json!({"playing": true, "volume": 32, "muted": false, "title": "Aerodynamic", "artist": "Daft Punk", "art": "https://i.scdn.co/x", "source": "music",
            "favorite": "Spotify Connect", "favorites": ["Spotify Connect", "Optical left", "Optical right"]}))
    );
}

#[test]
fn commands_and_a_speaker_without_source() {
    testing::reset();
    speaker("10.0.5.2", "A", "Salon");
    let d = source("10.0.5.2");
    d.act("A", "media.player", "set", &params(json!({"volume": 18, "muted": true, "playing": false}))).unwrap();
    d.act("A", "media.player", "play_favorite", &params(json!({"favorite": "Optical right"}))).unwrap();
    assert_eq!(given("10.0.5.2"), [VOLUME.to_string(), format!("{GROUP}/current/playback/mute"), format!("{GROUP}/current/playback/pause"), format!("{GROUP}/s3/playback/play")]);
    testing::answer("GET", &format!("http://10.0.5.2/ipcontrol/v1/{GROUP}/current"), 400, r#"{"error": {"code": "NoCurrentSource"}}"#);
    let s = d.read().unwrap()[0].1.clone();
    assert_eq!((s["playing"].clone(), s["volume"].clone()), (json!(false), json!(32)));
}

#[test]
fn found_and_two_installations() {
    testing::reset();
    speaker("10.0.5.3", "SA", "Maison A");
    speaker("10.0.5.4", "SB", "Maison B");
    assert_eq!(Devialet::identify("10.0.5.3", None).unwrap().device_id.as_deref(), Some("sa"));
    assert!(Devialet::identify("10.0.5.99", None).is_none());
    source("10.0.5.3").act("SA", "media.player", "next", &State::new()).unwrap();
    assert_eq!((given("10.0.5.3").len(), given("10.0.5.4").len()), (1, 0));
    assert_eq!(source("10.0.5.4").describe().unwrap().devices[0].name, "Maison B");
}
