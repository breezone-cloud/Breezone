use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

/// A WiiM over HTTPS (or an older player over HTTP, without named presets).
fn player(host_: &str, uuid: &str, name: &str, wiim: bool) {
    let at = format!("{}://{host_}/httpapi.asp?command=", if wiim { "https" } else { "http" });
    let ex = json!({"uuid": uuid, "DeviceName": name, "project": if wiim { "WiiM_Pro_with_gc4a" } else { "UP2STREAM_AMP" }, "firmware": "4.8", "plm_support": "0x12", "preset_key": "2"});
    testing::answer_json("GET", &format!("{at}getStatusEx"), &ex);
    let status = json!({"status": "play", "mode": "31", "vol": "40", "mute": "0", "loop": "4", "totlen": "212000", "curpos": "12500",
        "Title": "4165726F64796E616D6963", "Artist": "556E6B6E6F776E", "Album": "Discovery"});
    testing::answer_json("GET", &format!("{at}getPlayerStatusEx"), &status);
    testing::answer("GET", &format!("{at}setPlayerCmd:"), 200, "OK");
    testing::answer("GET", &format!("{at}MCUKeyShortClick:"), 200, "OK");
    if wiim {
        testing::answer_json("GET", &format!("{at}getPresetInfo"), &json!({"preset_num": 1, "preset_list": [{"number": 3, "name": "FIP"}]}));
    } else {
        testing::answer("GET", &format!("{at}getPresetInfo"), 200, "unknown command");
    }
}

fn source(host_: &str) -> LinkPlay {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn given(host_: &str) -> Vec<String> {
    let all = testing::requests();
    all.iter().filter(|r| r.contains(host_)).filter_map(|r| r.split("command=").nth(1)).filter(|c| !c.starts_with("get")).map(str::to_string).collect()
}

#[test]
fn a_wiim_plays() {
    testing::reset();
    player("10.0.4.1", "FF31F09E1A5020113B0A3918", "Salon", true);
    let l = source("10.0.4.1");
    assert_eq!(l.describe().unwrap().model, "WiiM Pro with gc4a");
    let s = testing::check(&l, MANIFEST);
    assert_eq!(
        s["ff31f09e1a5020113b0a3918"],
        params(json!({"playing": true, "volume": 40, "muted": false, "title": "Aerodynamic", "album": "Discovery", "source": "music", "track_duration": 212, "track_position": 12,
            "shuffle": false, "repeat": "off", "favorites": ["FIP", "Wi-Fi", "Line-in", "Optical"]}))
    );
}

#[test]
fn commands_of_an_older_player_over_http() {
    testing::reset();
    player("10.0.4.2", "FF970016A6FE22C1660AB4D8", "Bureau", false);
    let l = source("10.0.4.2");
    let r = l.describe().unwrap().devices[0].reference.clone();
    for (action, p) in [
        ("set", json!({"volume": 25, "playing": false})),
        ("play_mode", json!({"shuffle": true})),
        ("play_favorite", json!({"favorite": "Preset 2"})),
        ("play_favorite", json!({"favorite": "Optical"})),
        ("play_url", json!({"url": "http://10.0.0.9/a b&c.mp3"})),
    ] {
        l.act(&r, "media.player", action, &params(p)).unwrap();
    }
    assert_eq!(
        given("10.0.4.2"),
        [
            "setPlayerCmd:vol:25",
            "setPlayerCmd:pause",
            "setPlayerCmd:loopmode:3",
            "MCUKeyShortClick:2",
            "setPlayerCmd:switchmode:optical",
            "setPlayerCmd:play:http://10.0.0.9/a%20b%26c.mp3"
        ]
    );
    testing::answer("GET", "http://10.0.4.2/httpapi.asp?command=setPlayerCmd:next", 200, "Failed");
    assert!(matches!(l.act(&r, "media.player", "next", &State::new()), Err(Error::Invalid(_))));
}

#[test]
fn titles_plain_or_in_hexadecimal() {
    assert_eq!(title("C3A9").as_deref(), Some("é"));
    assert_eq!(title("ABBA").as_deref(), Some("ABBA"), "hexadecimal by chance, not a text");
    assert_eq!(title("unknow"), None);
}

#[test]
fn found_and_two_installations() {
    testing::reset();
    player("10.0.4.3", "AAAAAAAA1", "Maison A", true);
    player("10.0.4.4", "BBBBBBBB2", "Maison B", true);
    assert_eq!(LinkPlay::identify("10.0.4.3", None).unwrap().device_id.as_deref(), Some("aaaaaaaa1"));
    assert!(LinkPlay::identify("10.0.4.99", None).is_none());
    source("10.0.4.3").act("aaaaaaaa1", "media.player", "next", &State::new()).unwrap();
    assert_eq!((given("10.0.4.3").len(), given("10.0.4.4").len()), (1, 0));
    assert_eq!(source("10.0.4.4").describe().unwrap().devices[0].name, "Maison B");
}
