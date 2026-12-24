use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const AT: &str = "http://192.168.1.60:49152";

const DESCRIPTION: &str = r#"<?xml version="1.0"?><root xmlns="urn:schemas-upnp-org:device-1-0"><device><deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType><friendlyName>Ampli du salon</friendlyName><manufacturer>Cambridge Audio</manufacturer><modelName>CXN</modelName><UDN>uuid:4D494342</UDN><serviceList><service><serviceType>urn:schemas-upnp-org:service:RenderingControl:1</serviceType><SCPDURL>/rc.xml</SCPDURL><controlURL>/ctl/rc</controlURL></service><service><serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType><SCPDURL>/av.xml</SCPDURL><controlURL>ctl/av</controlURL></service></serviceList></device></root>"#;
const SCPD: &str = r#"<scpd xmlns="urn:schemas-upnp-org:service-1-0"><serviceStateTable><stateVariable><name>Volume</name><dataType>ui2</dataType><allowedValueRange><minimum>0</minimum><maximum>30</maximum></allowedValueRange></stateVariable></serviceStateTable></scpd>"#;
const DIDL: &str = r#"<DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/"><item id="1"><dc:title>Blue &amp; Green</dc:title><dc:creator>Miles Davis</dc:creator><upnp:album>Kind of Blue</upnp:album><upnp:albumArtURI>/art/1.jpg</upnp:albumArtURI></item></DIDL-Lite>"#;

type Log = Rc<RefCell<Vec<(String, String)>>>;

/// A renderer in `state`; the actions it is asked, with what they carry.
fn renderer(state: &'static str, can: &'static str) -> (Dlna, Log) {
    testing::reset();
    testing::answer("GET", &format!("{AT}/description.xml"), 200, DESCRIPTION);
    testing::answer("GET", &format!("{AT}/rc.xml"), 200, SCPD);
    let log = Log::default();
    for path in ["/ctl/rc", "/ctl/av"] {
        let kept = Rc::clone(&log);
        testing::respond("POST", &format!("{AT}{path}"), move |headers, body| {
            let action = headers.iter().find(|(k, _)| *k == "SOAPAction").unwrap().1.trim_matches('"').split('#').nth(1).unwrap().to_string();
            let fields = match action.as_str() {
                "GetTransportInfo" => format!("<CurrentTransportState>{state}</CurrentTransportState>"),
                "GetCurrentTransportActions" => format!("<Actions>{can}</Actions>"),
                "GetVolume" => "<CurrentVolume>15</CurrentVolume>".into(),
                "GetMute" => "<CurrentMute>0</CurrentMute>".into(),
                "GetTransportSettings" => "<PlayMode>REPEAT_ALL</PlayMode>".into(),
                "GetPositionInfo" => format!("<TrackDuration>0:05:37</TrackDuration><TrackMetaData>{}</TrackMetaData><RelTime>0:01:02.500</RelTime>", upnp::escape(DIDL)),
                _ => String::new(),
            };
            if !action.starts_with("Get") {
                kept.borrow_mut().push((action.clone(), String::from_utf8_lossy(body).into_owned()));
            }
            let xml = format!(
                r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><u:{action}Response xmlns:u="x">{fields}</u:{action}Response></s:Body></s:Envelope>"#
            );
            host::Answer { status: 200, headers: vec![], body: xml.into_bytes() }
        });
    }
    (testing::open(json!({"host": format!("{AT}/description.xml")}), None), log)
}

fn act(d: &Dlna, action: &str, params: Value) {
    d.act("player", "media.player", action, params.as_object().unwrap()).unwrap();
}

fn names(log: &Log) -> Vec<String> {
    log.borrow().iter().map(|(a, _)| a.clone()).collect()
}

#[test]
fn what_plays_and_a_volume_on_its_own_scale() {
    let (d, log) = renderer("PLAYING", "Play,Stop,Pause");
    let told = d.describe().unwrap();
    assert_eq!((told.model.as_str(), told.identity.as_deref(), told.devices[0].name.as_str()), ("Cambridge Audio CXN", Some("4D494342"), "Ampli du salon"));
    let all = testing::check(&d, MANIFEST);
    let s = &all["player"];
    assert_eq!((&s["playing"], &s["volume"], &s["muted"], &s["repeat"]), (&json!(true), &json!(50), &json!(false), &json!("all")));
    assert_eq!((&s["title"], &s["artist"], &s["album"]), (&json!("Blue & Green"), &json!("Miles Davis"), &json!("Kind of Blue")));
    assert_eq!((&s["art"], &s["track_duration"], &s["track_position"]), (&json!(format!("{AT}/art/1.jpg")), &json!(337), &json!(62)));
    act(&d, "set", json!({"volume": 100}));
    assert!(log.borrow()[0].1.contains("<DesiredVolume>30</DesiredVolume>"));
}

#[test]
fn a_file_is_played_once_what_played_is_stopped() {
    let (d, log) = renderer("PAUSED_PLAYBACK", "Play,Stop");
    act(&d, "play_url", json!({"url": "http://192.168.1.2/a.flac?x=1&y=2", "title": "A < B"}));
    assert_eq!(names(&log), ["Stop", "SetAVTransportURI", "Play"]);
    let sent = log.borrow()[1].1.clone();
    assert!(sent.contains("<CurrentURI>http://192.168.1.2/a.flac?x=1&amp;y=2</CurrentURI>"), "{sent}");
    assert!(sent.contains("audio/flac") && sent.contains("&lt;dc:title&gt;A &amp;lt; B&lt;/dc:title&gt;"), "{sent}");
}

#[test]
fn a_radio_that_cannot_pause_is_stopped() {
    let (d, log) = renderer("PLAYING", "Stop");
    act(&d, "set", json!({"playing": false}));
    let (d2, log2) = renderer("PLAYING", "Stop,Pause");
    act(&d2, "set", json!({"playing": false}));
    drop(d);
    assert_eq!((names(&log), names(&log2)), (vec!["Stop".to_string()], vec!["Pause".to_string()]));
}

#[test]
fn turning_the_repeat_on_ends_the_shuffle_and_the_reverse() {
    let (d, log) = renderer("PLAYING", "");
    act(&d, "play_mode", json!({"shuffle": true}));
    act(&d, "play_mode", json!({"shuffle": false}));
    act(&d, "play_mode", json!({"repeat": "one"}));
    let modes: Vec<String> = log.borrow().iter().map(|(_, b)| b.split("<NewPlayMode>").nth(1).unwrap().split('<').next().unwrap().to_string()).collect();
    assert_eq!(modes, ["SHUFFLE", "REPEAT_ALL", "REPEAT_ONE"]);
}

#[test]
fn found_by_its_answer_unless_a_module_of_its_own_drives_it() {
    renderer("STOPPED", "");
    let hello = |ip: &str, from: &str| {
        let answer = format!("HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=1800\r\nLocation: http://{ip}:49152/description.xml\r\n\r\n");
        let hex: String = answer.bytes().map(|b| format!("{b:02x}")).collect();
        Dlna::identify(from, Some(&json!({"udp": {"port": 1900, "reply": hex}})))
    };
    let f = hello("192.168.1.60", "192.168.1.60").unwrap();
    assert_eq!((f.device_id.as_deref(), f.host.as_deref()), (Some("4D494342"), Some("http://192.168.1.60:49152/description.xml")));
    // An answer that sends elsewhere (another device, another network) is not followed.
    assert!(hello("192.168.1.61", "192.168.1.60").is_none());
    testing::answer("GET", &format!("{AT}/description.xml"), 200, DESCRIPTION.replace("Cambridge Audio", "Sonos, Inc."));
    assert!(hello("192.168.1.60", "192.168.1.60").is_none());
}

#[test]
fn an_address_next_to_the_description_or_from_the_root() {
    let at = "http://192.168.1.60:80/upnp/dmr.xml";
    assert_eq!(upnp::join(at, "ctl/av"), "http://192.168.1.60:80/upnp/ctl/av");
    assert_eq!(upnp::join(at, "/ctl/av"), "http://192.168.1.60:80/ctl/av");
    assert_eq!(upnp::join("http://192.168.1.60:80/dmr.xml", "ctl"), "http://192.168.1.60:80/ctl");
}

#[test]
fn another_player_at_the_same_address_is_not_taken_for_it() {
    renderer("STOPPED", "");
    let at = |id: &str| -> Dlna { testing::open(json!({"host": format!("{AT}/description.xml"), "device_id": id}), None) };
    assert!(at("OTHER").read().is_err());
    let identity = at("").describe().unwrap().identity.unwrap();
    assert!(at(&identity).read().is_ok(), "the identity Breezone kept is its own");
}

#[test]
fn times() {
    assert_eq!((seconds("0:03:25.500"), seconds("NOT_IMPLEMENTED"), hms(3_725).as_str()), (Some(205), None, "1:02:05"));
}
