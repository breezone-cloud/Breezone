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
