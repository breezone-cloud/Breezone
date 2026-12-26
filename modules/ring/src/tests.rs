use super::*;
use breezone_module_fcm::testing::{google, welcome};
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_798_000_000;

fn at(t: i64) -> String {
    chrono::DateTime::from_timestamp(t, 0).unwrap().format("%Y-%m-%dT%H:%M:%S.000Z").to_string()
}

fn list() -> Value {
    json!({
        "doorbots": [{"id": 11, "description": "Entrée", "kind": "cocoa_doorbell_v3", "battery_life": "87", "alerts": {"connection": "online"}, "settings": {"motion_detection_enabled": true}, "address": "secret street"}],
        "authorized_doorbots": [{"id": 12, "description": "Voisin", "kind": "lpd_v4", "battery_life": null, "alerts": {}, "settings": {"motion_detection_enabled": true}}],
        "stickup_cams": [{"id": 21, "description": "Jardin", "kind": "floodlight_v2", "battery_life": null, "led_status": "off", "siren_status": {"seconds_remaining": 0},
            "alerts": {"connection": "online"}, "settings": {"motion_detection_enabled": true}}],
        "chimes": [{"id": 31, "description": "Salon", "kind": "chime_pro", "settings": {"volume": 5}}],
        "other": [{"id": 41, "description": "Immeuble", "kind": "intercom_handset_audio", "battery_life": 60, "settings": {}}, {"id": 42, "description": "?", "kind": "third_party_garage_door_opener"}],
    })
}

fn bench() {
    testing::reset();
    testing::set_now(NOW);
    testing::account("ring", &json!({"email": "me@example.com", "hardware_id": "hw", "refresh_token": "r0", "access_token": "a0", "expires_at": NOW + 3000}));
    testing::answer_json("POST", "/clients_api/session", &json!({}));
    testing::answer_json("GET", "/clients_api/ring_devices", &list());
    testing::answer_json("GET", "/history", &json!([]));
    testing::answer("PATCH", "/clients_api/device", 204, "");
    testing::answer("POST", "subscribe", 204, "");
}

fn sealed(content: &Value) -> Vec<u8> {
    breezone_module_fcm::testing::sealed(content).unwrap()
}

fn told(device: i64, category: &str, when: i64) -> Value {
    json!({"data": {
        "android_config": json!({"category": category, "body": "…"}).to_string(),
        "data": json!({"device": {"id": device}, "event": {"ding": {"id": "7", "created_at": at(when), "subtype": "human"}}}).to_string(),
        "img": json!({"snapshot_uuid": "ab-1:2"}).to_string(),
    }})
}

/// A source whose link is open.
fn listening() -> Ring {
    bench();
    google();
    let r: Ring = testing::open(json!({}), None);
    r.read().unwrap();
    r.on_message(1, &welcome()).unwrap();
    assert!(r.push.borrow().listening());
    r
}

fn set(v: Value) -> State {
    v.as_object().cloned().unwrap()
}

#[test]
fn the_password_and_the_code_give_an_access_and_are_not_kept() {
    bench();
    let typed = |code: &str| json!({"email": "me@example.com", "password": "secret", "code": code});
    testing::account("ring", &typed(""));
    testing::respond("POST", "/oauth/token", |headers, body| {
        let code = headers.iter().find(|(k, _)| *k == "2fa-code").unwrap().1;
        assert!(headers.iter().any(|(k, v)| *k == "hardware_id" && v.len() == 36));
        assert_eq!(serde_json::from_slice::<Value>(body).unwrap()["username"], "me@example.com");
        let (status, body) = match code {
            "" => (412, json!({"tsv_state": "sms", "phone": "xxx12"})),
            "123456" => (200, json!({"access_token": "a1", "refresh_token": "r1", "expires_in": 3600})),
            _ => (400, json!({"error": "Verification Code is invalid or expired"})),
        };
        host::Answer { status, headers: vec![], body: body.to_string().into_bytes() }
    });
    let refused = |r: Result<()>, m: &str| assert!(matches!(&r, Err(Error::Invalid(e)) if e == m), "{r:?}");
    refused(Account::check(), api::SENT);
    let hardware = host::account("ring").unwrap()["hardware_id"].clone();
    host::account_update(&json!({"code": "000000"})).unwrap();
    refused(Account::check(), api::WRONG_CODE);
    host::account_update(&json!({"code": "123456"})).unwrap();
    Account::check().unwrap();
    let kept = host::account("ring").unwrap();
    assert_eq!((kept.get("password"), kept.get("code"), &kept["refresh_token"], &kept["hardware_id"]), (None, None, &json!("r1"), &hardware));
    assert_eq!(kept["shown"]["devices"][0], "Entrée");

    // Another e-mail does not go with the device of the former.
    host::account_update(&json!({"email": "other@example.com", "password": "secret"})).unwrap();
    testing::respond("POST", "/oauth/token", |_, _| host::Answer { status: 412, headers: vec![], body: br#"{"tsv_state": "totp"}"#.to_vec() });
    refused(Account::check(), api::AUTHENTICATOR);
    assert_ne!(host::account("ring").unwrap()["hardware_id"], hardware);
}

#[test]
fn an_access_that_ends_is_renewed_and_one_refused_is_not_asked_again() {
    bench();
    host::account_update(&json!({"expires_at": NOW - 1})).unwrap();
    testing::answer_json("POST", "/oauth/token", &json!({"access_token": "a1", "refresh_token": "r1", "expires_in": 3600}));
    let r: Ring = testing::open(json!({}), None);
    r.describe().unwrap();
    assert_eq!(host::account("ring").unwrap()["refresh_token"], "r1");

    host::account_update(&json!({"expires_at": NOW - 1})).unwrap();
    testing::answer("POST", "/oauth/token", 400, r#"{"error": "invalid_grant"}"#);
    let asked = || testing::requests().iter().filter(|q| q.contains("/oauth/token")).count();
    let before = asked();
    for _ in 0..3 {
        assert!(matches!(r.describe(), Err(Error::Invalid(m)) if m == api::REFUSED));
    }
    assert_eq!(asked(), before + 1);
}

#[test]
fn each_device_shows_what_it_has() {
    bench();
    let r: Ring = testing::open(json!({}), None);
    let s = testing::check(&r, MANIFEST);
    let mut references: Vec<&str> = s.keys().map(String::as_str).collect();
    references.sort_unstable();
    assert_eq!(references, ["11", "11/battery", "11/detection", "12", "21", "21/detection", "21/light", "21/siren", "31", "41"]);
    assert_eq!((&s["11/battery"]["value"], &s["41"]["battery"], &s["31"]["value"]), (&json!(87.0), &json!(60.0), &json!(5.0)));
    // A camera on battery is not woken for a picture nobody asked.
    assert_eq!((s["11"].get("image_at"), &s["21"]["image_at"]), (None, &json!(NOW)));
    assert!(!r.diagnostic().unwrap().to_string().contains("secret street"));
}

#[test]
fn a_ring_is_a_press_at_once_and_a_motion_shows_a_minute() {
    let r = listening();
    let sent = || testing::sent().len();
    let before = sent();
    // In two pieces, as the network may give it.
    let m = sealed(&told(11, "com.ring.pn.live-event.ding", NOW - 2));
    let (a, b) = m.split_at(40);
    r.on_message(1, a).unwrap();
    assert!(testing::presses().is_empty());
    r.on_message(1, b).unwrap();
    assert_eq!(testing::presses(), [("11".to_string(), 1, "single".to_string())]);
    assert_eq!(sent(), before + 1, "acknowledged");
    // The same again, and another too old to answer the door.
    r.on_message(1, &m).unwrap();
    r.on_message(1, &sealed(&told(12, "com.ring.pn.live-event.ding", NOW - 300))).unwrap();
    // A device of no one here.
    r.on_message(1, &sealed(&told(99, "com.ring.pn.live-event.ding", NOW))).unwrap();
    assert_eq!(testing::presses().len(), 1);

    r.on_message(1, &sealed(&told(21, "com.ring.pn.live-event.motion", NOW))).unwrap();
    let motion = || r.read().unwrap().into_iter().find(|(k, _)| k == "21").unwrap().1;
    assert_eq!((motion()["motion"].clone(), motion()["last_event"].clone()), (json!(true), json!("Personne")));
    testing::set_now(NOW + 61);
    assert_eq!(motion()["motion"], false);
}

#[test]
fn a_silent_link_is_opened_again_with_the_same_address() {
    let r = listening();
    assert_eq!(testing::subscribed().len(), 1);
    testing::set_now(NOW + 30);
    r.read().unwrap();
    testing::set_now(NOW + 60);
    r.read().unwrap();
    assert_eq!(testing::subscribed(), ["tls://mtalk.google.com:5228"; 2]);
    assert_eq!(testing::requests().iter().filter(|q| q.contains("/checkin")).count(), 1);
    // What the former link still says is not heard.
    r.on_message(1, &sealed(&told(11, "com.ring.pn.live-event.ding", NOW + 60))).unwrap();
    assert!(testing::presses().is_empty());
}

#[test]
fn without_notifications_the_history_tells_the_rings() {
    bench();
    testing::answer("POST", "/checkin", 500, "");
    let ding = |t: i64| json!([{"id": 1, "kind": "ding", "created_at": at(t)}]);
    testing::answer_json("GET", "/doorbots/11/history", &ding(NOW - 10));
    let r: Ring = testing::open(json!({}), None);
    r.read().unwrap();
    assert!(testing::presses().is_empty(), "the first reading only notes the last ring");
    testing::set_now(NOW + 60);
    testing::answer_json("GET", "/doorbots/11/history", &ding(NOW + 50));
    r.read().unwrap();
    r.read().unwrap();
    assert_eq!(testing::presses().len(), 1);
}

#[test]
fn another_account_starts_from_nothing() {
    let r = listening();
    r.on_message(1, &sealed(&told(11, "com.ring.pn.live-event.motion", NOW))).unwrap();
    let old = host::store_get("push").unwrap();
    host::account_update(&json!({"hardware_id": "another"})).unwrap();
    testing::answer_json("GET", "/clients_api/ring_devices", &json!({"doorbots": [{"id": 11, "description": "Autre", "settings": {}}]}));
    testing::set_now(NOW + 56);
    let s = r.read().unwrap();
    assert_eq!(s.len(), 1);
    assert!(!s[0].1.contains_key("last_event"));
    assert_ne!(host::store_get("push").unwrap(), old);
}

#[test]
fn the_orders_reach_the_right_device() {
    bench();
    let r: Ring = testing::open(json!({}), None);
    r.read().unwrap();
    testing::answer("PUT", "/clients_api/", 204, "");
    testing::answer("PATCH", "/settings", 200, "{}");
    let asked = |what: &str| testing::requests().iter().any(|q| q.contains(what));
    let on = |r: &Ring, id: &str| r.read().unwrap().into_iter().find(|(k, _)| k == id).unwrap().1["on"].clone();
    r.act("21/light", "light", "set", &set(json!({"on": true}))).unwrap();
    r.act("21/siren", "generic.switch", "set", &set(json!({"on": true}))).unwrap();
    r.act("21/detection", "generic.switch", "set", &set(json!({"on": false}))).unwrap();
    r.act("31", "generic.number", "set", &set(json!({"value": 3}))).unwrap();
    assert!(
        asked("/21/floodlight_light_on")
            && asked("/21/siren_on?duration=30")
            && asked("/devices/v1/devices/21/settings")
            && asked("/chimes/31?chime%5Bdescription%5D=Salon&chime%5Bsettings%5D%5Bvolume%5D=3")
    );
    assert_eq!((on(&r, "21/light"), on(&r, "21/siren"), on(&r, "21/detection")), (json!(true), json!(true), json!(false)));
    for wrong in ["11/light", "11/siren", "12/detection", "99/light"] {
        assert!(r.act(wrong, "generic.switch", "set", &set(json!({"on": true}))).is_err(), "{wrong}");
    }

    testing::answer_json("PUT", "/41/device_rpc", &json!({"result": {"code": 1}}));
    r.act("41", "lock", "set", &set(json!({"locked": true}))).unwrap();
    assert!(!asked("device_rpc"));
    assert!(r.act("41", "lock", "open", &State::new()).is_err());
    testing::answer_json("PUT", "/41/device_rpc", &json!({"result": {"code": 0}}));
    r.act("41", "lock", "open", &State::new()).unwrap();
}

#[test]
fn the_picture_of_a_camera_on_battery_is_that_of_its_last_event() {
    let r = listening();
    testing::answer("GET", "/snapshots/next/", 200, "jpeg");
    let last = || testing::requests().last().cloned().unwrap();
    r.picture("11").unwrap();
    assert!(!last().contains("force"), "{}", last());
    r.on_message(1, &sealed(&told(11, "com.ring.pn.live-event.motion", NOW))).unwrap();
    r.picture("11").unwrap();
    assert!(last().contains("/11?uuid=ab-1"), "{}", last());
    r.picture("21").unwrap();
    assert!(last().contains("force"), "{}", last());
    assert!(r.picture("31").is_err() && r.picture("99").is_err());
    assert_eq!(picture_id(&json!("00000000-0000")), None);
}

const SIGNAL: &str = "signalling.ring";

/// What Breezone sent on the WebSockets, read back.
fn said() -> Vec<Value> {
    testing::sent().iter().filter_map(|(_, d)| serde_json::from_slice(d).ok()).collect()
}

/// Ring's side of a live video of camera 21.
fn filming(answers: bool) {
    bench();
    testing::answer_json("POST", "/clap/ticket/request/signalsocket", &json!({"ticket": "t/1"}));
    testing::answer_sent(move |_, data| {
        let m: Value = serde_json::from_slice(data).unwrap();
        if m["method"] != "live_view" {
            return vec![];
        }
        assert_eq!((&m["body"]["doorbot_id"], &m["body"]["type"], &m["body"]["sdp"]), (&json!(21), &json!("offer"), &json!("v=0 ours")));
        let say = |method: &str, mut body: Value| {
            body["doorbot_id"] = json!(21);
            json!({"method": method, "body": body}).to_string().into_bytes()
        };
        if !answers {
            return vec![say("close", json!({"reason": {"code": 26, "text": "camera offline"}}))];
        }
        vec![
            say("session_created", json!({"session_id": "s1"})),
            json!({"method": "sdp", "body": {"doorbot_id": 99, "sdp": "v=0 of another"}}).to_string().into_bytes(),
            say("sdp", json!({"session_id": "s0", "sdp": "v=0 of before"})),
            say("notification", json!({"session_id": "s1", "text": "camera_connected"})),
            say("ice", json!({"session_id": "s1", "ice": "candidate:1 1 udp 1 192.0.2.1 5000 typ host", "mlineindex": 0})),
            say("sdp", json!({"session_id": "s1", "sdp": "v=0 theirs", "type": "answer"})),
        ]
    });
}

#[test]
fn the_live_video_is_opened_kept_and_closed() {
    filming(true);
    let stream = Ring::live_stream(json!({}), None, "21").unwrap();
    assert_eq!((&stream["webrtc"], stream["stun"].is_string()), (&json!(true), true));
    assert!(Ring::live_stream(json!({}), None, "21/light").is_err() && Ring::live_stream(json!({}), None, "hub/x").is_err());

    let step = |name: &str, input: &str| Ring::live_session(json!({}), None, "21", name, input);
    assert!(step("keep", "").is_err(), "nothing to keep yet");
    let v = step("offer", "v=0 ours").unwrap();
    assert_eq!((&v["answer"], v["candidates"].as_array().unwrap().len()), (&json!("v=0 theirs"), 1));
    let url = testing::subscribed().pop().unwrap();
    assert!(url.contains(SIGNAL) && url.ends_with("&token=t%2F1"), "{url}");
    assert!(said().iter().any(|m| m["method"] == "activate_session" && m["body"]["session_id"] == "s1"));

    let subscription = testing::sent()[0].0;
    let late = json!({"method": "ice", "body": {"doorbot_id": 21, "session_id": "s1", "ice": "candidate:2"}});
    testing::incoming(subscription, late.to_string());
    testing::incoming(subscription, json!({"method": "ping", "body": {}}).to_string());
    assert_eq!(step("keep", "").unwrap()["candidates"], json!(["candidate:2"]));
    let methods: Vec<Value> = said().iter().rev().take(2).map(|m| m["method"].clone()).collect();
    assert_eq!(methods, ["ping", "pong"]);

    step("close", "").unwrap();
    assert_eq!(said().last().unwrap()["method"], "close");
    let sent = said().len();
    step("close", "").unwrap();
    assert_eq!(said().len(), sent, "closed once");
    assert!(step("keep", "").is_err());
}

#[test]
fn a_camera_that_refuses_says_why() {
    filming(false);
    let e = Ring::live_session(json!({}), None, "21", "offer", "v=0 ours").unwrap_err();
    assert!(matches!(&e, Error::Unreachable(m) if m.contains("camera offline")), "{e:?}");
    assert!(Ring::live_session(json!({}), None, "21", "keep", "").is_err());

    // Ring lets the video end.
    filming(true);
    Ring::live_session(json!({}), None, "21", "offer", "v=0 ours").unwrap();
    testing::incoming(testing::sent()[0].0, json!({"method": "close", "body": {"doorbot_id": 21, "reason": {"code": 0, "text": "over"}}}).to_string());
    assert!(Ring::live_session(json!({}), None, "21", "keep", "").is_err());
}

fn unit(zid: &str, kind: &str, name: &str, general: Value, own: Value) -> Value {
    let mut g = json!({"zid": zid, "deviceType": kind, "name": name, "commStatus": "ok"});
    g.as_object_mut().unwrap().extend(set(general));
    json!({"general": {"v2": g}, "device": {"v1": own}})
}

fn behind_the_hubs() -> Vec<Value> {
    let nothing = || json!({});
    vec![
        unit("base", "hub.redsky", "Base", nothing(), nothing()),
        unit("panel", "security-panel", "Panel", nothing(), json!({"mode": "none", "siren": {"state": "off"}})),
        unit("door", "sensor.contact", "Porte", json!({"batteryLevel": 99, "batteryStatus": "full"}), json!({"faulted": true})),
        unit("hall", "sensor.motion", "Couloir", json!({"batteryLevel": 40}), json!({"faulted": false})),
        unit("sink", "sensor.flood-freeze", "Évier", nothing(), json!({"flood": {"faulted": true}, "freeze": {"faulted": false}})),
        unit("smoke", "listener.smoke-co", "Détecteur", nothing(), json!({"smoke": {"alarmStatus": "active"}, "co": {"alarmStatus": "inactive"}})),
        unit("temp", "sensor.temperature", "Cave", nothing(), json!({"celsius": 12.5})),
        unit("lock", "lock", "Serrure", nothing(), json!({"locked": "locked"})),
        unit("plug", "switch", "Prise", nothing(), json!({"on": true})),
        unit("bulb", "switch.multilevel", "Lampe", json!({"categoryId": 2}), json!({"on": true, "level": 0.4})),
        unit("path", "switch.multilevel.beams", "Allée", json!({"batteryLevel": 70}), json!({"on": false, "level": 0.5})),
        unit("group", "group.light-group.beams", "Jardin", nothing(), json!({"on": false, "groupId": "g 1"})),
        unit("gone", "sensor.contact", "Perdue", json!({"commStatus": "error"}), json!({"faulted": false})),
        unit("none", "sensor.contact", "Cachée", json!({"tags": ["hidden"]}), json!({"faulted": false})),
    ]
}

/// An account with an alarm; `obeys`: the alarm takes the mode it is asked.
fn with_alarm(obeys: bool) -> Ring {
    bench();
    testing::answer("POST", "/checkin", 500, "");
    let mut l = list();
    l["base_stations"] = json!([{"id": 51, "location_id": "home 1", "kind": "base_station_v1"}]);
    testing::answer_json("GET", "/clients_api/ring_devices", &l);
    let assets = json!([{"uuid": "h1", "kind": "base_station_v1"}, {"uuid": "c1", "kind": "cocoa_camera"}]);
    testing::answer_json("GET", "/clap/tickets", &json!({"assets": assets, "ticket": "k=", "host": "hub.prod.ring.com"}));
    testing::answer_sent(move |_, data| {
        let m: Value = serde_json::from_slice(data).unwrap();
        let msg = &m["msg"];
        assert_eq!((&m["channel"], &msg["dst"]), (&json!("message"), &json!("h1")));
        if msg["msg"] == "DeviceInfoDocGetList" {
            return vec![json!({"channel": "message", "msg": {"msg": "DeviceInfoDocGetList", "src": "h1", "body": behind_the_hubs()}}).to_string().into_bytes()];
        }
        let command = &msg["body"][0]["command"]["v1"][0];
        if obeys && command["commandType"] == "security-panel.switch-mode" {
            return vec![update("panel", json!({"mode": command["data"]["mode"]}))];
        }
        vec![]
    });
    testing::open(json!({}), None)
}

fn update(zid: &str, own: Value) -> Vec<u8> {
    json!({"channel": "DataUpdate", "msg": {"msg": "DataUpdate", "datatype": "DeviceInfoDocType", "src": "h1", "body": [{"general": {"v2": {"zid": zid}}, "device": {"v1": own}}]}})
        .to_string()
        .into_bytes()
}

fn read(r: &Ring) -> std::collections::HashMap<String, State> {
    r.read().unwrap().into_iter().collect()
}

#[test]
fn the_alarm_and_its_sensors_are_shown() {
    let r = with_alarm(true);
    let s = testing::check(&r, MANIFEST);
    assert!(testing::subscribed().iter().any(|u| u == "wss://hub.prod.ring.com/ws?authcode=k%3D&ack=false"));
    let v = |reference: &str, field: &str| s[&format!("hub/{reference}")][field].clone();
    assert_eq!((v("panel", "value"), v("panel/ringing", "code"), v("panel/siren", "on")), (json!("Désactivée"), json!("no"), json!(false)));
    assert_eq!((v("door", "open"), v("door", "battery"), v("hall", "battery")), (json!(true), json!(100.0), json!(40.0)));
    assert_eq!((v("sink", "leak"), v("sink/freeze", "code"), v("smoke", "smoke"), v("smoke/co", "code")), (json!(true), json!("no"), json!(true), json!("no")));
    assert_eq!((v("temp", "temperature"), v("lock", "status"), v("plug", "on")), (json!(12.5), json!("locked"), json!(true)));
    assert_eq!((v("bulb", "brightness"), v("path/battery", "value")), (json!(40), json!(70.0)));
    let devices = r.describe().unwrap().devices;
    let shown = |z: &str| devices.iter().any(|d| d.reference == format!("hub/{z}"));
    // One out of reach stays, without a state; what does nothing here is not shown.
    assert!(shown("gone") && !s.contains_key("hub/gone") && !shown("none") && !shown("base"));

    let before = testing::changed_count();
    r.on_message(1, &update("door", json!({"faulted": false}))).unwrap();
    assert_eq!((testing::changed_count(), &read(&r)["hub/door"]["open"]), (before + 1, &json!(false)));
    r.on_message(1, &update("panel", json!({"alarmInfo": {"state": "entry-delay"}}))).unwrap();
    assert_eq!(read(&r)["hub/panel/ringing"]["code"], "no");
    r.on_message(1, &update("panel", json!({"alarmInfo": {"state": "burglar-alarm"}}))).unwrap();
    assert_eq!(read(&r)["hub/panel/ringing"]["code"], "yes");
    // The hub loses its network: nothing is known any more.
    let online = |status: &str| json!({"channel": "DataUpdate", "msg": {"msg": "SessionInfo", "body": [{"assetUuid": "h1", "connectionStatus": status}]}}).to_string();
    r.on_message(1, online("offline").as_bytes()).unwrap();
    assert!(!read(&r).contains_key("hub/door"));
    r.on_message(1, online("online").as_bytes()).unwrap();
    assert!(read(&r).contains_key("hub/door"));
    let d = r.diagnostic().unwrap().to_string();
    assert!(d.contains("security-panel") && !d.contains("Porte") && !d.contains("home 1"), "{d}");
}

#[test]
fn the_alarm_is_armed_and_says_when_it_refuses() {
    let mode = |m: &str| set(json!({"value": m}));
    let r = with_alarm(true);
    r.read().unwrap();
    r.act("hub/panel", "generic.select", "set", &mode("Absent")).unwrap();
    assert_eq!(read(&r)["hub/panel"]["value"], "Absent");
    let last = said().pop().unwrap();
    assert_eq!(last["msg"]["body"], json!([{"zid": "panel", "command": {"v1": [{"commandType": "security-panel.switch-mode", "data": {"mode": "all"}}]}}]));
    assert!(r.act("hub/panel", "generic.select", "set", &mode("Vacances")).is_err());

    let r = with_alarm(false);
    r.read().unwrap();
    let e = r.act("hub/panel", "generic.select", "set", &mode("Absent")).unwrap_err();
    assert!(matches!(&e, Error::Unreachable(m) if m.contains("open")), "{e:?}");
    assert_eq!(read(&r)["hub/panel"]["value"], "Désactivée");
}

#[test]
fn the_orders_go_through_the_hub() {
    let r = with_alarm(true);
    r.read().unwrap();
    let body = || said().pop().unwrap()["msg"]["body"][0].clone();
    let on = |on: bool| set(json!({"on": on}));
    r.act("hub/panel/siren", "generic.switch", "set", &on(true)).unwrap();
    assert_eq!(body()["command"]["v1"][0]["commandType"], "security-panel.sound-siren");
    r.act("hub/lock", "lock", "set", &set(json!({"locked": false}))).unwrap();
    assert_eq!(body()["command"]["v1"][0]["commandType"], "lock.unlock");
    r.act("hub/plug", "switch.relay", "set", &on(false)).unwrap();
    assert_eq!(body(), json!({"zid": "plug", "device": {"v1": {"on": false}}}));
    r.act("hub/bulb", "light", "set", &set(json!({"brightness": 80}))).unwrap();
    assert!(said().iter().any(|m| m["msg"]["body"][0]["device"]["v1"]["level"] == 0.8));
    r.act("hub/path", "light", "set", &on(true)).unwrap();
    assert_eq!(body()["command"]["v1"][0], json!({"commandType": "light-mode.set", "data": {"lightMode": "on", "duration": 32767}}));
    testing::answer("POST", "/groups/v1/locations/home%201/groups/g%201/devices", 204, "");
    r.act("hub/group", "light", "set", &on(true)).unwrap();
    let s = read(&r);
    assert_eq!((&s["hub/plug"]["on"], &s["hub/bulb"]["brightness"], &s["hub/path"]["on"], &s["hub/group"]["on"]), (&json!(false), &json!(80), &json!(true), &json!(true)));
    for (wrong, contract) in [("hub/door", "light"), ("hub/panel", "generic.switch"), ("hub/unknown", "light"), ("hub/base", "switch.relay")] {
        assert!(r.act(wrong, contract, "set", &on(true)).is_err(), "{wrong}");
    }
}

#[test]
fn a_link_to_the_hub_that_falls_is_opened_again_and_the_cameras_stay() {
    let r = with_alarm(true);
    r.read().unwrap();
    let links = || testing::subscribed().iter().filter(|u| u.contains("hub.prod")).count();
    assert_eq!(links(), 1);
    testing::set_now(NOW + 61);
    r.read().unwrap();
    assert_eq!((links(), said().pop().unwrap()["msg"]["msg"].clone()), (1, json!("RoomGetList")));
    // Nothing more is heard.
    testing::set_now(NOW + 200);
    r.read().unwrap();
    assert_eq!(links(), 2);

    testing::answer("GET", "/clap/tickets", 503, "");
    testing::set_now(NOW + 400);
    let s = read(&r);
    assert!(s.contains_key("21") && !s.contains_key("hub/door"));
    // Told once, tried once a minute.
    testing::set_now(NOW + 410);
    r.read().unwrap();
    testing::set_now(NOW + 461);
    r.read().unwrap();
    assert_eq!(testing::requests().iter().filter(|q| q.contains("/clap/tickets")).count(), 4);
    assert_eq!(testing::logs().iter().filter(|(l, m)| l == "warn" && m.contains("alarm")).count(), 1);
}

#[test]
fn no_hub_no_link_and_another_account_leaves_the_alarm() {
    bench();
    let r: Ring = testing::open(json!({}), None);
    r.read().unwrap();
    assert!(!testing::requests().iter().any(|q| q.contains("/clap/")));

    let r = with_alarm(true);
    assert!(read(&r).contains_key("hub/panel"));
    host::account_update(&json!({"hardware_id": "another"})).unwrap();
    testing::answer_json("GET", "/clients_api/ring_devices", &list());
    testing::set_now(NOW + 56);
    assert!(!read(&r).keys().any(|k| k.starts_with("hub/")));
    assert!(r.act("hub/panel", "generic.select", "set", &set(json!({"value": "Absent"}))).is_err());
}
