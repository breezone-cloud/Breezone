use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
const AT: &str = "http://192.168.1.80:8090";

fn speaker(playing: &str) -> SoundTouch {
    testing::reset();
    let get = |path: &str, xml: &str| testing::answer("GET", &format!("{AT}/{path}"), 200, format!(r#"<?xml version="1.0" encoding="UTF-8" ?>{xml}"#));
    get(
        "info",
        r#"<info deviceID="689E19000001"><name>Salon &amp; cuisine</name><type>SoundTouch 20</type><components><component><componentCategory>SCM</componentCategory><softwareVersion>27.0.6</softwareVersion></component></components></info>"#,
    );
    get("volume", r#"<volume deviceID="689E19000001"><targetvolume>31</targetvolume><actualvolume>30</actualvolume><muteenabled>false</muteenabled></volume>"#);
    get(
        "presets",
        r#"<presets><preset id="1"><ContentItem source="TUNEIN" type="stationurl" location="/v1/playback/station/s1" isPresetable="true"><itemName>FIP</itemName><containerArt>http://cdn/fip.png</containerArt></ContentItem></preset></presets>"#,
    );
    get(
        "sources",
        r#"<sources deviceID="689E19000001"><sourceItem source="AUX" sourceAccount="AUX" status="READY">AUX IN</sourceItem><sourceItem source="BLUETOOTH" status="UNAVAILABLE"/><sourceItem source="SPOTIFY" status="UNAVAILABLE"/></sources>"#,
    );
    get("now_playing", playing);
    for path in ["key", "volume", "select"] {
        testing::answer("POST", &format!("{AT}/{path}"), 200, "<status/>");
    }
    testing::open(json!({"host": "192.168.1.80"}), None)
}

const RADIO: &str = r#"<nowPlaying deviceID="689E19000001" source="TUNEIN"><ContentItem source="TUNEIN"><itemName>FIP</itemName></ContentItem><track>So What</track><artist>Miles Davis</artist><stationName>FIP</stationName><art artImageStatus="IMAGE_PRESENT">http://cdn/a.jpg</art><time total="0">12</time><playStatus>PLAY_STATE</playStatus></nowPlaying>"#;
const STANDBY: &str = r#"<nowPlaying deviceID="689E19000001" source="STANDBY"><ContentItem source="STANDBY" isPresetable="true" /></nowPlaying>"#;

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn posts() -> Vec<String> {
    testing::requests().into_iter().filter(|r| r.starts_with("POST")).collect()
}

#[test]
fn a_radio_with_its_presets_and_inputs() {
    let s = speaker(RADIO);
    let d = s.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref(), d.devices[0].name.as_str()), ("Bose SoundTouch 20", Some("689E19000001"), "Salon & cuisine"));
    let all = testing::check(&s, MANIFEST);
    let st = &all["689E19000001"];
    assert_eq!((&st["playing"], &st["volume"], &st["muted"]), (&json!(true), &json!(30), &json!(false)));
    assert_eq!((&st["title"], &st["artist"], &st["station"], &st["source"]), (&json!("So What"), &json!("Miles Davis"), &json!("FIP"), &json!("radio")));
    assert_eq!((&st["favorites"], &st["favorite"]), (&json!(["FIP", "AUX IN", "Bluetooth"]), &json!("FIP")));
    assert_eq!(st["art"], json!("http://cdn/a.jpg"));
}

#[test]
fn a_speaker_asleep_is_woken_to_play_and_left_alone_to_pause() {
    let s = speaker(STANDBY);
    assert_eq!(testing::check(&s, MANIFEST)["689E19000001"]["playing"], json!(false));
    s.act("689E19000001", "media.player", "set", &params(json!({"playing": false}))).unwrap();
    assert!(posts().is_empty(), "already asleep: the power key would wake it");
    s.act("689E19000001", "media.player", "set", &params(json!({"playing": true}))).unwrap();
    assert_eq!(posts().len(), 2, "a key is pressed, then released");
}

#[test]
fn the_mute_key_is_pressed_only_to_change_something() {
    let s = speaker(RADIO);
    s.act("689E19000001", "media.player", "set", &params(json!({"muted": false}))).unwrap();
    assert!(posts().is_empty());
    s.act("689E19000001", "media.player", "set", &params(json!({"muted": true}))).unwrap();
    assert_eq!(posts().len(), 2);
}

#[test]
fn a_preset_is_selected_as_the_speaker_gave_it() {
    let s = speaker(RADIO);
    let got = std::rc::Rc::new(RefCell::new(String::new()));
    let kept = std::rc::Rc::clone(&got);
    testing::respond("POST", &format!("{AT}/select"), move |_, body| {
        *kept.borrow_mut() = String::from_utf8_lossy(body).into_owned();
        host::Answer { status: 200, headers: vec![], body: vec![] }
    });
    s.act("689E19000001", "media.player", "play_favorite", &params(json!({"favorite": "FIP"}))).unwrap();
    assert!(got.borrow().starts_with(r#"<ContentItem source="TUNEIN" type="stationurl" location="/v1/playback/station/s1""#), "{}", got.borrow());
    assert!(s.act("689E19000001", "media.player", "play_favorite", &params(json!({"favorite": "Autre"}))).is_err());
}

#[test]
fn only_http_files_are_played() {
    let s = speaker(RADIO);
    testing::answer("POST", "http://192.168.1.80:8091/AVTransport/Control", 200, "");
    assert!(s.act("689E19000001", "media.player", "play_url", &params(json!({"url": "https://x/a.mp3"}))).is_err());
    s.act("689E19000001", "media.player", "play_url", &params(json!({"url": "http://192.168.1.2/a.mp3?x=1&y=2"}))).unwrap();
}

/// Two homes, two speakers: each source only shows its own.
#[test]
fn a_source_shows_only_its_own_speaker() {
    let s = speaker(RADIO);
    testing::answer("GET", "http://192.168.1.81:8090/info", 200, r#"<info deviceID="OTHER"><name>Voisin</name><type>SoundTouch 10</type></info>"#);
    let refs: Vec<String> = s.read().unwrap().into_iter().map(|(r, _)| r).collect();
    assert_eq!(refs, ["689E19000001"]);
    assert!(testing::requests().iter().all(|r| !r.contains("192.168.1.81")));
}
