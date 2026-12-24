use super::*;
use breezone_module_fcm::testing::{google, sealed, welcome};
use breezone_module_sdk::{testing, Header};

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_798_000_000;
const JPEG: [u8; 4] = [0xff, 0xd8, 0xff, 0xe0];

fn at(t: i64) -> String {
    chrono::DateTime::from_timestamp(t, 0).unwrap().format("%Y-%m-%dT%H:%M:%S+00:00").to_string()
}

fn home() -> Value {
    json!({
        "account": {"id": 7, "email": "secret@example.com"},
        "networks": [{"id": 100, "name": "Maison", "armed": false}, {"id": 200, "name": "Vide", "armed": true}],
        "sync_modules": [{"id": 1, "network_id": 100, "status": "online"}],
        "cameras": [{"id": 11, "network_id": 100, "name": "Jardin", "type": "catalina", "enabled": true, "status": "done", "battery": "low", "serial": "G8T1",
            "signals": {"lfr": 5, "wifi": 4, "temp": 68, "battery": 1}, "updated_at": at(NOW - 500), "thumbnail": "/media/production/account/7/network/100/camera/11/clip"}],
        "owls": [
            {"id": 11, "network_id": 100, "name": "Salon", "type": "owl", "enabled": false, "status": "online", "thumbnail": format!("/api/v3/media/accounts/7/networks/100/owl/11/thumbnail/thumbnail.jpg?ts={}&ext=", NOW - 90)},
            {"id": 12, "network_id": 100, "name": "Allée", "type": "superior", "enabled": true, "status": "online", "thumbnail": NOW - 80},
        ],
        "doorbells": [{"id": 31, "network_id": 100, "name": "Entrée", "type": "lotus", "enabled": true, "status": "done", "battery": "ok", "thumbnail": ""}],
        "sirens": [{"id": 41, "network_id": 100, "name": "Sirène", "status": "online"}],
    })
}

fn bench() {
    testing::reset();
    testing::set_now(NOW);
    testing::account(
        "blink",
        &json!({"email": "me@example.com", "hardware_id": "HW", "tier": "e002", "account_id": 7, "refresh_token": "r0", "access_token": "a0", "expires_at": NOW + 90_000}),
    );
    testing::answer_json("GET", "rest-e002.immedia-semi.com/api/v3/accounts/7/homescreen", &home());
    testing::answer_json("POST", "/accounts/7/media", &json!({"media": []}));
    testing::answer_json("GET", "/api/v2/users/info", &json!({"client_id": 55, "account_id": 7}));
    testing::answer_json("POST", "/clients/55/update", &json!({}));
}

fn listening() -> Blink {
    bench();
    google();
    let b: Blink = testing::open(json!({}), None);
    b.read().unwrap();
    b.on_message(1, &welcome()).unwrap();
    assert!(b.push.borrow().listening() && b.told.get());
    b
}

fn event(kind: &str, camera: i64, when: i64) -> Vec<u8> {
    let inside = json!({"category": "media", "event_type": kind, "camera_id": camera.to_string(), "network_id": 100, "created_at": at(when)});
    sealed(&json!({"from": "x", "data": {"payload": inside.to_string()}})).unwrap()
}

fn state(b: &Blink, id: &str) -> State {
    b.read().unwrap().into_iter().find(|(k, _)| k == id).unwrap_or_else(|| panic!("{id}")).1
}

fn set(v: Value) -> State {
    v.as_object().cloned().unwrap()
}

fn asked(what: &str) -> usize {
    testing::requests().iter().filter(|q| q.contains(what)).count()
}

fn page(status: u16, headers: &[(&str, &str)], body: &str) -> host::Answer {
    let headers = headers.iter().map(|(n, v)| Header { name: (*n).into(), value: (*v).into() }).collect();
    host::Answer { status, headers, body: body.as_bytes().to_vec() }
}

/// The pages of the sign-in: the cookie of the first goes with every other.
fn pages() {
    let cookie = |headers: &[(&str, &str)]| assert!(headers.iter().any(|(k, v)| *k == "Cookie" && v.contains("sid=s1")), "{headers:?}");
    testing::respond("GET", "/oauth/v2/signin", move |h, _| {
        cookie(h);
        page(200, &[], r#"<html><script id="oauth-args" type="application/json">{"csrf-token": "c1"}</script></html>"#)
    });
    testing::respond("POST", "/oauth/v2/signin", move |h, body| {
        cookie(h);
        match std::str::from_utf8(body).unwrap() {
            "username=me%40example.com&password=s%26cret&csrf-token=c1" => page(412, &[], "{}"),
            _ => page(401, &[], "{}"),
        }
    });
    testing::respond("POST", "/oauth/v2/2fa/verify", move |h, body| {
        cookie(h);
        let body = std::str::from_utf8(body).unwrap();
        assert!(body.contains("csrf-token=c1"));
        page(if body.contains("2fa_code=123456") { 201 } else { 400 }, &[], r#"{"status": "auth-completed"}"#)
    });
    testing::respond("GET", "/oauth/v2/authorize", move |h, _| {
        cookie(h);
        page(302, &[("Location", "https://applinks.blink.com/signin/callback?code=k%2F1")], "")
    });
    // The last given wins.
    testing::respond("GET", "/oauth/v2/authorize?", |_, _| page(302, &[("location", "/oauth/v2/signin"), ("set-cookie", "sid=s1; Path=/; HttpOnly")], ""));
    testing::respond("POST", "/oauth/token", |_, body| {
        let body = std::str::from_utf8(body).unwrap();
        assert!(body.contains("code=k%2F1&code_verifier=") && body.contains("client_id=android"), "{body}");
        page(200, &[], r#"{"access_token": "a1", "refresh_token": "r1", "expires_in": 14400}"#)
    });
    testing::answer_json("GET", "rest-prod.immedia-semi.com/api/v1/users/tier_info", &json!({"tier": "e002", "account_id": 7}));
}

#[test]
fn the_password_then_the_code_give_an_access_and_are_not_kept() {
    bench();
    pages();
    let refused = |r: Result<()>, m: &str| assert!(matches!(&r, Err(Error::Invalid(e)) if e == m), "{r:?}");
    testing::account("blink", &json!({"email": "me@example.com", "password": "wrong"}));
    refused(Account::check(), signin::BAD_LOGIN);
    host::account_update(&json!({"password": "s&cret"})).unwrap();
    refused(Account::check(), signin::SENT);
    // A mistyped code does not make another be sent.
    host::account_update(&json!({"code": "000000"})).unwrap();
    refused(Account::check(), signin::WRONG_CODE);
    let signed = asked("POST https://api.oauth.blink.com/oauth/v2/signin");
    host::account_update(&json!({"code": "123456"})).unwrap();
    Account::check().unwrap();
    assert_eq!(asked("POST https://api.oauth.blink.com/oauth/v2/signin"), signed);
    let kept = host::account("blink").unwrap();
    assert!(["password", "code", "attempt"].iter().all(|k| kept.get(*k).is_none()), "{kept}");
    assert_eq!((&kept["refresh_token"], &kept["tier"], &kept["account_id"]), (&json!("r1"), &json!("e002"), &json!(7)));
    assert_eq!(kept["shown"]["devices"], json!(["Jardin", "Salon", "Allée", "Entrée", "Sirène"]));
}

#[test]
fn a_code_of_another_account_is_not_sent() {
    bench();
    pages();
    testing::account("blink", &json!({"email": "me@example.com", "password": "s&cret"}));
    assert!(Account::check().is_err());
    host::account_update(&json!({"email": "other@example.com", "code": "123456"})).unwrap();
    assert!(Account::check().is_err());
    assert_eq!(asked("/2fa/verify"), 0);
}

#[test]
fn the_cookies_do_not_go_to_another_site() {
    bench();
    testing::respond("GET", "/oauth/v2/authorize", |_, _| page(302, &[("location", "https://api.oauth.blink.com.example.org/x")], ""));
    testing::account("blink", &json!({"email": "me@example.com", "password": "s&cret"}));
    assert!(matches!(Account::check(), Err(Error::Unreachable(_))));
    assert_eq!(asked("example.org"), 0);
}

#[test]
fn an_access_that_ends_is_renewed_and_one_refused_is_not_asked_again() {
    bench();
    host::account_update(&json!({"expires_at": NOW - 1})).unwrap();
    testing::answer_json("POST", "/oauth/token", &json!({"access_token": "a1", "refresh_token": "r1", "expires_in": 3600}));
    let b: Blink = testing::open(json!({}), None);
    b.describe().unwrap();
    assert_eq!(host::account("blink").unwrap()["refresh_token"], "r1");

    host::account_update(&json!({"expires_at": NOW - 1})).unwrap();
    testing::answer("POST", "/oauth/token", 503, "");
    assert!(matches!(b.describe(), Err(Error::Unreachable(_))));
    testing::answer("POST", "/oauth/token", 401, "{}");
    let before = asked("/oauth/token");
    for _ in 0..3 {
        assert!(matches!(b.describe(), Err(Error::Invalid(m)) if m == api::REFUSED));
    }
    assert_eq!(asked("/oauth/token"), before + 1);
}

#[test]
fn each_device_shows_what_it_has() {
    bench();
    let b: Blink = testing::open(json!({}), None);
    let s = testing::check(&b, MANIFEST);
    let mut references: Vec<&str> = s.keys().map(String::as_str).collect();
    references.sort_unstable();
    assert_eq!(
        references,
        [
            "camera-11",
            "camera-11/battery",
            "camera-11/detection",
            "camera-11/temperature",
            "doorbell-31",
            "doorbell-31/battery",
            "doorbell-31/detection",
            "mini-11",
            "mini-11/detection",
            "mini-12",
            "mini-12/detection",
            "mini-12/light",
            "siren-41",
            "system-100"
        ]
    );
    assert_eq!((&s["camera-11/battery"]["code"], &s["doorbell-31/battery"]["code"]), (&json!("yes"), &json!("no")));
    assert_eq!((&s["camera-11/temperature"]["temperature"], &s["system-100"]["on"]), (&json!(20.0), &json!(false)));
    let pictured = |id: &str| s[id].get("image_at").and_then(Value::as_i64);
    assert_eq!((pictured("camera-11"), pictured("mini-11"), pictured("mini-12"), pictured("doorbell-31")), (Some(NOW - 500), Some(NOW - 90), Some(NOW - 80), None));
    let told = b.diagnostic().unwrap().to_string();
    assert!(["secret@", "G8T1", "Jardin"].iter().all(|w| !told.contains(w)), "{told}");
}

#[test]
fn a_camera_behind_an_offline_sync_module_is_offline() {
    bench();
    let mut h = home();
    h["sync_modules"][0]["status"] = json!("offline");
    testing::answer_json("GET", "/homescreen", &h);
    let b: Blink = testing::open(json!({}), None);
    assert_eq!((&state(&b, "camera-11")["online"], &state(&b, "mini-11")["online"]), (&json!(false), &json!(true)));
}

#[test]
fn a_ring_is_a_press_at_once_and_its_clip_is_not_another() {
    let b = listening();
    b.on_message(1, &event("button_press", 31, NOW - 2)).unwrap();
    assert_eq!(testing::presses(), [("doorbell-31".to_string(), 1, "single".to_string())]);
    // Too old to answer the door, then of a device of no one here.
    b.on_message(1, &event("button_press", 31, NOW - 900)).unwrap();
    b.on_message(1, &event("button_press", 99, NOW)).unwrap();
    // The clip of the same ring, a little later.
    testing::answer_json("POST", "/accounts/7/media", &json!({"media": [{"device_id": 31, "network_id": 100, "created_at": at(NOW + 15), "source": "button_press"}]}));
    testing::set_now(NOW + 60);
    assert_eq!(state(&b, "doorbell-31")["last_event"], "Sonnette");
    assert_eq!(testing::presses().len(), 1);
    b.on_message(1, &event("button_press", 31, NOW + 58)).unwrap();
    assert_eq!(testing::presses().len(), 2);
}

#[test]
fn a_motion_shows_a_minute() {
    let b = listening();
    b.on_message(1, &event("pir", 12, NOW)).unwrap();
    b.on_message(1, &event("low_battery", 11, NOW)).unwrap();
    assert_eq!((&state(&b, "mini-12")["motion"], &state(&b, "camera-11")["motion"]), (&json!(true), &json!(false)));
    testing::set_now(NOW + 61);
    assert_eq!(state(&b, "mini-12")["motion"], false);
}

#[test]
fn without_notifications_the_clips_tell_the_events() {
    bench();
    testing::answer("POST", "/checkin", 500, "");
    let clips = |t: i64| {
        let of = |device: i64, source: &str| json!({"device_id": device, "network_id": 100, "created_at": at(t), "source": source});
        testing::answer_json("POST", "/accounts/7/media", &json!({"media": [of(31, "button_press"), of(12, "pir"), of(11, "snapshot")]}));
    };
    clips(NOW - 10);
    let b: Blink = testing::open(json!({}), None);
    b.read().unwrap();
    assert!(testing::presses().is_empty(), "the first reading only notes the last ring");
    // Known 70 s after it began: still shown.
    clips(NOW + 50);
    testing::set_now(NOW + 120);
    assert_eq!((&state(&b, "mini-12")["motion"], &state(&b, "camera-11")["motion"]), (&json!(true), &json!(false)));
    b.read().unwrap();
    assert_eq!(testing::presses().len(), 1);
}

#[test]
fn another_account_starts_from_nothing() {
    let b = listening();
    b.on_message(1, &event("pir", 12, NOW)).unwrap();
    b.act("mini-12/light", "light", "set", &set(json!({"on": true}))).unwrap_err();
    let old = host::store_get("push").unwrap();
    host::account_update(&json!({"hardware_id": "OTHER", "account_id": 8})).unwrap();
    let theirs = json!({"networks": [{"id": 100, "name": "Autre", "armed": true}], "owls": [{"id": 12, "network_id": 100, "name": "Autre", "type": "superior", "status": "online", "enabled": true}]});
    testing::answer_json("GET", "/accounts/8/homescreen", &theirs);
    testing::set_now(NOW + 56);
    let s = b.read().unwrap();
    assert!(s.iter().all(|(k, _)| k == "system-100" || k.starts_with("mini-12")), "{s:?}");
    assert!(!state(&b, "mini-12").contains_key("last_event"));
    assert_ne!(host::store_get("push").unwrap(), old);
    assert!(b.act("doorbell-31/detection", "generic.switch", "set", &set(json!({"on": true}))).is_err());
}

#[test]
fn the_orders_reach_the_right_device() {
    bench();
    let b: Blink = testing::open(json!({}), None);
    b.read().unwrap();
    testing::answer_json("POST", "/network", &json!({"id": 1, "network_id": 100}));
    let on = |id: &str, on: bool| {
        let kind = if id.ends_with("light") { "light" } else { "generic.switch" };
        b.act(id, kind, "set", &set(json!({"on": on}))).unwrap();
        assert_eq!(state(&b, id)["on"], on, "{id}");
    };
    for (id, turned, path) in [
        ("system-100", true, "/api/v1/accounts/7/networks/100/state/arm"),
        ("system-100", false, "/api/v1/accounts/7/networks/100/state/disarm"),
        ("camera-11/detection", false, "/network/100/camera/11/disable"),
        ("doorbell-31/detection", false, "/networks/100/doorbells/31/disable"),
        ("mini-11/detection", true, "/networks/100/owls/11/config"),
        ("mini-12/light", true, "/networks/100/owls/12/lights/on"),
        ("siren-41", true, "/networks/100/sirens/41/activate"),
        ("siren-41", false, "/networks/100/sirens/deactivate"),
    ] {
        let before = asked(path);
        on(id, turned);
        assert_eq!(asked(path), before + 1, "{path}");
    }
    on("siren-41", true);
    testing::set_now(NOW + SIREN_S);
    assert_eq!(state(&b, "siren-41")["on"], false);
    for wrong in ["mini-11/light", "camera-99/detection", "system-200"] {
        assert!(b.act(wrong, "generic.switch", "set", &set(json!({"on": true}))).is_err(), "{wrong}");
    }

    testing::answer_json("POST", "/state/arm", &json!({"message": "System is busy, please wait", "code": 307}));
    let r = b.act("system-100", "generic.switch", "set", &set(json!({"on": true})));
    assert!(matches!(r, Err(Error::Unreachable(m)) if m == api::BUSY));
    assert_eq!(state(&b, "system-100")["on"], false);
}

#[test]
fn a_photo_is_made_on_demand_only_and_shown_at_the_next_reading() {
    bench();
    let b: Blink = testing::open(json!({}), None);
    b.read().unwrap();
    testing::answer("GET", "/media/", 200, JPEG);
    assert_eq!(b.picture("mini-11").unwrap().data, JPEG);
    b.picture("camera-11").unwrap();
    assert!(testing::requests().last().unwrap().ends_with("e002.immedia-semi.com/media/production/account/7/network/100/camera/11/clip.jpg"));
    b.picture("mini-12").unwrap();
    assert!(testing::requests().last().unwrap().contains("/networks/100/superior/12/thumbnail/thumbnail.jpg?ts="));
    assert!(b.picture("doorbell-31").is_err() && b.picture("siren-41").is_err());
    assert_eq!(asked("POST https://rest-e002.immedia-semi.com/network"), 0);

    testing::answer_json("POST", "/thumbnail", &json!({"id": 1, "network_id": 100}));
    b.act("camera-11/photo", "generic.button", "press", &State::new()).unwrap();
    let listed = asked("/homescreen");
    b.read().unwrap();
    assert_eq!(asked("/homescreen"), listed, "too early");
    testing::set_now(NOW + 30);
    b.read().unwrap();
    assert_eq!(asked("/homescreen"), listed + 1);
}

#[test]
fn a_picture_is_asked_of_the_server_of_the_account_only() {
    let unit = |thumbnail: Value| {
        let h = json!({"networks": [], "owls": [{"id": 1, "network_id": 2, "type": "owl", "updated_at": at(NOW), "thumbnail": thumbnail}]});
        Unit::all(&h).remove(0).thumbnail().map(|(p, _)| p)
    };
    assert_eq!(unit(json!("https://elsewhere.example/a/b?ts=5&ext=")), Some("/a/b?ts=5&ext=".into()));
    assert_eq!(unit(json!("//elsewhere.example/a")), None);
    assert_eq!(unit(json!(null)), None);
}
