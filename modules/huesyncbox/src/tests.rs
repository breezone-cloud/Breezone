use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn sync_box(host_: &str, id: &str, name: &str) {
    let all = json!({"device": {"name": name, "deviceType": "HSB1", "uniqueId": id, "firmwareVersion": "2.4.3"},
        "execution": {"mode": "passthrough", "syncActive": false, "hdmiSource": "input2", "brightness": 120, "lastSyncMode": "game", "game": {"intensity": "high"}, "video": {"intensity": "subtle"}},
        "hdmi": {"input1": {"name": "TV"}, "input2": {"name": "Console"}, "input3": {"name": "Console"}, "input4": {"name": ""}}});
    testing::answer("GET", &format!("https://{host_}/api/v1"), 200, all.to_string());
    testing::answer("GET", &format!("https://{host_}/api/v1/device"), 200, all["device"].to_string());
    testing::answer("PUT", &format!("https://{host_}/api/v1/execution"), 200, "");
}

fn source(host_: &str, id: &str) -> SyncBox {
    testing::open(json!({"host": host_, "device_id": id}), Some(json!("token")))
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

#[test]
fn reads_the_box() {
    testing::reset();
    sync_box("10.0.7.1", "C4299605AAAA", "Salon");
    let s = testing::check(&source("10.0.7.1", "c4299605aaaa"), MANIFEST);
    assert_eq!(s["sync"]["on"], false);
    assert_eq!(s["mode"]["value"], "game", "the one it takes up again");
    assert_eq!(s["intensity"]["value"], "high");
    assert_eq!(s["brightness"]["value"], 60.0);
    assert_eq!(s["input"], params(json!({"value": "Console", "options": ["TV", "Console", "Console (3)", "HDMI 4"]})));
}

#[test]
fn commands() {
    testing::reset();
    sync_box("10.0.7.2", "A", "Salon");
    let bodies = std::rc::Rc::new(RefCell::new(vec![]));
    let kept = std::rc::Rc::clone(&bodies);
    testing::respond("PUT", "https://10.0.7.2/api/v1/execution", move |headers, body| {
        assert!(headers.contains(&("Authorization", "Bearer token")));
        kept.borrow_mut().push(String::from_utf8_lossy(body).into_owned());
        host::Answer { status: 200, headers: vec![], body: vec![] }
    });
    let b = source("10.0.7.2", "a");
    for (r, t, p) in [
        ("sync", "generic.switch", json!({"on": true})),
        ("mode", "generic.select", json!({"value": "music"})),
        ("intensity", "generic.select", json!({"value": "subtle"})),
        ("brightness", "generic.number", json!({"value": 50})),
        ("input", "generic.select", json!({"value": "Console (3)"})),
    ] {
        b.act(r, t, "set", &params(p)).unwrap();
    }
    assert_eq!(*bodies.borrow(), [r#"{"syncActive":true}"#, r#"{"mode":"music"}"#, r#"{"game":{"intensity":"subtle"}}"#, r#"{"brightness":100}"#, r#"{"hdmiSource":"input3"}"#]);
    assert!(b.act("mode", "generic.select", "set", &params(json!({"value": "passthrough"}))).is_err());
}

#[test]
fn pairing_waits_for_the_button() {
    testing::reset();
    sync_box("10.0.7.3", "C4299605BBBB", "Salon");
    let register = "https://10.0.7.3/api/v1/registrations";
    testing::answer("POST", register, 400, r#"{"code":16,"message":"Invalid State"}"#);
    assert!(matches!(SyncBox::pair("link", json!({"host": "10.0.7.3"})), Ok(Paired::Waiting(m)) if m.contains("bouton")));
    testing::answer("POST", register, 200, r#"{"registrationId":"1","accessToken":"abc"}"#);
    match SyncBox::pair("link", json!({"host": "10.0.7.3"})) {
        Ok(Paired::Done(p)) => assert_eq!((p.secret.as_str(), p.config.contains("c4299605bbbb"), p.name.as_str()), ("abc", true, "Salon")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn found_refused_and_another_installation() {
    testing::reset();
    sync_box("10.0.7.4", "AAAA", "Maison A");
    sync_box("10.0.7.5", "BBBB", "Maison B");
    assert_eq!(SyncBox::identify("10.0.7.4", Some(&json!({}))).unwrap().device_id.as_deref(), Some("aaaa"));
    assert!(SyncBox::identify("10.0.7.4", None).is_none());
    assert!(matches!(source("10.0.7.5", "aaaa").read(), Err(Error::Unreachable(m)) if m.contains("another box")));
    testing::answer("GET", "https://10.0.7.4/api/v1", 401, "{}");
    assert!(matches!(source("10.0.7.4", "aaaa").read(), Err(Error::Invalid(m)) if m.contains("pair")));
}
