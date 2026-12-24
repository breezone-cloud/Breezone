use super::*;
use breezone_module_sdk::{testing, Header};

const MANIFEST: &str = include_str!("../manifest.json");
const T0: i64 = 1_000_000;

fn reply(status: u16, headers: &[(&str, &str)], body: &[u8]) -> host::Answer {
    host::Answer { status, headers: headers.iter().map(|(n, v)| Header { name: n.to_string(), value: v.to_string() }).collect(), body: body.to_vec() }
}

/// A device at `host` that wants the Digest of `admin` / `password` for each path.
fn serve(host: &str, password: &'static str, path: &'static str, body: &'static [u8]) {
    testing::respond("GET", &format!("{host}{path}"), move |headers, _| {
        let challenge = reply(401, &[("WWW-Authenticate", r#"Digest qop="auth", realm="IP Camera(C1)", nonce="4e:55", stale="FALSE""#)], b"");
        let Some((_, given)) = headers.iter().find(|(n, _)| *n == "Authorization") else { return challenge };
        let cnonce = given.split("cnonce=\"").nth(1).and_then(|c| c.split('"').next()).unwrap_or_default();
        let wanted = digest::authorization("admin", password, path, &digest::challenge(&challenge).unwrap(), cnonce);
        if *given == wanted {
            reply(200, &[], body)
        } else {
            challenge
        }
    });
}

fn camera(host: &str, password: &'static str) {
    serve(
        host,
        password,
        "/ISAPI/System/deviceInfo",
        br#"<?xml version="1.0"?><DeviceInfo version="2.0" xmlns="http://www.hikvision.com/ver20/XMLSchema"><deviceName>Portail &amp; all&#233;e</deviceName><model>DS-2CD2385G1-I</model><serialNumber>S1</serialNumber><firmwareVersion>V5.6.5</firmwareVersion><deviceType>IPCamera</deviceType></DeviceInfo>"#,
    );
    serve(
        host,
        password,
        "/ISAPI/System/Video/inputs/channels",
        b"<VideoInputChannelList><VideoInputChannel><id>1</id><inputPort>1</inputPort><name>Camera 01</name></VideoInputChannel></VideoInputChannelList>",
    );
    serve(host, password, ALERTS, b"");
    serve(host, password, "/ISAPI/Streaming/channels/101/picture", b"\xff\xd8\xff\xe0jpeg");
}

fn open(host: &str, password: &str) -> Hikvision {
    testing::open(json!({"host": host}), Some(json!({"password": password})))
}

fn event(kind: &str, state: &str, channel: i64, more: &str) -> Vec<u8> {
    let xml = format!("<EventNotificationAlert version=\"2.0\"><ipAddress>192.168.1.64</ipAddress><channelID>{channel}</channelID><eventType>{kind}</eventType><eventState>{state}</eventState>{more}</EventNotificationAlert>");
    format!("--boundary\r\nContent-Type: application/xml\r\nContent-Length: {}\r\n\r\n{xml}\r\n", xml.len()).into_bytes()
}

const HEAD: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Type: multipart/mixed; boundary=boundary\r\n\r\n";

fn state(h: &Hikvision, reference: &str) -> State {
    h.read().unwrap().into_iter().find(|(r, _)| r == reference).unwrap().1
}

#[test]
fn a_digest_as_rfc_2617_computes_it() {
    let answer = reply(
        401,
        &[("WWW-Authenticate", r#"Digest realm="testrealm@host.com", qop="auth,auth-int", nonce="dcd98b7102dd2f0e8b11d0f600bfb0c093", opaque="5ccc069c403ebaf9f0171e9517f40e41""#)],
        b"",
    );
    let h = digest::authorization("Mufasa", "Circle Of Life", "/dir/index.html", &digest::challenge(&answer).unwrap(), "0a4f113b");
    assert!(h.contains(r#"response="6629fae49393a05397450978507c4ef1""#), "{h}");
    assert!(digest::challenge(&reply(401, &[("WWW-Authenticate", "Basic realm=\"x\"")], b"")).is_none());
}

#[test]
fn a_camera_and_its_events() {
    testing::reset();
    testing::set_now(T0);
    camera("192.168.1.64", "pw");
    let h = open("192.168.1.64", "pw");
    let s = testing::check(&h, MANIFEST);
    assert_eq!((s["1"]["online"].clone(), s["1"]["motion"].clone(), s["1"]["live"].clone()), (json!(true), json!(false), json!(true)));
    assert_eq!(testing::subscribed(), ["tcp://192.168.1.64:80"]);
    let asked = String::from_utf8(testing::sent()[0].1.clone()).unwrap();
    assert!(asked.starts_with("GET /ISAPI/Event/notification/alertStream HTTP/1.1\r\n") && asked.contains("Authorization: Digest username=\"admin\""), "{asked}");
    assert_eq!(h.picture("1").unwrap().data.len(), 8);

    // The heartbeat says nothing; a motion cut in two pieces, with a picture before it.
    h.on_message(1, HEAD).unwrap();
    h.on_message(1, &event("videoloss", "inactive", 1, "")).unwrap();
    assert_eq!(testing::changed_count(), 0);
    let motion = [b"--boundary\r\nContent-Type: image/jpeg\r\n\r\n\xff\xd8\xff<Event\xff\xd9\r\n".to_vec(), event("VMD", "active", 1, "")].concat();
    let (a, b) = motion.split_at(130);
    h.on_message(1, a).unwrap();
    h.on_message(1, b).unwrap();
    assert_eq!(testing::changed_count(), 1);
    let s = state(&h, "1");
    assert_eq!((s["motion"].clone(), s["last_event"].clone(), s["last_event_at"].clone()), (json!(true), json!("motion"), json!(T0)));

    h.on_message(
        1,
        &event("linedetection", "active", 1, "<DetectionRegionList><DetectionRegionEntry><detectionTarget>human</detectionTarget></DetectionRegionEntry></DetectionRegionList>"),
    )
    .unwrap();
    assert_eq!(state(&h, "1")["last_event"], json!("person"));
    h.on_message(1, &event("VMD", "inactive", 1, "")).unwrap();
    assert_eq!(state(&h, "1")["motion"], json!(true), "the person is still there");
    // Never told over: it ends by itself.
    testing::set_now(T0 + EVENT_S);
    assert_eq!(state(&h, "1")["motion"], json!(false));
    h.on_message(1, &event("fielddetection", "active", 1, "")).unwrap();
    assert_eq!(state(&h, "1")["last_event"], json!("intrusion"));

    // Silent: opened again.
    testing::set_now(T0 + EVENT_S + SILENT_S);
    h.read().unwrap();
    assert_eq!(testing::subscribed().len(), 2);
    h.on_message(1, &event("VMD", "active", 1, "")).unwrap();
    assert_eq!(state(&h, "1")["motion"], json!(false), "the old connection is not heard any more");
}

#[test]
fn a_stream_in_chunks() {
    let doc = event("VMD", "active", 1, "");
    let mut s = Stream::default();
    let mut bytes = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
    for piece in doc.chunks(70) {
        bytes.extend(format!("{:x}\r\n", piece.len()).into_bytes());
        bytes.extend(piece);
        bytes.extend(b"\r\n");
    }
    let mut found = vec![];
    for piece in bytes.chunks(33) {
        found.extend(s.feed(piece).unwrap());
    }
    assert_eq!(found.iter().filter_map(|d| alert(d)).collect::<Vec<_>>(), [alerts::Alert { channel: Some(1), event: "motion", active: true }]);
    assert_eq!(s.feed(b"0\r\n\r\n"), Err(0), "the camera ends its answer");
    assert_eq!(Stream::default().feed(b"HTTP/1.1 401 Unauthorized\r\n\r\n"), Err(401));
    assert_eq!(Stream::default().feed(&vec![b'x'; 5 << 20]), Err(0), "never kept without end");
    assert_eq!((text("<idle>2</idle><id>3</id>", "id"), text("<id/>", "id")), (Some("3".into()), None));
}

#[test]
fn a_wrong_password_is_not_tried_again() {
    testing::reset();
    testing::set_now(T0);
    camera("192.168.1.64", "pw");
    let h = open("192.168.1.64", "nope");
    assert!(matches!(h.describe(), Err(Error::Invalid(m)) if m.contains("mot de passe")));
    let asked = testing::requests().len();
    assert!(h.read().is_err() && h.picture("1").is_err());
    assert_eq!(testing::requests().len(), asked, "a camera locks the account after a few tries");
    testing::set_now(T0 + REFUSED_S);
    assert!(h.read().is_err());
    assert!(testing::requests().len() > asked);
    assert!(Hikvision::open(json!({"host": "192.168.1.64"}), None).is_err());
}

#[test]
fn a_recorder_and_its_cameras() {
    testing::reset();
    testing::set_now(T0);
    let host = "192.168.1.70";
    serve(host, "pw", "/ISAPI/System/deviceInfo", b"<DeviceInfo><deviceName>NVR</deviceName><model>DS-7608NI-K2</model><deviceType>NVR</deviceType></DeviceInfo>");
    serve(host, "pw", "/ISAPI/ContentMgmt/InputProxy/channels", b"<InputProxyChannelList><InputProxyChannel><id>1</id><name>Entr\xc3\xa9e</name></InputProxyChannel><InputProxyChannel><id>2</id></InputProxyChannel></InputProxyChannelList>");
    serve(host, "pw", "/ISAPI/ContentMgmt/InputProxy/channels/status", b"<L><InputProxyChannelStatus><id>1</id><online>true</online></InputProxyChannelStatus><InputProxyChannelStatus><id>2</id><online>false</online></InputProxyChannelStatus></L>");
    serve(host, "pw", ALERTS, b"");
    serve(host, "pw", "/ISAPI/ContentMgmt/StreamingProxy/channels/201/picture", b"\xff\xd8\xff");
    for path in ["/ISAPI/System/Video/inputs/channels", "/ISAPI/Streaming/channels/201/picture"] {
        testing::answer("GET", &format!("{host}{path}"), 404, b"".to_vec());
    }
    let h = open(host, "pw");
    let names: Vec<String> = h.describe().unwrap().devices.into_iter().map(|d| d.name).collect();
    assert_eq!(names, ["Entrée", "Caméra 2"]);
    let s = testing::check(&h, MANIFEST);
    assert_eq!((s["1"]["online"].clone(), s["2"]["online"].clone()), (json!(true), json!(false)));
    h.on_message(1, &[HEAD, &event("VMD", "active", 2, ""), &event("VMD", "active", 9, "")].concat()).unwrap();
    assert_eq!((state(&h, "1")["motion"].clone(), state(&h, "2")["motion"].clone()), (json!(false), json!(true)));
    assert_eq!(h.picture("2").unwrap().data.len(), 3);
}

#[test]
fn nothing_of_another_installation_shows() {
    testing::reset();
    testing::set_now(T0);
    camera("192.168.1.64", "one");
    camera("192.168.1.65", "two");
    for (host, codec, sub) in [
        ("192.168.1.64", &b"<S><videoCodecType>H.264</videoCodecType></S>"[..], &b"<S/>"[..]),
        ("192.168.1.65", b"<S><videoCodecType>H.265</videoCodecType></S>", b"<S><videoCodecType>H.264</videoCodecType></S>"),
    ] {
        let pw = if host.ends_with("64") { "one" } else { "two" };
        serve(host, pw, "/ISAPI/Streaming/channels/101", codec);
        serve(host, pw, "/ISAPI/Streaming/channels/102", sub);
    }
    // `…/101` is also the beginning of `…/101/picture`: the last given wins.
    serve(
        "192.168.1.64",
        "one",
        "/ISAPI/Security/adminAccesses",
        b"<L><AdminAccessProtocol><id>4</id><enabled>true</enabled><protocol>RTSP</protocol><portNo>8554</portNo></AdminAccessProtocol></L>",
    );
    testing::answer("GET", "192.168.1.65/ISAPI/Security/adminAccesses", 403, b"".to_vec());
    let live = |host: &str, pw: &str, r: &str| Hikvision::live_stream(json!({"host": host}), Some(json!({"password": pw})), r);
    assert_eq!(live("192.168.1.64", "one", "1").unwrap(), json!({"url": "rtsp://192.168.1.64:8554/Streaming/Channels/101", "username": "admin", "password": "one"}));
    assert_eq!(live("192.168.1.65", "two", "1").unwrap(), json!({"url": "rtsp://192.168.1.65:554/Streaming/Channels/102", "username": "admin", "password": "two"}));
    assert!(live("192.168.1.65", "one", "1").is_err() && live("192.168.1.64", "one", "2").is_err());

    let (a, b) = (open("192.168.1.64", "one"), open("192.168.1.65", "two"));
    a.read().unwrap();
    b.read().unwrap();
    // The first connection is that of `a`: `b` hears nothing of it.
    for h in [&a, &b] {
        h.on_message(1, &[HEAD, &event("VMD", "active", 1, "")].concat()).unwrap();
    }
    assert_eq!((state(&a, "1")["motion"].clone(), state(&b, "1")["motion"].clone()), (json!(true), json!(false)));
    let said = a.diagnostic().unwrap().to_string();
    assert!(!said.contains("192.168") && !said.contains("Portail") && !said.contains("S1") && !said.contains("one\""), "{said}");
}

#[test]
fn found_on_the_network() {
    testing::reset();
    testing::answer("GET", "http://192.168.1.64/SDK/activateStatus", 200, b"<ActivateStatus version=\"2.0\"><Activated>true</Activated></ActivateStatus>".to_vec());
    testing::answer("GET", "http://192.168.1.1/SDK/activateStatus", 200, b"<html>router</html>".to_vec());
    assert_eq!(Hikvision::identify("192.168.1.64", None).unwrap().model, "Hikvision");
    assert!(Hikvision::identify("192.168.1.1", None).is_none() && Hikvision::identify("192.168.1.2", None).is_none());
}

#[test]
fn an_account_without_the_right_is_told_what_to_give() {
    testing::reset();
    testing::set_now(T0);
    testing::answer("GET", "192.168.1.66/ISAPI/System/deviceInfo", 403, b"".to_vec());
    let said = open("192.168.1.66", "pw").describe().unwrap_err().to_string();
    assert!(said.contains("Donnez-lui ce droit"), "{said}");
}

/// As a DS-7604NI-K1/4P answers (firmware 4.75).
#[test]
fn a_recorder_without_inputs_of_its_own_gives_its_ip_cameras() {
    testing::reset();
    testing::set_now(T0);
    let host = "192.168.1.67";
    testing::answer(
        "GET",
        &format!("{host}/ISAPI/System/deviceInfo"),
        200,
        b"<DeviceInfo><deviceName>NVR</deviceName><model>DS-7604NI-K1/4P</model><deviceType>NVR</deviceType></DeviceInfo>".to_vec(),
    );
    let missing = b"<ResponseStatus><statusCode>4</statusCode><statusString>Invalid Operation</statusString><subStatusCode>notSupport</subStatusCode></ResponseStatus>";
    testing::answer("GET", &format!("{host}/ISAPI/System/Video/inputs/channels"), 403, missing.to_vec());
    let cameras = b"<InputProxyChannelList><InputProxyChannel><id>1</id><name>Cour</name></InputProxyChannel><InputProxyChannel><id>2</id><name>Garage</name></InputProxyChannel></InputProxyChannelList>";
    testing::answer("GET", &format!("{host}/ISAPI/ContentMgmt/InputProxy/channels"), 200, cameras.to_vec());
    let names: Vec<String> = open(host, "pw").describe().unwrap().devices.into_iter().map(|d| d.name).collect();
    assert_eq!(names, ["Cour", "Garage"]);
}
