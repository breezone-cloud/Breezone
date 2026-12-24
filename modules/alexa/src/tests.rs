use super::*;
use breezone_module_sdk::{serde_json, testing, Header};

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_798_000_000;
const ECHO: &str = "echo-G0AA";

fn account() -> Value {
    json!({"email": "me@example.com", "refresh_token": "r0", "serial": "S", "site": "fr", "customer": "CUST", "cookies": {"at-acbfr": "c0"}, "csrf": "77"})
}

fn speaker(serial: &str, name: &str) -> Value {
    json!({"accountName": name, "serialNumber": serial, "deviceType": "A4ZXE0RM7LQ7A", "deviceFamily": "ECHO", "online": true, "capabilities": ["AUDIO_PLAYER", "MICROPHONE", "VOLUME_SETTING"]})
}

fn list() -> Value {
    let other = |family: &str, serial: &str| {
        let mut d = speaker(serial, "Ailleurs");
        d["deviceFamily"] = json!(family);
        d
    };
    let mut group = other("WHA", "GRP1");
    group["accountName"] = json!("Partout");
    group["clusterMembers"] = json!(["G0AA", "G0BB"]);
    let mut cut = speaker("G0CC", "Garage");
    cut["online"] = json!(false);
    let mut tv = other("FIRE_TV", "TV1");
    tv["capabilities"] = json!(["MICROPHONE"]);
    json!({"devices": [speaker("G0AA", "Salon"), speaker("G0BB", "Cuisine"), cut, group, tv, other("VOX", "APP1"), other("REAVER", "PC1"), other("THIRD_PARTY_VOX_ACCESSORY", "EAR1")]})
}

fn text(t: &str) -> Value {
    json!({"value": {"text": t}})
}

fn graph(body: &Value) -> Value {
    let property = |feature: &str, p: Value| json!({"name": feature, "instance": null, "properties": [p]});
    let range = |i: &str, v: f64| json!({"name": "range", "instance": i, "properties": [{"name": "rangeValue", "error": null, "rangeValue": {"value": v}}]});
    let endpoints = if body["operationName"] == "getDevicesBaseData" {
        json!([
            {"endpointId": "E1", "serialNumber": text("G0AA")},
            {"endpointId": "E9", "serialNumber": text("AQ1"), "friendlyNameObject": text("Air du salon"), "legacyIdentifiers": {"dmsIdentifier": {"deviceType": text("AEZME1X38KDRA")}}},
        ])
    } else {
        assert_eq!(body["variables"]["endpointIds"], json!(["E1", "E9"]));
        json!([
            {"endpointId": "E1", "features": [
                property("temperatureSensor", json!({"error": null, "value": {"value": 69.8, "scale": "FAHRENHEIT"}})),
                property("lightSensor", json!({"error": null, "illuminanceValue": {"value": 120.0}})),
                property("motionSensor", json!({"error": null, "detectionStateValue": "DETECTED"})),
                property("connectivity", json!({"error": null, "reachabilityStatusValue": "OK"})),
            ]},
            {"endpointId": "E9", "features": [
                property("temperatureSensor", json!({"error": null, "value": {"value": -280.0, "scale": "CELSIUS"}})),
                range("4", 48.0), range("5", 3.0), range("6", 7.0), range("7", 9.0), range("8", 0.0),
            ]},
        ])
    };
    json!({"data": {"listEndpoints": {"endpoints": endpoints}}})
}

fn ok(v: &Value) -> host::Answer {
    page(200, &[], &v.to_string())
}

fn page(status: u16, headers: &[(&str, &str)], body: &str) -> host::Answer {
    let headers = headers.iter().map(|(n, v)| Header { name: (*n).into(), value: (*v).into() }).collect();
    host::Answer { status, headers, body: body.as_bytes().to_vec() }
}

fn header<'a>(headers: &[(&str, &'a str)], name: &str) -> &'a str {
    headers.iter().find(|(k, _)| *k == name).map_or("", |(_, v)| v)
}

/// The site of an account.
fn site(host_: &str) {
    testing::answer_json("GET", &format!("{host_}/api/devices-v2/device"), &list());
    testing::respond("POST", &format!("{host_}/nexus/v1/graphql"), |_, b| ok(&graph(&serde_json::from_slice(b).unwrap())));
    testing::answer_json("GET", &format!("{host_}/api/dnd/device-status-list"), &json!({"doNotDisturbDeviceStatusList": [{"deviceSerialNumber": "G0BB", "enabled": true}]}));
    let volume = |dsn: &str, v: i64| json!({"dsn": dsn, "speakerVolume": v, "speakerMuted": false});
    testing::answer_json("GET", "/allDeviceVolumes", &json!({"volumes": [volume("G0AA", 40), volume("G0BB", 21)]}));
    playing(&json!([{
        "endpointList": [{"id": {"deviceSerialNumber": "GRP1"}, "memberList": [{"deviceSerialNumber": "G0AA"}]}],
        "nowPlayingData": {"playerState": "PLAYING", "infoText": {"title": "So What", "subText1": "Miles Davis", "subText2": "Kind of Blue"},
            "mainArt": {"largeUrl": "https://m.media-amazon.com/a.jpg"}, "provider": {"providerName": "Amazon Music"}, "transport": {"shuffle": "ENABLED"}},
    }]));
    testing::answer("POST", "/api/np/command", 200, "");
    testing::answer("POST", "/api/behaviors/preview", 200, "");
    testing::answer("PUT", "/api/dnd/status", 200, "{}");
}

fn playing(sessions: &Value) {
    testing::answer_json("GET", "/api/np/list-media-sessions", &json!({"mediaSessionList": sessions}));
}

fn bench() -> Alexa {
    testing::reset();
    testing::set_now(NOW);
    testing::account("alexa", &account());
    site("https://alexa.amazon.fr");
    testing::open(json!({}), None)
}

/// What is sent there from now on.
fn sent(method: &str, path: &str) -> std::rc::Rc<RefCell<Vec<Value>>> {
    let log = std::rc::Rc::new(RefCell::new(vec![]));
    let kept = std::rc::Rc::clone(&log);
    testing::respond(method, path, move |h, b| {
        assert_eq!(header(h, "csrf"), "77");
        kept.borrow_mut().push(serde_json::from_slice(b).unwrap());
        page(200, &[], "")
    });
    log
}

/// The operations of the last routine run.
fn operations(log: &RefCell<Vec<Value>>) -> Vec<Value> {
    let last = log.borrow().last().cloned().expect("a routine");
    let sequence: Value = serde_json::from_str(last["sequenceJson"].as_str().unwrap()).unwrap();
    sequence["startNode"]["nodesToExecute"].as_array().unwrap().clone()
}

fn set(v: Value) -> State {
    v.as_object().cloned().unwrap()
}

fn state(a: &Alexa, id: &str) -> State {
    a.read().unwrap().into_iter().find(|(k, _)| k == id).unwrap_or_else(|| panic!("{id}")).1
}

/// In place of what was given by `respond`, which comes before `answer`.
fn instead(method: &str, path: &str, status: u16, body: impl Into<String>) {
    let body = body.into();
    testing::respond(method, path, move |_, _| page(status, &[], &body));
}

fn asked(what: &str) -> usize {
    testing::requests().iter().filter(|q| q.contains(what)).count()
}

const START: &str = r#"<html><form name="register" action="https://www.amazon.com/ap/register"><input name="appAction" type="hidden" value="REGISTER"/><input name="email" type="email"></form>
<form action="/ax/claim?arb=1&amp;x=2" method="post" name="signIn"><input name="appAction" type="hidden" value="CLAIM"/><input name="email" type="email"/><input type="password" name="password"></form></html>"#;
const PASSWORD: &str = r#"<form name="signIn" method="post" action="https://www.amazon.com/ap/signin"><input type="hidden" name="appAction" value="PWD"/><input type="password" name="password"/></form>"#;
const ERROR: &str = r#"<div id="auth-error-message-box"><h4>There was a problem</h4></div>"#;
const MFA: &str = r#"<form id="auth-mfa-form" method="post" action="https://www.amazon.com/ap/mfa"><input type="hidden" name="appAction" value="MFA"/><input id="auth-mfa-otpcode" type="tel" name="otpCode"/></form>"#;

/// The pages of the sign-in: the cookie of the first goes with every other.
fn pages() {
    let cookie = |h: &[(&str, &str)]| assert!(["sid=s1", "frc=", "map-md="].iter().all(|c| header(h, "Cookie").contains(c)), "{h:?}");
    let typed = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap();
    testing::respond("GET", "https://www.amazon.com/ap/signin?", |_, _| page(302, &[("location", "/ap/signin/0"), ("set-cookie", "sid=s1; Path=/; HttpOnly")], ""));
    testing::respond("GET", "https://www.amazon.com/ap/signin/0", move |h, _| {
        cookie(h);
        page(404, &[], START)
    });
    testing::respond("POST", "https://www.amazon.com/ax/claim?arb=1&x=2", move |h, b| {
        cookie(h);
        assert_eq!(typed(b), "appAction=CLAIM&email=me%40example.com");
        page(200, &[], PASSWORD)
    });
    testing::respond("POST", "https://www.amazon.com/ap/signin", move |h, b| {
        cookie(h);
        match typed(b).as_str() {
            "appAction=PWD&password=s%26cret" => page(200, &[], MFA),
            _ => page(200, &[], &format!("{ERROR}{PASSWORD}")),
        }
    });
    testing::respond("POST", "https://www.amazon.com/ap/mfa", move |h, b| {
        cookie(h);
        if typed(b).contains("otpCode=123456&") {
            page(302, &[("Location", "https://www.amazon.com/ap/maplanding?openid.oa2.authorization_code=k%2F1&x=2")], "")
        } else {
            page(200, &[], &format!("{ERROR}{MFA}"))
        }
    });
    testing::respond("POST", "https://api.amazon.com/auth/register", |_, b| {
        let v: Value = serde_json::from_slice(b).unwrap();
        assert_eq!((&v["auth_data"]["authorization_code"], &v["registration_data"]["app_name"]), (&json!("k/1"), &json!("Breezone")));
        ok(&json!({"response": {"success": {
            "tokens": {"bearer": {"access_token": "a1", "refresh_token": "r1"}, "store_authentication_cookie": {"cookie": "t1"}, "website_cookies": [{"Name": "session-id", "Value": "\"i1\""}]},
            "extensions": {"customer_info": {"home_region": "EU"}},
        }}}))
    });
    testing::respond("GET", "https://alexa.amazon.com/api/welcome", |h, _| {
        assert_eq!(header(h, "Cookie"), "session-id=i1; session-token=t1");
        ok(&json!({"alexaHostName": "alexa.amazon.fr"}))
    });
    renewed("c1");
    testing::respond("GET", "https://alexa.amazon.fr/api/users/me", |h, _| {
        assert_eq!(header(h, "Cookie"), "at-acbfr=c1");
        page(200, &[("Set-Cookie", "csrf=99; Path=/")], r#"{"id": "CUST", "countryOfResidence": "FR"}"#)
    });
}

/// Amazon gives these cookies for the kept token.
fn renewed(value: &'static str) {
    testing::respond("POST", "https://api.amazon.com/auth/token", move |_, b| {
        assert!(String::from_utf8_lossy(b).contains("domain=www.amazon.fr"));
        ok(&json!({"response": {"tokens": {"cookies": {".amazon.fr": [{"Name": "at-acbfr", "Value": format!("\"{value}\"")}]}}}}))
    });
}

fn signing() {
    bench();
    pages();
    testing::account("alexa", &json!({"email": "me@example.com", "password": "s&cret"}));
}

fn refused(m: &str) {
    let r = Account::check();
    assert!(matches!(&r, Err(Error::Invalid(e)) if e == m), "{r:?}");
}

#[test]
fn the_password_then_the_code_give_an_access_and_are_not_kept() {
    signing();
    host::account_update(&json!({"password": "wrong"})).unwrap();
    refused(signin::BAD_LOGIN);
    host::account_update(&json!({"password": "s&cret"})).unwrap();
    refused(signin::ASKED);
    // A mistyped code does not make the whole sign-in start again.
    let started = asked("/ap/signin?");
    host::account_update(&json!({"code": "000000"})).unwrap();
    refused(signin::WRONG_CODE);
    host::account_update(&json!({"code": "123 456"})).unwrap();
    Account::check().unwrap();
    assert_eq!(asked("/ap/signin?"), started);
    let kept = host::account("alexa").unwrap();
    assert!(["password", "code", "attempt"].iter().all(|k| kept.get(*k).is_none()), "{kept}");
    assert_eq!((&kept["refresh_token"], &kept["site"], &kept["customer"]), (&json!("r1"), &json!("fr"), &json!("CUST")));
    assert_eq!(kept["shown"]["devices"], json!(["Salon", "Cuisine", "Garage", "Partout", "Air du salon"]));
    // Without them, the link still holds.
    Account::check().unwrap();
}

#[test]
fn the_code_of_an_app_may_come_with_the_password() {
    signing();
    host::account_update(&json!({"code": "123456"})).unwrap();
    Account::check().unwrap();
    assert_eq!(host::account("alexa").unwrap()["refresh_token"], "r1");
}

#[test]
fn a_code_that_comes_too_late_starts_a_new_sign_in() {
    signing();
    refused(signin::ASKED);
    // The first page again for the sign-in that has ended, the end for the new one.
    let ended = Cell::new(true);
    testing::respond("POST", "https://www.amazon.com/ap/mfa", move |_, _| {
        if ended.replace(false) {
            page(200, &[], START)
        } else {
            page(302, &[("Location", "https://www.amazon.com/ap/maplanding?openid.oa2.authorization_code=k%2F1&x=2")], "")
        }
    });
    host::account_update(&json!({"code": "123456"})).unwrap();
    Account::check().unwrap();
    assert_eq!(asked("/ap/mfa"), 2);
}

#[test]
fn a_sign_in_that_leads_elsewhere_is_not_gone_on_with() {
    signing();
    refused(signin::ASKED);
    instead("POST", "https://www.amazon.com/ap/mfa", 200, r#"<form action="/ap/cvf/verify"><input name="code"></form>"#);
    host::account_update(&json!({"code": "123456"})).unwrap();
    refused(signin::OTHER);
    let a = host::account("alexa").unwrap();
    assert!(a.get("attempt").is_none() && a["resume"] == true, "{a}");
}

#[test]
fn a_code_of_another_account_does_not_go_on_with_the_sign_in() {
    signing();
    refused(signin::ASKED);
    testing::respond("POST", "https://www.amazon.com/ax/claim", |_, _| page(200, &[], &format!("{ERROR}{START}")));
    host::account_update(&json!({"email": "other@example.com", "code": "123456"})).unwrap();
    refused(signin::BAD_LOGIN);
    assert_eq!(asked("/ap/mfa"), 0);
}

#[test]
fn what_amazon_asks_beyond_a_code_is_told() {
    signing();
    instead("POST", "https://www.amazon.com/ap/signin", 200, r#"<form action="/ap/cvf/verify"><input name="code"></form>"#);
    refused(signin::OTHER);
    instead("GET", "https://www.amazon.com/ap/signin/0", 200, r#"<form id="cvf-aamation-challenge-form" action="verify"></form>"#);
    refused(signin::CAPTCHA);
    assert_eq!(asked("language=ja_JP"), 1);
}

#[test]
fn what_is_typed_does_not_go_to_another_site() {
    for action in ["https://www.amazon.com.example.org/x", "//example.org/x", "http://www.amazon.com/x"] {
        signing();
        instead("GET", "https://www.amazon.com/ap/signin/0", 200, format!(r#"<form name="signIn" action="{action}"><input name="email"></form>"#));
        assert!(matches!(Account::check(), Err(Error::Unreachable(_))), "{action}");
        assert_eq!(asked("example.org") + asked("http://"), 0);
    }
}

#[test]
fn every_site_is_one_the_module_may_reach() {
    let m: Value = serde_json::from_str(MANIFEST).unwrap();
    let hosts = m["permissions"]["network"]["hosts"].as_array().unwrap();
    for (site, _) in api::SITES {
        assert!(hosts.contains(&json!(format!("alexa.amazon.{site}"))), "{site}");
    }
    assert_eq!(hosts.len(), api::SITES.len() + 2);
}

#[test]
fn cookies_that_end_are_renewed_and_a_token_refused_is_not_asked_again() {
    let a = bench();
    renewed("c1");
    testing::respond("GET", "/api/devices-v2/device", |h, _| match header(h, "Cookie") {
        c if c.contains("at-acbfr=c1") => ok(&list()),
        _ => page(302, &[("location", "https://www.amazon.fr/ap/signin")], ""),
    });
    a.describe().unwrap();
    assert_eq!(host::account("alexa").unwrap()["cookies"]["at-acbfr"], "c1");

    // Refused at once with new cookies: they are not the reason.
    instead("GET", "/api/devices-v2/device", 401, "");
    let before = asked("/auth/token");
    assert!(matches!(a.describe(), Err(Error::Invalid(m)) if m == api::REFUSED));
    assert_eq!(asked("/auth/token"), before);

    testing::set_now(NOW + 3600);
    instead("POST", "/auth/token", 503, "");
    assert!(matches!(a.describe(), Err(Error::Unreachable(_))));
    instead("POST", "/auth/token", 400, "{}");
    let before = asked("/auth/token");
    for _ in 0..3 {
        assert!(matches!(a.describe(), Err(Error::Invalid(m)) if m == api::REFUSED));
    }
    assert_eq!(asked("/auth/token"), before + 1);
}

#[test]
fn each_device_shows_what_it_has() {
    let a = bench();
    let s = testing::check(&a, MANIFEST);
    let mut references: Vec<&str> = s.keys().map(String::as_str).collect();
    references.sort_unstable();
    assert_eq!(
        references,
        [
            "air-AQ1",
            "air-AQ1/co",
            "air-AQ1/pm10",
            "air-AQ1/pm25",
            "air-AQ1/voc",
            "echo-G0AA",
            "echo-G0AA/dnd",
            "echo-G0AA/motion",
            "echo-G0AA/sensor",
            "echo-G0BB",
            "echo-G0BB/dnd",
            "group-GRP1"
        ],
        "neither the phones nor what is offline"
    );
    assert!(a.describe().unwrap().devices.iter().any(|d| d.reference == "echo-G0CC"));
    let salon = &s[ECHO];
    assert_eq!((&salon["playing"], &salon["title"], &salon["artist"], &salon["volume"]), (&json!(true), &json!("So What"), &json!("Miles Davis"), &json!(40)));
    assert_eq!((&s["group-GRP1"]["volume"], &s["group-GRP1"]["playing"], &s["echo-G0BB"]["playing"]), (&json!(30), &json!(true), &json!(false)));
    assert_eq!((&s["echo-G0AA/dnd"]["on"], &s["echo-G0BB/dnd"]["on"]), (&json!(false), &json!(true)));
    assert_eq!((&s["echo-G0AA/sensor"], &s["echo-G0AA/motion"]["motion"]), (&set(json!({"temperature": 21.0, "illuminance": 120.0})), &json!(true)));
    assert_eq!((&s["air-AQ1"], &s["air-AQ1/pm25"]), (&set(json!({"humidity": 48.0})), &set(json!({"value": 7.0, "unit": "µg/m³"}))));
    let told = a.diagnostic().unwrap().to_string();
    assert!(["G0AA", "Salon", "CUST"].iter().all(|w| !told.contains(w)), "{told}");
}

#[test]
fn the_speakers_do_without_their_sensors() {
    let a = bench();
    instead("POST", "/nexus/v1/graphql", 500, "");
    let s = testing::check(&a, MANIFEST);
    assert!(s.contains_key(ECHO) && !s.contains_key("echo-G0AA/sensor"));
}

#[test]
fn a_text_is_said_by_the_speaker_or_by_those_of_the_group() {
    let a = bench();
    let log = sent("POST", "/api/behaviors/preview");
    a.act(ECHO, "voice.speech", "say", &set(json!({"text": " Le linge\nest prêt "}))).unwrap();
    let ops = operations(&log);
    let p = &ops[0]["operationPayload"];
    assert_eq!((ops.len(), &ops[0]["type"], &p["textToSpeak"]), (1, &json!("Alexa.Speak"), &json!("Le linge est prêt")));
    assert_eq!((&p["locale"], &p["customerId"], &p["target"]["devices"][0]["deviceSerialNumber"]), (&json!("fr-FR"), &json!("CUST"), &json!("G0AA")));
    a.act("group-GRP1", "voice.speech", "say", &set(json!({"text": "À table"}))).unwrap();
    let who: Vec<Value> = operations(&log).iter().map(|o| o["operationPayload"]["deviceSerialNumber"].clone()).collect();
    assert_eq!(who, ["G0AA", "G0BB"]);
    let n = log.borrow().len();
    assert!(a.act(ECHO, "voice.speech", "say", &set(json!({"text": "  "}))).is_err());
    assert_eq!(log.borrow().len(), n);
}

#[test]
fn alexa_is_asked_as_by_voice() {
    let a = bench();
    let log = sent("POST", "/api/behaviors/preview");
    a.act(ECHO, "voice.assistant", "ask", &set(json!({"text": "joue du jazz"}))).unwrap();
    let ops = operations(&log);
    assert_eq!((&ops[0]["type"], &ops[0]["operationPayload"]["text"]), (&json!("Alexa.TextCommand"), &json!("joue du jazz")));
    assert!(matches!(a.act("group-GRP1", "voice.assistant", "ask", &set(json!({"text": "x"}))), Err(Error::Unsupported(_))));
}

#[test]
fn the_volume_and_the_silence_show_at_once() {
    let a = bench();
    a.read().unwrap();
    let log = sent("POST", "/api/behaviors/preview");
    let on = |id: &str, v: Value| a.act(id, "media.player", "set", &set(v)).unwrap();
    let value = |log: &RefCell<Vec<Value>>| operations(log)[0]["operationPayload"]["value"].clone();
    on(ECHO, json!({"volume": 25}));
    assert_eq!((value(&log), state(&a, ECHO)["volume"].clone()), (json!("25"), json!(25)));
    on(ECHO, json!({"muted": true}));
    assert_eq!((value(&log), state(&a, ECHO)["muted"].clone()), (json!("0"), json!(true)));
    on(ECHO, json!({"muted": false}));
    assert_eq!((value(&log), state(&a, ECHO)["muted"].clone()), (json!("25"), json!(false)));
    on("group-GRP1", json!({"volume": 10}));
    assert_eq!(operations(&log).len(), 2);
    assert_eq!((&state(&a, "echo-G0BB")["volume"], &state(&a, "group-GRP1")["volume"]), (&json!(10), &json!(10)));
    // Amazon has the last word, once settled.
    testing::set_now(NOW + SETTLE_S);
    assert_eq!(state(&a, ECHO)["volume"], 40);
}

#[test]
fn each_speaker_of_a_group_gets_its_own_volume_back() {
    let a = bench();
    a.read().unwrap();
    let log = sent("POST", "/api/behaviors/preview");
    let on = |id: &str, v: Value| a.act(id, "media.player", "set", &set(v)).unwrap();
    let values = || operations(&log).iter().map(|o| o["operationPayload"]["value"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    on("group-GRP1", json!({"muted": true}));
    assert_eq!((values(), state(&a, "group-GRP1")["muted"].clone()), (vec!["0".to_string(), "0".into()], json!(true)));
    // One of them alone, then the rest: the first keeps what it has.
    on("echo-G0BB", json!({"muted": false}));
    assert_eq!(values(), ["21"]);
    on("group-GRP1", json!({"muted": true}));
    on("group-GRP1", json!({"muted": false}));
    assert_eq!(values(), ["40", "21"]);
    assert_eq!((&state(&a, "group-GRP1")["volume"], &state(&a, "group-GRP1")["muted"]), (&json!(30), &json!(false)));
}

#[test]
fn a_volume_asked_with_the_sound_is_the_one_kept() {
    let a = bench();
    a.read().unwrap();
    let log = sent("POST", "/api/behaviors/preview");
    a.act(ECHO, "media.player", "set", &set(json!({"muted": true}))).unwrap();
    a.act(ECHO, "media.player", "set", &set(json!({"volume": 20, "muted": false}))).unwrap();
    assert_eq!((operations(&log)[0]["operationPayload"]["value"].clone(), log.borrow().len()), (json!("20"), 2));
}

#[test]
fn a_motion_sensor_in_error_tells_nothing() {
    let a = bench();
    testing::respond("POST", "/nexus/v1/graphql", |_, b| {
        let mut v = graph(&serde_json::from_slice(b).unwrap());
        if let Some(p) = v.pointer_mut("/data/listEndpoints/endpoints/0/features/2/properties/0") {
            *p = json!({"error": {"type": "ENDPOINT_UNREACHABLE"}, "detectionStateValue": null});
        }
        ok(&v)
    });
    let s = testing::check(&a, MANIFEST);
    assert!(!s.contains_key("echo-G0AA/motion") && s.contains_key("echo-G0AA/sensor"));
}

#[test]
fn the_playback_is_driven_where_something_plays() {
    let a = bench();
    a.read().unwrap();
    let log = sent("POST", "/api/np/command?deviceSerialNumber=G0AA&deviceType=A4ZXE0RM7LQ7A");
    let act = |id: &str, action: &str, v: Value| a.act(id, "media.player", action, &set(v));
    act(ECHO, "set", json!({"playing": false})).unwrap();
    assert_eq!(state(&a, ECHO)["playing"], false);
    act(ECHO, "next", json!({})).unwrap();
    act(ECHO, "play_mode", json!({"shuffle": true})).unwrap();
    assert_eq!(state(&a, ECHO)["shuffle"], true);
    assert_eq!(*log.borrow(), [json!({"type": "PauseCommand"}), json!({"type": "NextCommand"}), json!({"type": "ShuffleCommand", "shuffle": true})]);
    assert!(matches!(act("echo-G0BB", "set", json!({"playing": true})), Err(Error::Invalid(m)) if m == NOTHING));
    act("echo-G0BB", "set", json!({"playing": false})).unwrap();
    for wrong in ["echo-NONE", "echo-G0AA/dnd", "air-AQ1"] {
        assert!(act(wrong, "next", json!({})).is_err(), "{wrong}");
    }
}

#[test]
fn do_not_disturb_set_by_voice_shows_within_a_minute() {
    let a = bench();
    assert_eq!(state(&a, "echo-G0AA/dnd")["on"], false);
    testing::answer_json("GET", "/api/dnd/device-status-list", &json!({"doNotDisturbDeviceStatusList": [{"deviceSerialNumber": "G0AA", "enabled": true}]}));
    testing::set_now(NOW + 60);
    assert_eq!(state(&a, "echo-G0AA/dnd")["on"], true);
}

#[test]
fn do_not_disturb_is_set() {
    let a = bench();
    a.read().unwrap();
    let log = sent("PUT", "/api/dnd/status");
    a.act("echo-G0AA/dnd", "generic.switch", "set", &set(json!({"on": true}))).unwrap();
    assert_eq!(log.borrow()[0], json!({"deviceSerialNumber": "G0AA", "deviceType": "A4ZXE0RM7LQ7A", "enabled": true}));
    assert_eq!(state(&a, "echo-G0AA/dnd")["on"], true);
}

#[test]
fn an_order_without_its_token_first_asks_for_one() {
    let a = bench();
    host::account_update(&json!({"csrf": null})).unwrap();
    a.read().unwrap();
    testing::respond("GET", "/api/users/me", |_, _| page(200, &[("set-cookie", "csrf=77; Path=/")], r#"{"id": "CUST"}"#));
    let log = sent("PUT", "/api/dnd/status");
    a.act("echo-G0AA/dnd", "generic.switch", "set", &set(json!({"on": true}))).unwrap();
    assert_eq!((log.borrow().len(), &host::account("alexa").unwrap()["csrf"]), (1, &json!("77")));
}

#[test]
fn amazon_is_not_read_more_than_once_a_minute() {
    let a = bench();
    a.read().unwrap();
    let listed = asked("list-media-sessions");
    testing::set_now(NOW + 30);
    a.read().unwrap();
    assert_eq!(asked("list-media-sessions"), listed);
    testing::set_now(NOW + 60);
    a.read().unwrap();
    assert_eq!((asked("list-media-sessions"), asked("devices-v2")), (listed + 1, 1));
}

#[test]
fn another_account_starts_from_nothing() {
    let a = bench();
    a.read().unwrap();
    testing::account("alexa", &json!({"refresh_token": "r9", "site": "de", "customer": "OTHER", "cookies": {"at-acbde": "z"}, "csrf": "77"}));
    let theirs = json!({"devices": [speaker("G9ZZ", "Autre")]});
    testing::answer_json("GET", "https://alexa.amazon.de/api/devices-v2/device", &theirs);
    testing::answer_json("POST", "https://alexa.amazon.de/nexus/v1/graphql", &json!({"data": {"listEndpoints": {"endpoints": []}}}));
    playing(&json!([]));
    // An order to a speaker of the former account does not go out.
    let before = asked("/api/behaviors/preview");
    assert!(a.act(ECHO, "voice.speech", "say", &set(json!({"text": "x"}))).is_err());
    assert_eq!(asked("/api/behaviors/preview"), before);
    let s = a.read().unwrap();
    assert!(!s.is_empty() && s.iter().all(|(k, _)| k.starts_with("echo-G9ZZ")), "{s:?}");
}
