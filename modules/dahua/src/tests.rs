#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{testing, Header};

const T0: i64 = 1_800_000_000;
const HOST: &str = "http://192.0.2.40";
const HEAD: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=myboundary\r\n\r\n";

fn reply(status: u16, headers: &[(&str, &str)], body: &[u8]) -> host::Answer {
    host::Answer { status, headers: headers.iter().map(|(n, v)| Header { name: n.to_string(), value: v.to_string() }).collect(), body: body.to_vec() }
}

/// A page that wants the Digest of `admin` / `pw`.
fn serve(path: &'static str, body: &'static [u8]) {
    testing::respond("GET", &format!("{HOST}{path}"), move |headers, _| {
        let challenge = reply(401, &[("WWW-Authenticate", r#"Digest realm="Login to 4K0123", qop="auth", nonce="153", opaque="5ccc""#)], b"");
        let Some((_, given)) = headers.iter().find(|(n, _)| *n == "Authorization") else { return challenge };
        let cnonce = given.split("cnonce=\"").nth(1).and_then(|c| c.split('"').next()).unwrap_or_default();
        if *given == digest::authorization("admin", "pw", path, &digest::challenge(&challenge).unwrap(), cnonce) {
            reply(200, &[], body)
        } else {
            challenge
        }
    });
}

fn device_of(info: &'static [u8], class: &'static [u8]) -> Dahua {
    testing::reset();
    testing::set_now(T0);
    serve("/cgi-bin/magicBox.cgi?action=getSystemInfo", info);
    serve("/cgi-bin/magicBox.cgi?action=getDeviceClass", class);
    serve("/cgi-bin/magicBox.cgi?action=getMachineName", b"name=Portail\r\n");
    serve("/cgi-bin/magicBox.cgi?action=getSoftwareVersion", b"version=2.800.0000000.16.R,build:2020-06-05\r\n");
    serve(
        "/cgi-bin/configManager.cgi?action=getConfig&name=ChannelTitle",
        b"table.ChannelTitle[0].Name=Jardin\r\ntable.ChannelTitle[1].Name=Garage\r\ntable.ChannelTitle[2].Name=\r\n",
    );
    serve(EVENTS, b"");
    open("pw")
}

fn open(password: &str) -> Dahua {
    Dahua::open(json!({"host": "192.0.2.40"}), Some(json!({"password": password}))).unwrap()
}

fn camera() -> Dahua {
    let d = device_of(b"deviceType=31\r\nserialNumber=4K0123\r\nupdateSerial=IPC-HDW5442T-AS\r\n", b"class=IPC\r\n");
    serve("/cgi-bin/coaxialControlIO.cgi?action=getStatus&channel=1", b"status.status.Speaker=Off\r\nstatus.status.WhiteLight=Off\r\n");
    d
}

fn part(text: &str) -> Vec<u8> {
    format!("--myboundary\r\nContent-Type: text/plain\r\nContent-Length:{}\r\n\r\n{text}\r\n\r\n", text.len()).into_bytes()
}

fn state(d: &Dahua, reference: &str) -> State {
    d.read().unwrap().into_iter().find(|(r, _)| r == reference).unwrap().1
}

#[test]
fn a_camera_tells_what_it_sees() {
    let d = camera();
    let s = testing::check(&d, include_str!("../manifest.json"));
    assert_eq!((&s["1"]["motion"], &s["1"]["live"], &s["siren"]["on"]), (&json!(false), &json!(true), &json!(false)));
    assert_eq!(testing::subscribed(), ["tcp://192.0.2.40:80"]);
    let sub = d.listening.borrow().as_ref().unwrap().subscription;
    let says = |data: &[u8]| d.on_message(sub, data).unwrap();
    says(HEAD);
    says(&part("Heartbeat"));
    assert_eq!(testing::changed_count(), 0);
    // Cut in two, and its data on several lines.
    let motion = part("Code=VideoMotion;action=Start;index=0;data={\n   \"Id\" : [ 0 ]\n}\n");
    let (a, b) = motion.split_at(100);
    says(a);
    says(b);
    says(&part(r#"Code=CrossLineDetection;action=Pulse;index=0;data={"Name":"Allée","Object":{"ObjectType":"Human"}}"#));
    says(&part("Code=NTPAdjustTime;action=Pulse;index=0"));
    let s = state(&d, "1");
    assert_eq!((&s["motion"], &s["last_event"], &s["last_event_at"]), (&json!(true), &json!("person"), &json!(T0)));
    says(&part("Code=VideoMotion;action=Stop;index=0"));
    testing::set_now(T0 + 11);
    assert_eq!(state(&d, "1")["motion"], json!(false));
}

#[test]
fn a_stream_in_chunks_is_read_too() {
    let mut s = Stream::default();
    let p = part("Code=SmartMotionVehicle;action=Start;index=2");
    let mut all = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Type: multipart/x-mixed-replace; boundary=\"myboundary\"\r\n\r\n".to_vec();
    all.extend(format!("{:x}\r\n", p.len()).bytes().chain(p).chain(*b"\r\n"));
    assert_eq!(s.feed(&all[..150]).unwrap(), Vec::<String>::new());
    assert_eq!(event(&s.feed(&all[150..]).unwrap()[0]), Some(Event { index: 2, what: "vehicle", on: Some(true) }));
    assert_eq!(Stream::default().feed(b"HTTP/1.1 401 Unauthorized\r\n\r\n"), Err(401));
}

#[test]
fn a_recorder_has_a_camera_for_each_channel() {
    let d = device_of(b"deviceType=DHI-NVR4104\r\nserialNumber=9N1\r\n", b"class=NVR\r\n");
    serve(
        "/cgi-bin/configManager.cgi?action=getConfig&name=RemoteDevice",
        b"table.RemoteDevice.uuid:System_CONFIG_NETCAMERA_INFO_0.Enable=true\r\ntable.RemoteDevice.uuid:System_CONFIG_NETCAMERA_INFO_1.Enable=true\r\ntable.RemoteDevice.uuid:System_CONFIG_NETCAMERA_INFO_2.Enable=false\r\n",
    );
    let names: Vec<_> = d.describe().unwrap().devices.into_iter().map(|d| (d.reference, d.name)).collect();
    assert_eq!(names, [("1".to_string(), "Jardin".to_string()), ("2".into(), "Garage".into())]);
    d.heard(&Event { index: 1, what: "motion", on: Some(true) }, T0);
    d.heard(&Event { index: 7, what: "motion", on: Some(true) }, T0);
    assert_eq!((&state(&d, "1")["motion"], &state(&d, "2")["motion"]), (&json!(false), &json!(true)));
}

#[test]
fn a_doorbell_rings_and_opens() {
    let d = device_of(b"deviceType=VTO2111D-WP\r\nserialNumber=5V1\r\n", b"class=VTO\r\n");
    serve("/cgi-bin/accessControl.cgi?action=openDoor&channel=1&UserID=101&Type=Remote", b"OK\r\n");
    testing::check(&d, include_str!("../manifest.json"));
    d.heard(&event(r#"Code=BackKeyLight;action=Pulse;index=-1;data={"State":1}"#).unwrap(), T0);
    assert_eq!(event(r#"Code=BackKeyLight;action=Pulse;index=-1;data={"State":8}"#), None);
    assert_eq!(state(&d, "ring")["last_at"], json!(T0));
    d.act("door", "generic.button", "press", &State::new()).unwrap();
    assert!(d.act("siren", "generic.switch", "set", &State::new()).is_err());
}

#[test]
fn a_wrong_password_is_not_tried_again() {
    camera();
    let d = open("no");
    assert!(matches!(d.describe(), Err(Error::Invalid(m)) if m == REFUSED));
    let asked = testing::requests().len();
    assert!(d.read().is_err());
    assert_eq!(testing::requests().len(), asked);
    let f = Dahua::identify("192.0.2.40", None).unwrap();
    assert_eq!((f.model.as_str(), f.device_id.as_deref()), ("Dahua", Some("dahua-4K0123")));
}

#[test]
fn a_password_changed_on_the_camera_is_not_sent_again_by_the_events() {
    let d = camera();
    d.read().unwrap();
    let sub = d.listening.borrow().as_ref().unwrap().subscription;
    d.on_message(sub, b"HTTP/1.1 401 Unauthorized\r\n\r\n").unwrap();
    let asked = testing::requests().len();
    for later in [RETRY_S + 1, REFUSED_S - 1] {
        testing::set_now(T0 + later);
        assert!(matches!(d.read(), Err(Error::Invalid(m)) if m == REFUSED));
        assert_eq!(testing::requests().len(), asked, "nothing is sent {later} s later");
        assert!(d.listening.borrow().is_none());
    }
    testing::set_now(T0 + REFUSED_S + 1);
    d.read().unwrap();
    assert!(d.listening.borrow().is_some(), "listened to again after the half hour");
}

#[test]
fn the_live_video_is_one_browsers_play() {
    let d = camera();
    serve(
        "/cgi-bin/configManager.cgi?action=getConfig&name=Encode",
        b"table.Encode[0].MainFormat[0].Video.Compression=H.265\r\ntable.Encode[0].ExtraFormat[0].Video.Compression=H.264\r\n",
    );
    serve("/cgi-bin/snapshot.cgi?channel=1", b"\xff\xd8\xff\xe0jpeg");
    assert_eq!(d.picture("1").unwrap().data.len(), 8);
    let v = Dahua::live_stream(json!({"host": "192.0.2.40"}), Some(json!({"password": "pw"})), "1").unwrap();
    assert_eq!(v["url"], "rtsp://192.0.2.40:554/cam/realmonitor?channel=1&subtype=1");
}
