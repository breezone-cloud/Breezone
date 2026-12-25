use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn player(host_: &str, mac: &str, name: &str) {
    let base = format!("http://{host_}:11000");
    testing::answer("GET", &format!("{base}/"), 200, "<state>ok</state>");
    let sync = format!(
        r#"<SyncStatus etag="4" volume="35" name="{name}" brand="Bluesound" modelName="NODE" model="N130" mac="{mac}" version="4.8.2" id="{host_}:11000"><zoneOptions/></SyncStatus>"#
    );
    testing::answer("GET", &format!("{base}/SyncStatus"), 200, sync);
    let status = r#"<status etag="a"><state>play</state><title1>Aerodynamic</title1><name>Aerodynamic</name><artist>Daft Punk</artist><album>Discovery</album>
        <image>/Artwork?service=LocalMusic</image><service>LocalMusic</service><secs>12.4</secs><totlen>212</totlen><shuffle>0</shuffle><repeat>2</repeat></status>"#;
    testing::answer("GET", &format!("{base}/Status"), 200, status);
    testing::answer("GET", &format!("{base}/Presets"), 200, r#"<presets prid="1"><preset id="2" name="FIP" url="RadioParadise:1" image="http://img/fip.png"/></presets>"#);
    let inputs = r#"<radiotime service="Capture"><item typeIndex="bluetooth-1" text="Bluetooth" URL="Capture%3Abluez%3Abluetooth" type="audio"/></radiotime>"#;
    testing::answer("GET", &format!("{base}/RadioBrowse?service=Capture"), 200, inputs);
}

fn source(host_: &str) -> Bluesound {
    testing::open(json!({"host": host_}), None)
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// The commands given to a player.
fn given(host_: &str) -> Vec<String> {
    let start = format!("GET http://{host_}:11000");
    let reads = ["/SyncStatus", "/Status", "/Presets", "/RadioBrowse"];
    testing::requests().iter().filter_map(|r| r.strip_prefix(&start)).filter(|p| !reads.iter().any(|x| p.starts_with(x))).map(str::to_string).collect()
}

#[test]
fn what_plays_and_its_favourites() {
    testing::reset();
    player("10.0.3.1", "90:56:82:00:11:22", "Salon");
    let b = source("10.0.3.1");
    let d = b.describe().unwrap();
    assert_eq!((d.model.as_str(), d.devices[0].name.as_str(), d.identity.as_deref()), ("Bluesound NODE", "Salon", Some("905682001122")));
    let s = testing::check(&b, MANIFEST);
    assert_eq!(
        s["905682001122"],
        params(json!({"playing": true, "volume": 35, "muted": false, "title": "Aerodynamic", "artist": "Daft Punk", "album": "Discovery", "source": "music",
            "art": "http://10.0.3.1:11000/Artwork?service=LocalMusic", "track_position": 12, "track_duration": 212, "shuffle": false, "repeat": "off",
            "favorites": ["FIP", "Bluetooth"], "favorite_arts": ["http://img/fip.png", ""]}))
    );
}

#[test]
fn commands() {
    testing::reset();
    player("10.0.3.2", "A", "Salon");
    let b = source("10.0.3.2");
    for (action, p) in [
        ("set", json!({"volume": 20, "muted": true, "playing": false})),
        ("next", json!({})),
        ("play_mode", json!({"shuffle": true, "repeat": "one"})),
        ("play_favorite", json!({"favorite": "Bluetooth"})),
        ("play_url", json!({"url": "http://10.0.0.9/a b.mp3"})),
    ] {
        b.act("a", "media.player", action, &params(p)).unwrap();
    }
    assert_eq!(
        given("10.0.3.2"),
        [
            "/Volume?level=20&tell_slaves=0",
            "/Volume?mute=1&tell_slaves=0",
            "/Pause",
            "/Skip",
            "/Shuffle?state=1",
            "/Repeat?state=1",
            "/Play?url=Capture%3Abluez%3Abluetooth",
            "/Play?url=http%3A%2F%2F10.0.0.9%2Fa%20b.mp3"
        ]
    );
    assert!(matches!(b.act("a", "media.player", "play_favorite", &params(json!({"favorite": "Nope"}))), Err(Error::Invalid(_))));
}

#[test]
fn a_radio_skips_its_own_way_and_a_refusal_is_told() {
    testing::reset();
    player("10.0.3.3", "A", "Salon");
    testing::answer(
        "GET",
        "http://10.0.3.3:11000/Status",
        200,
        r#"<status><state>stream</state><actions><action name="skip" url="/Action?service=Slacker&amp;skip=1"/></actions></status>"#,
    );
    let b = source("10.0.3.3");
    b.act("a", "media.player", "next", &State::new()).unwrap();
    assert_eq!(given("10.0.3.3"), ["/Action?service=Slacker&skip=1"]);
    testing::answer("GET", "http://10.0.3.3:11000/Play", 200, "<error><message>no queue</message></error>");
    assert!(matches!(b.act("a", "media.player", "set", &params(json!({"playing": true}))), Err(Error::Invalid(m)) if m.contains("no queue")));
}

#[test]
fn found_and_two_installations() {
    testing::reset();
    player("10.0.3.4", "AA:01", "Maison A");
    player("10.0.3.5", "BB:02", "Maison B");
    assert_eq!(Bluesound::identify("10.0.3.4", Some(&json!({"port": 11000}))).unwrap().device_id.as_deref(), Some("aa01"));
    assert!(Bluesound::identify("10.0.3.99", None).is_none());
    source("10.0.3.4").act("aa01", "media.player", "next", &State::new()).unwrap();
    assert_eq!((given("10.0.3.4").len(), given("10.0.3.5").len()), (1, 0));
    assert_eq!(source("10.0.3.5").describe().unwrap().devices[0].name, "Maison B");
}
