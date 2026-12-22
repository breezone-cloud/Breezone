use super::*;
use breezone_module_sdk::{testing, Header};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const AT: &str = "http://192.168.1.50:2020/onvif";
const T0: i64 = 1_766_430_000;

fn soap_answer(body: &str) -> host::Answer {
    let xml = format!(
        r#"<?xml version="1.0"?><SOAP-ENV:Envelope xmlns:SOAP-ENV="http://www.w3.org/2003/05/soap-envelope" xmlns:tt="http://www.onvif.org/ver10/schema" xmlns:t="x" xmlns:wsa="y"><SOAP-ENV:Body>{body}</SOAP-ENV:Body></SOAP-ENV:Envelope>"#
    );
    host::Answer { status: 200, headers: vec![], body: xml.into_bytes() }
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> &'a str {
    s.split(a).nth(1).and_then(|r| r.split(b).next()).unwrap_or_default()
}

/// A Tapo-like camera an hour behind, which checks the proof of `admin` / `pass`.
fn camera(topics: &'static str) -> (Onvif, Rc<RefCell<Vec<String>>>) {
    testing::reset();
    testing::set_now(T0);
    let asked = Rc::new(RefCell::new(vec![]));
    let log = Rc::clone(&asked);
    testing::respond("POST", AT, move |_, body| {
        let q = String::from_utf8_lossy(body).into_owned();
        let action = between(&q, "<s:Body><", " ").to_string();
        log.borrow_mut().push(q.clone());
        if action == "GetSystemDateAndTime" {
            return soap_answer("<t:GetSystemDateAndTimeResponse><tt:UTCDateTime><tt:Time><tt:Hour>18</tt:Hour><tt:Minute>0</tt:Minute><tt:Second>0</tt:Second></tt:Time><tt:Date><tt:Year>2025</tt:Year><tt:Month>12</tt:Month><tt:Day>22</tt:Day></tt:Date></tt:UTCDateTime></t:GetSystemDateAndTimeResponse>");
        }
        let created = between(&q, "<u:Created>", "<");
        let nonce = base64::Engine::decode(&base64::prelude::BASE64_STANDARD, between(&q, "#Base64Binary\">", "<")).unwrap();
        if created != "2025-12-22T18:00:00Z" || between(&q, "#PasswordDigest\">", "<") != soap::proof(&nonce, created, "pass") {
            return host::Answer { status: 400, ..soap_answer("<Fault><Code><Value>ter:NotAuthorized</Value></Code></Fault>") };
        }
        soap_answer(match action.as_str() {
            "GetCapabilities" => "<t:GetCapabilitiesResponse><tt:Events><tt:XAddr>http://10.0.0.9:2020/onvif/event_service</tt:XAddr></tt:Events><tt:Media><tt:XAddr>http://10.0.0.9:2020/onvif/media_service</tt:XAddr></tt:Media><tt:PTZ><tt:XAddr>http://10.0.0.9:2020/onvif/ptz_service</tt:XAddr></tt:PTZ></t:GetCapabilitiesResponse>",
            "GetDeviceInformation" => "<t:R><t:Manufacturer>tp-link</t:Manufacturer><t:Model>Tapo C210</t:Model><t:FirmwareVersion>1.3</t:FirmwareVersion><t:SerialNumber>ab12</t:SerialNumber></t:R>",
            "GetProfiles" => r#"<t:R><t:Profiles token="p265"><tt:VideoSourceConfiguration token="vsconf"><tt:SourceToken>raw_vs1</tt:SourceToken></tt:VideoSourceConfiguration><tt:VideoEncoderConfiguration token="e0"><tt:Encoding>H265</tt:Encoding><tt:Resolution><tt:Width>2560</tt:Width></tt:Resolution></tt:VideoEncoderConfiguration></t:Profiles><t:Profiles token="p1"><tt:VideoSourceConfiguration token="vsconf"><tt:SourceToken>raw_vs1</tt:SourceToken></tt:VideoSourceConfiguration><tt:VideoEncoderConfiguration token="e1"><tt:Encoding>H264</tt:Encoding><tt:Resolution><tt:Width>1920</tt:Width></tt:Resolution></tt:VideoEncoderConfiguration></t:Profiles><t:Profiles token="p2"><tt:VideoSourceConfiguration token="vsconf"><tt:SourceToken>raw_vs1</tt:SourceToken></tt:VideoSourceConfiguration><tt:VideoEncoderConfiguration token="e2"><tt:Encoding>H264</tt:Encoding><tt:Resolution><tt:Width>640</tt:Width></tt:Resolution></tt:VideoEncoderConfiguration></t:Profiles></t:R>"#,
            "GetEventProperties" => topics,
            "GetPresets" => r#"<t:R><t:Preset token="1"><tt:Name>Portail</tt:Name></t:Preset><t:Preset token="2"><tt:Name>Jardin</tt:Name></t:Preset></t:R>"#,
            "GetStreamUri" => "<t:R><t:MediaUri><tt:Uri>rtsp://10.0.0.9:554/stream1?a=1&amp;b=2</tt:Uri></t:MediaUri></t:R>",
            "GetSnapshotUri" => "<t:R><t:MediaUri><tt:Uri>http://10.0.0.9:8080/snap.jpg</tt:Uri></t:MediaUri></t:R>",
            "CreatePullPointSubscription" => "<t:R><t:SubscriptionReference><wsa:Address>http://10.0.0.9:2020/onvif/sub/7</wsa:Address></t:SubscriptionReference></t:R>",
            "GotoPreset" if q.contains("<PresetToken>1<") => return host::Answer { status: 400, ..soap_answer("<Fault><Code><Value>ter:NotAuthorized</Value></Code></Fault>") },
            _ => "<t:R/>",
        })
    });
    (testing::open(json!({"host": "192.168.1.50", "username": "admin"}), Some(json!({"password": "pass"}))), asked)
}

/// A `PullMessages` answer, as it comes on the wire.
fn wire(topic: &str, source: &str, data: &str, chunked: bool) -> Vec<u8> {
    let body = soap_answer(&format!(
        r#"<t:PullMessagesResponse><t:NotificationMessage><t:Topic Dialect="x">{topic}</t:Topic><t:Message><tt:Message UtcTime="2025-12-22T18:00:01Z" PropertyOperation="Changed"><tt:Source><tt:SimpleItem Name="VideoSourceConfigurationToken" Value="{source}"/><tt:SimpleItem Name="Rule" Value="r"/></tt:Source><tt:Data>{data}</tt:Data></tt:Message></t:Message></t:NotificationMessage></t:PullMessagesResponse>"#
    ))
    .body;
    let mut out = b"HTTP/1.1 200 OK\r\nContent-Type: application/soap+xml\r\n".to_vec();
    if chunked {
        out.extend_from_slice(b"Transfer-Encoding: chunked\r\n\r\n");
        for part in body.chunks(400) {
            out.extend_from_slice(format!("{:x}\r\n", part.len()).as_bytes());
            out.extend_from_slice(part);
            out.extend_from_slice(b"\r\n");
        }
        out.extend_from_slice(b"0\r\n\r\n");
    } else {
        out.extend_from_slice(format!("Content-Length: {}\r\n\r\n", body.len()).as_bytes());
        out.extend_from_slice(&body);
    }
    out
}

fn item(name: &str, value: &str) -> String {
    format!(r#"<tt:SimpleItem Name="{name}" Value="{value}"/>"#)
}

fn link(o: &Onvif) -> u32 {
    o.pull.borrow().as_ref().unwrap().link.as_ref().unwrap().0
}

fn of(o: &Onvif, reference: &str) -> State {
    o.read().unwrap().into_iter().find(|(r, _)| r == reference).unwrap().1
}

#[test]
fn a_camera_found_on_its_port_with_its_clock_an_hour_late() {
    let (o, _) = camera("<t:R/>");
    let d = o.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref()), ("tp-link Tapo C210", Some("onvif-ab12")));
    assert_eq!(d.devices.iter().map(|d| (d.reference.as_str(), d.kind.as_str())).collect::<Vec<_>>(), [("raw_vs1", "camera"), ("raw_vs1/position", "other")]);
    let all = testing::check(&o, MANIFEST);
    assert_eq!((&all["raw_vs1"]["motion"], &all["raw_vs1"]["live"], &all["raw_vs1/position"]["options"]), (&json!(false), &json!(true), &json!(["Portail", "Jardin"])));
    assert_eq!(o.offset.get(), -3600);
}

#[test]
fn the_live_view_is_in_h264_at_the_address_of_the_camera() {
    let (_, asked) = camera("<t:R/>");
    let v = Onvif::live_stream(json!({"host": "192.168.1.50:2020", "username": "admin"}), Some(json!({"password": "pass"})), "raw_vs1").unwrap();
    assert_eq!(v, json!({"url": "rtsp://192.168.1.50:554/stream1?a=1&b=2", "username": "admin", "password": "pass"}));
    assert!(asked.borrow().last().unwrap().contains("<ProfileToken>p1</ProfileToken>"));
}

#[test]
fn a_picture_with_the_digest_it_asks_for() {
    let (o, _) = camera("<t:R/>");
    testing::respond("GET", "http://192.168.1.50:8080/snap.jpg", |headers, _| match headers.iter().find(|(k, _)| *k == "Authorization") {
        Some((_, a)) if a.starts_with("Digest username=\"admin\"") && a.contains("uri=\"/snap.jpg\"") => {
            host::Answer { status: 200, headers: vec![], body: b"\xff\xd8jpeg".to_vec() }
        }
        _ => host::Answer { status: 401, headers: vec![Header { name: "WWW-Authenticate".into(), value: r#"Digest realm="cam", nonce="n", qop="auth""#.into() }], body: vec![] },
    });
    assert_eq!(o.picture("raw_vs1").unwrap().media_type, "image/jpeg");
}

#[test]
fn events_as_they_happen_whole_or_in_pieces() {
    let (o, _) = camera("<t:R/>");
    o.read().unwrap();
    assert_eq!(testing::subscribed(), ["tcp://192.168.1.50:2020"]);
    let s = link(&o);
    let motion = |v: &str, chunked| wire("tns1:RuleEngine/CellMotionDetector/Motion", "vsconf", &item("IsMotion", v), chunked);
    let (a, b) = (motion("true", true), motion("false", false));
    o.on_message(s, &a[..300]).unwrap();
    assert_eq!(testing::changed_count(), 0);
    o.on_message(s, &a[300..]).unwrap();
    assert_eq!(testing::changed_count(), 1);
    assert_eq!((&of(&o, "raw_vs1")["motion"], &of(&o, "raw_vs1")["last_event"]), (&json!(true), &json!("motion")));
    assert_eq!(testing::sent().len(), 2, "asked again at once, on the same connection");
    o.on_message(s, &b).unwrap();
    assert_eq!(of(&o, "raw_vs1")["motion"], json!(false));
}

#[test]
fn what_each_maker_calls_it() {
    let first = |topic: &str, data: &str| {
        events::told(String::from_utf8(wire(topic, "v", data, false)).unwrap().split_once("\r\n\r\n").unwrap().1)
            .into_iter()
            .filter(|t| t.active)
            .map(|t| t.event)
            .collect::<Vec<_>>()
    };
    assert_eq!(first("tns1:RuleEngine/TPSmartEventDetector/TPSmartEvent", &item("IsPeople", "true")), ["person"]);
    assert_eq!(first("tns1:RuleEngine/MyRuleDetector/DogCatDetect", &item("State", "true")), ["animal"]);
    assert_eq!(first("tns1:VideoSource/MotionAlarm", &item("State", "1")), ["motion"]);
    assert_eq!(first("tns1:RuleEngine/LineDetector/Crossed", &item("ObjectId", "12")), ["line_crossing"]);
    assert_eq!(first("tns1:RuleEngine/ObjectDetection/Object", &item("ClassTypes", "Human,Vehicle")), ["person", "vehicle"]);
    assert!(first("tns1:RuleEngine/TamperDetector/Tamper", &item("IsTamper", "true")).is_empty());
    assert!(first("tns1:Monitoring/ProcessorUsage", &item("Value", "1")).is_empty());
}

#[test]
fn what_was_before_the_subscription_does_not_happen_now() {
    let (o, _) = camera("<t:R><RuleEngine><MyRuleDetector><Visitor/></MyRuleDetector></RuleEngine></t:R>");
    o.read().unwrap();
    let old = |topic: &str| String::from_utf8(wire(topic, "vsconf", &item("State", "true"), false)).unwrap().replace("\"Changed\"", "\"Initialized\"");
    for t in ["tns1:RuleEngine/MyRuleDetector/Visitor", "tns1:RuleEngine/LineDetector/Crossed", "tns1:VideoSource/MotionAlarm"] {
        let sent = old(t);
        o.heard(sent.split_once("\r\n\r\n").unwrap().1);
    }
    assert!(testing::presses().is_empty());
    assert_eq!(of(&o, "raw_vs1")["last_event"], json!("motion"), "a motion going on is told");
}

#[test]
fn an_answer_that_does_not_say_its_length() {
    let mut r = Reader::default();
    assert_eq!(r.feed(b"HTTP/1.0 200 OK\r\nConnection: close\r\n\r\n<s:Envelope><s:Body/>"), Ok(None));
    let got = r.feed(b"</s:Envelope>\n").unwrap().unwrap();
    assert!(got.closes && got.body.starts_with("<s:Envelope>"));
    let old = r.feed(b"HTTP/1.0 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap().unwrap();
    assert!(old.closes, "HTTP/1.0 keeps no connection unless it says so");
}

#[test]
fn a_line_crossed_is_a_moment() {
    let (o, _) = camera("<t:R/>");
    o.read().unwrap();
    o.on_message(link(&o), &wire("tns1:RuleEngine/LineDetector/Crossed", "vsconf", &item("ObjectId", "3"), false)).unwrap();
    assert_eq!(of(&o, "raw_vs1")["motion"], json!(true));
    testing::set_now(T0 + 11);
    let s = of(&o, "raw_vs1");
    assert_eq!((&s["motion"], &s["last_event"], &s["last_event_at"]), (&json!(false), &json!("line_crossing"), &json!(T0)));
}

#[test]
fn a_visitor_presses_the_button_of_a_doorbell_only() {
    let ring = wire("tns1:RuleEngine/MyRuleDetector/Visitor", "vsconf", &item("State", "true"), false);
    let (o, _) = camera("<t:R/>");
    o.read().unwrap();
    o.on_message(link(&o), &ring).unwrap();
    assert!(testing::presses().is_empty());
    let (o, _) = camera("<t:R><RuleEngine><MyRuleDetector><Visitor/></MyRuleDetector></RuleEngine></t:R>");
    assert_eq!(o.describe().unwrap().devices[0].kind, "doorbell");
    testing::check(&o, MANIFEST);
    o.on_message(link(&o), &ring).unwrap();
    assert_eq!(testing::presses(), [("raw_vs1".to_string(), 1, "single".to_string())]);
}

#[test]
fn a_camera_that_answers_nothing_at_once_is_not_asked_without_end() {
    let (o, _) = camera("<t:R/>");
    o.read().unwrap();
    let empty = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
    o.on_message(link(&o), empty).unwrap();
    assert_eq!(testing::sent().len(), 1);
    o.read().unwrap();
    assert_eq!(testing::sent().len(), 2, "at the next reading");
    testing::set_now(T0 + 30);
    o.on_message(link(&o), empty).unwrap();
    assert_eq!(testing::sent().len(), 3, "a question held to its end is asked again");
}

#[test]
fn a_subscription_is_renewed_and_left() {
    let (o, asked) = camera("<t:R/>");
    o.read().unwrap();
    let before = asked.borrow().len();
    testing::set_now(T0 + RENEW_S);
    // The bench checks the time of the camera as it was: refused, then left and taken anew.
    o.offset.set(-3600 - RENEW_S);
    o.read().unwrap();
    assert!(asked.borrow()[before..].iter().any(|q| q.contains("<Renew ")));
    o.close();
    assert!(asked.borrow().last().unwrap().contains("<Unsubscribe "));
    assert!(o.pull.borrow().is_none());
}

#[test]
fn a_position_by_its_name() {
    let (o, asked) = camera("<t:R/>");
    let go = |v: &str| o.act("raw_vs1/position", "generic.select", "set", json!({"value": v}).as_object().unwrap());
    go("Jardin").unwrap();
    assert!(asked.borrow().last().unwrap().contains("<PresetToken>2</PresetToken>"));
    assert_eq!(of(&o, "raw_vs1/position")["value"], json!("Jardin"));
    assert!(go("Cave").is_err());
    // A right the user lacks is not a refused account: the rest goes on.
    assert!(matches!(go("Portail"), Err(Error::Unsupported(_))));
    go("Jardin").unwrap();
}

#[test]
fn a_wrong_password_is_not_tried_again() {
    camera("<t:R/>");
    let o: Onvif = testing::open(json!({"host": "192.168.1.50:2020", "username": "admin"}), Some(json!({"password": "no"})));
    assert!(matches!(o.read(), Err(Error::Invalid(_))));
    let signed = || testing::requests().len();
    let before = signed();
    assert!(matches!(o.read(), Err(Error::Invalid(_))));
    assert_eq!(signed(), before + 1, "only the time, which wants no account");
}

#[test]
fn web_pages_behind_a_password_do_not_hide_the_service() {
    let (o, _) = camera("<t:R/>");
    let page =
        |_: &[(&str, &str)], _: &[u8]| host::Answer { status: 401, headers: vec![Header { name: "WWW-Authenticate".into(), value: r#"Basic realm="web""#.into() }], body: vec![] };
    testing::respond("POST", "http://192.168.1.50:80/", page);
    assert_eq!(o.describe().unwrap().model, "tp-link Tapo C210");
    // Nothing else there: the account is refused, and left alone.
    testing::reset();
    testing::set_now(T0);
    testing::respond("POST", "http://192.168.1.50:80/", page);
    let o: Onvif = testing::open(json!({"host": "192.168.1.50", "username": "admin"}), Some(json!({"password": "no"})));
    assert!(matches!(o.read(), Err(Error::Invalid(_))));
    assert!(o.refused_at.get().is_some());
}

#[test]
fn the_digest_in_md5_among_those_offered() {
    let offer = |v: &str| Header { name: "WWW-Authenticate".into(), value: v.into() };
    let both = host::Answer {
        status: 401,
        headers: vec![offer(r#"Digest realm="c", nonce="sha", algorithm=SHA-256"#), offer(r#"Digest realm="c", nonce="md", algorithm=MD5"#)],
        body: vec![],
    };
    assert!(soap::authorization(&both, "GET", "/", "u", "p").unwrap().contains(r#"nonce="md""#));
    let sha = host::Answer { headers: both.headers[..1].to_vec(), ..both };
    assert!(soap::authorization(&sha, "GET", "/", "u", "p").is_none(), "a wrong proof would count as a wrong password");
}

#[test]
fn two_cameras_behind_one_address_keep_their_own_events() {
    let list = cameras(r#"<R><Profiles token="a"><VideoSourceConfiguration token="ca"><SourceToken>va</SourceToken></VideoSourceConfiguration><VideoEncoderConfiguration><Encoding>H264</Encoding></VideoEncoderConfiguration></Profiles><Profiles token="b"><VideoSourceConfiguration token="cb"><SourceToken>vb</SourceToken></VideoSourceConfiguration><VideoEncoderConfiguration><Encoding>H264</Encoding></VideoEncoderConfiguration></Profiles></R>"#).unwrap();
    let (o, _) = camera("<t:R/>");
    *o.unit.borrow_mut() = Some(Unit { cameras: list, ..Unit::default() });
    o.read().unwrap();
    o.on_message(link(&o), &wire("tns1:VideoSource/MotionAlarm", "cb", &item("State", "true"), false)).unwrap();
    o.on_message(link(&o), &wire("tns1:VideoSource/MotionAlarm", "stranger", &item("State", "true"), false)).unwrap();
    assert_eq!((&of(&o, "va")["motion"], &of(&o, "vb")["motion"]), (&json!(false), &json!(true)));
}

#[test]
fn found_by_its_answer_to_the_search() {
    let hex = |s: &str| s.bytes().map(|b| format!("{b:02x}")).collect::<String>();
    let said = |scopes: &str| {
        let xml = format!(
            r#"<e:Envelope xmlns:e="e" xmlns:d="d"><e:Body><d:ProbeMatches><d:ProbeMatch><d:Scopes>{scopes}</d:Scopes><d:XAddrs>http://10.0.0.1/onvif/device_service http://192.168.1.50:2020/onvif/device_service</d:XAddrs></d:ProbeMatch></d:ProbeMatches></e:Body></e:Envelope>"#
        );
        Onvif::identify("192.168.1.50", Some(&json!({"udp": {"port": 3702, "reply": hex(&xml)}})))
    };
    let f = said("onvif://www.onvif.org/type/video_encoder onvif://www.onvif.org/name/Tapo%20C210 onvif://www.onvif.org/hardware/C210").unwrap();
    assert_eq!((f.model.as_str(), f.host.as_deref()), ("Tapo C210 (ONVIF)", Some("192.168.1.50:2020")));
    assert!(said("onvif://www.onvif.org/name/HIKVISION%20DS-2CD").is_none(), "its own module says more");
    assert!(said("ldap:///ou=printers").is_none());
}

#[test]
fn dates_and_the_proof_of_the_specification() {
    assert_eq!((soap::unix(2025, 12, 22, 19, 0, 0), soap::iso(T0).as_str()), (T0, "2025-12-22T19:00:00Z"));
    // The example of the ONVIF programmer's guide.
    let nonce = base64::Engine::decode(&base64::prelude::BASE64_STANDARD, "LKqI6G/AikKCQrN0zqZFlg==").unwrap();
    assert_eq!(soap::proof(&nonce, "2010-09-16T07:50:45Z", "userpassword"), "tuOSpGlFlIXsozq4HFNeeGeFLEI=");
}
