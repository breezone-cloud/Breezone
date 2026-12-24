//! The Fire TV module on the testing bench: Amazon's service by its answers, ADB by a TV that
//! speaks it message by message.

use super::*;
use breezone_module_sdk::testing;
use rsa::pkcs8::{EncodePrivateKey, LineEnding};
use rsa::traits::PublicKeyParts;
use rsa::{BigUint, Pkcs1v15Sign};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// Two primes made for these tests: the key they give opens nothing.
const P: &[u8] = b"CB65A7A3551AE37209CE970AA850C2BAF4B8070A402A54EF90415190410EF7D24BF57620EE6313AADBA7132ABB162C2535BBFCDADC3799453F101002C24D38B2708A979A0403D3E9EFED65152735ABE2884981675D0E47CE0305C9DE372D45AFBE44D993C9B6375F5E8909FF9CC800077C1B2B0CC88EBA93E255C2372BCE4611";
const Q: &[u8] = b"E237E5D5A3C8E6D04E10DA3749CEB250AC4B2E41A118E304D7C53B5789F548C71798F9E8F811E84625E0A884209F16BC8100D6BDB42CA1234B4F7C4DE798B7AEEC42C1EF25533EC6CC4FBBDFB3435CD44148E8D573DAA45040EC1175F5E543B0509B99D8D2F5632FAA97B82C58FA7EB5FC998FD5FBD1ACD6FCCD17A9549C7CAB";

fn test_key() -> RsaPrivateKey {
    let prime = |hex| BigUint::parse_bytes(hex, 16).unwrap();
    RsaPrivateKey::from_p_q(prime(P), prime(Q), BigUint::from(65537u32)).unwrap()
}

fn params(v: Value) -> State {
    v.as_object().unwrap().clone()
}

fn open(with_adb: bool) -> FireTv {
    let mut secret = json!({"token": "tok"});
    if with_adb {
        secret["key"] = json!(test_key().to_pkcs8_pem(LineEnding::LF).unwrap().to_string());
    }
    testing::open(json!({"host": "192.0.2.7"}), Some(secret))
}

const AWAKE: &str = "  mWakefulness=Awake\nDisplay Power: state=ON\n  mCurrentFocus=Window{41a u0 com.netflix.ninja/com.netflix.ninja.MainActivity}\n  mFocusedApp=ActivityRecord{9f u0 com.netflix.ninja/.MainActivity t12}\n      package=com.spotify.tv.android\n      state=PlaybackState {state=2, position=0}\n      package=com.netflix.ninja\n      state=PlaybackState {state=3, position=120, buffered position=0}\n";
const TOKEN: [u8; 20] = [7; 20];

/// An ADB of a TV: `known` when it already allows the key, `accepts` when its user says yes to the
/// question. Gives the shell commands it ran and how many times it asked.
fn adb_tv(known: bool, accepts: bool, screen: &'static str) -> (Rc<RefCell<Vec<String>>>, Rc<Cell<u32>>) {
    let (ran, asked) = (Rc::new(RefCell::new(vec![])), Rc::new(Cell::new(0)));
    let (log, count) = (Rc::clone(&ran), Rc::clone(&asked));
    testing::answer_sent(move |_, sent| {
        let m = adb::take(&mut sent.to_vec()).unwrap().unwrap();
        let hello = || adb::message(adb::CNXN, 0x0100_0000, 4096, b"device::ro.product.model=AFTKA;\0");
        let token = || adb::message(adb::AUTH, adb::TOKEN, 0, &TOKEN);
        match (m.command, m.arg0) {
            (adb::CNXN, _) => vec![token()],
            (adb::AUTH, adb::SIGNATURE) => vec![if known { hello() } else { token() }],
            (adb::AUTH, _) => {
                count.set(count.get() + 1);
                if accepts {
                    vec![hello()]
                } else {
                    vec![]
                }
            }
            (adb::OPEN, id) => {
                let command = String::from_utf8_lossy(&m.data).trim_start_matches("shell:").trim_end_matches('\0').to_string();
                let output = match command.as_str() {
                    adb::STATE => screen,
                    ABOUT => "AFTKA\nFire OS 8.1.5.1\n    link/ether aa:bb:cc:dd:ee:ff brd ff:ff:ff:ff:ff:ff\n",
                    _ => "",
                };
                log.borrow_mut().push(command);
                let mut all = adb::message(adb::OKAY, 40, id, &[]);
                // The output in two messages, and those cut anywhere, as TCP does.
                let (a, b) = output.as_bytes().split_at(output.len() / 2);
                all.extend(adb::message(adb::WRTE, 40, id, a));
                all.extend(adb::message(adb::WRTE, 40, id, b));
                all.extend(adb::message(adb::CLSE, 40, id, &[]));
                let cut = all.len() / 3;
                vec![all[..cut].to_vec(), all[cut..].to_vec()]
            }
            _ => vec![],
        }
    });
    (ran, asked)
}

fn installed() -> Value {
    json!([
        {"appId": "com.netflix.ninja", "name": "Netflix", "isInstalled": true, "isShortcutApp": false},
        {"appId": "com.amazon.firetv.youtube", "name": "YouTube"},
        {"appId": "com.example.tile", "name": "A tile", "isShortcutApp": true},
        {"appId": "com.example.gone", "name": "Gone", "isInstalled": false},
        {"appId": "x/../../pin", "name": "Not a package"},
    ])
}

fn posts() -> Vec<String> {
    testing::requests().into_iter().filter(|r| r.starts_with("POST")).map(|r| r.replace("https://192.0.2.7:8080/v1/", "")).collect()
}

#[test]
fn the_code_of_the_tv_gives_its_token() {
    testing::reset();
    testing::respond("POST", "/pin/display", |headers, body| {
        assert!(headers.contains(&("x-api-key", API_KEY)));
        assert_eq!(serde(body)["friendlyName"], "Breezone");
        answer(200, r#"{"description":"OK"}"#)
    });
    testing::respond("POST", "/pin/verify", |_, body| answer(200, if serde(body)["pin"] == "0412" { r#"{"description":"tok"}"# } else { r#"{"description":""}"# }));
    let input = |code: &str| json!({"host": "192.0.2.7", "lang": "en", "code": code});
    assert!(matches!(FireTv::pair("start", input("")), Ok(Paired::Next)));
    let Err(Error::Invalid(wrong)) = FireTv::pair("finish", input("1111")) else { panic!("a wrong code is refused") };
    assert_eq!(wrong, "This is not the code the TV shows.");
    let Ok(Paired::Done(source)) = FireTv::pair("finish", input("04 12")) else { panic!("the right code pairs") };
    let secret = serde(source.secret.as_bytes());
    assert_eq!(secret["token"], "tok");
    assert!(secret["key"].is_string());
    assert!(!source.config.contains("tok"), "the token is a secret");
}

fn serde(body: &[u8]) -> Value {
    breezone_module_sdk::serde_json::from_slice(body).unwrap()
}

fn answer(status: u16, body: &str) -> host::Answer {
    host::Answer { status, headers: vec![], body: body.as_bytes().to_vec() }
}

#[test]
fn without_adb_the_service_tells_the_power_and_the_apps() {
    testing::reset();
    testing::answer_json("GET", "/FireTV/status", &json!({"osVersion": "1"}));
    testing::answer_json("GET", "/FireTV/appsV2", &installed());
    let tv = open(false);
    let s = testing::check(&tv, MANIFEST).remove("tv").unwrap();
    assert_eq!(s["on"], true);
    assert_eq!(s["apps"], json!(["Netflix", "Prime Video", "YouTube"]));
    assert!(!s.contains_key("app") && !s.contains_key("playing"), "not known: not told");
    assert!(testing::subscribed().is_empty(), "no key: ADB is left alone");
}

#[test]
fn a_silent_tv_is_off_and_one_that_forgot_breezone_says_so() {
    testing::reset();
    let tv = open(false);
    assert_eq!(tv.read().unwrap()[0].1["on"], false);
    testing::answer("GET", "/FireTV/status", 403, "");
    assert!(matches!(tv.read(), Err(Error::Invalid(m)) if m == FORGOTTEN));
}

#[test]
fn keys_and_apps_go_through_the_service() {
    testing::reset();
    testing::answer("POST", ":8080/v1/", 200, "");
    testing::answer_json("GET", "/FireTV/appsV2", &installed());
    let tv = open(false);
    let act = |action: &str, p: Value| tv.act("tv", "media.tv", action, &params(p));
    act("key", json!({"key": "ok"})).unwrap();
    act("key", json!({"key": "play_pause"})).unwrap();
    act("launch_app", json!({"app": "youtube"})).unwrap();
    act("launch_app", json!({"app": "Prime Video"})).unwrap();
    act("set", json!({"on": false})).unwrap();
    act("set", json!({"on": true})).unwrap();
    assert_eq!(
        posts(),
        [
            "POST FireTV?action=select",
            "POST media?action=play",
            "POST FireTV/app/com.amazon.firetv.youtube",
            "POST FireTV/app/com.amazon.avod",
            "POST FireTV?action=sleep",
            "POST FireTV?action=home"
        ]
    );
    assert!(matches!(act("key", json!({"key": "volume_up"})), Err(Error::Unsupported(m)) if m == NEEDS_ADB));
    assert!(matches!(act("set", json!({"volume": 20})), Err(Error::Unsupported(m)) if m == NO_LEVEL));
    assert!(matches!(act("launch_app", json!({"app": "Gone"})), Err(Error::Invalid(m)) if m == NOT_INSTALLED));
}

#[test]
fn the_service_is_started_when_it_sleeps() {
    testing::reset();
    // Starting it is what makes it answer.
    testing::respond("POST", ":8009/apps/FireTVRemote", |_, _| {
        testing_later();
        answer(201, "")
    });
    let tv = open(false);
    tv.act("tv", "media.tv", "key", &params(json!({"key": "home"}))).unwrap();
    assert_eq!(posts(), ["POST FireTV?action=home", "POST http://192.0.2.7:8009/apps/FireTVRemote", "POST FireTV?action=home"]);
}

fn testing_later() {
    testing::answer("POST", ":8080/v1/", 200, "");
}

#[test]
fn a_tv_that_never_answers_ends_the_command() {
    testing::reset();
    let tv = open(false);
    assert!(matches!(tv.act("tv", "media.tv", "set", &params(json!({"on": true}))), Err(Error::Unreachable(m)) if m == SILENT));
}

#[test]
fn adb_tells_what_is_on_the_screen_and_takes_the_volume() {
    testing::reset();
    testing::answer_json("GET", "/FireTV/appsV2", &installed());
    let (ran, asked) = adb_tv(true, false, AWAKE);
    let tv = open(true);
    let s = testing::check(&tv, MANIFEST).remove("tv").unwrap();
    assert_eq!((&s["on"], &s["app"], &s["playing"], &s["model"]), (&json!(true), &json!("Netflix"), &json!(true), &json!("AFTKA")));
    let d = tv.describe().unwrap();
    assert_eq!((d.model.as_str(), d.firmware.as_deref()), ("Fire TV (AFTKA)", Some("Fire OS 8.1.5.1")));
    tv.act("tv", "media.tv", "key", &params(json!({"key": "volume_up"}))).unwrap();
    tv.act("tv", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(ran.borrow().iter().rev().take(2).collect::<Vec<_>>(), ["input keyevent 223", "input keyevent 24"]);
    assert_eq!(asked.get(), 0, "a TV that knows the key is asked nothing");
    assert_eq!(testing::subscribed(), ["tcp://192.0.2.7:5555"], "one connection for all");
    assert!(posts().is_empty());
}

#[test]
fn the_tv_is_asked_once_to_allow_adb() {
    testing::reset();
    testing::set_now(1_000);
    testing::answer_json("GET", "/FireTV/status", &json!({"osVersion": "1"}));
    let (_, asked) = adb_tv(false, false, AWAKE);
    let tv = open(true);
    // The service answers while the question is on the screen.
    assert_eq!(tv.read().unwrap()[0].1["on"], true);
    assert_eq!(asked.get(), 1);
    for t in [1_010, 1_200, 1_240, 1_300, 2_000] {
        testing::set_now(t);
        tv.read().unwrap();
    }
    assert_eq!(asked.get(), 1, "never twice");
    assert!(testing::subscribed().len() > 1, "the key may have been allowed since: tried again, in silence");
}

#[test]
fn a_yes_on_the_tv_opens_adb() {
    testing::reset();
    testing::answer_json("GET", "/FireTV/status", &json!({"osVersion": "1"}));
    let (ran, _) = adb_tv(false, true, AWAKE);
    let tv = open(true);
    tv.read().unwrap();
    assert!(ran.borrow().is_empty());
    let yes = host::receive(1, 100).unwrap();
    tv.on_message(1, &yes).unwrap();
    assert_eq!(testing::changed_count(), 1);
    assert_eq!(tv.read().unwrap()[0].1["playing"], true);
}

#[test]
fn the_screen_is_read_on_each_generation() {
    let read = |o: &str| adb::screen(o);
    assert_eq!(read(AWAKE), Some(Screen { on: true, package: Some("com.netflix.ninja".into()), playing: Some(true) }));
    // Asleep, what was on the screen no longer counts.
    assert_eq!(read(&AWAKE.replace("state=ON", "state=OFF")), Some(Screen::default()));
    // Android 12 names the state; a window without an app falls back on the app in front.
    let recent = "mWakefulness=Awake\nmCurrentFocus=null\nmFocusedApp=ActivityRecord{9f u0 com.disney.disneyplus/com.Main t3}\npackage=com.disney.disneyplus\nstate=PlaybackState {state=PAUSED(2), position=3}";
    assert_eq!(read(recent), Some(Screen { on: true, package: Some("com.disney.disneyplus".into()), playing: Some(false) }));
    let fire_os_5 = "mWakefulness=Awake\nmFocusedApp=AppWindowToken{1c token=Token{2d ActivityRecord{3e u0 com.amazon.tv.launcher/.ui.HomeActivity_vNext t2}}}";
    assert_eq!(read(fire_os_5).unwrap().package.as_deref(), Some("com.amazon.tv.launcher"));
    assert_eq!(read(""), None, "nothing said of the power");
    assert!(adb::take(&mut b"HTTP/1.1 400 Bad Request\r\n\r\n".to_vec()).is_err());
}

#[test]
fn the_key_is_told_and_proved_as_android_expects() {
    let key = test_key();
    let signature = adb::sign(&key, &TOKEN).unwrap();
    let sha1 = Pkcs1v15Sign { hash_len: Some(20), prefix: [0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04, 0x14].into() };
    key.to_public_key().verify(sha1, &TOKEN, &signature).unwrap();
    let told = String::from_utf8(adb::public_key(&key, "breezone")).unwrap();
    // As `adb pubkey` writes this key.
    assert!(told.starts_with(ADB_PUBKEY), "{told}");
    assert!(told.ends_with(" breezone\0"));
    assert_eq!(key.size(), 256);
}

const ADB_PUBKEY: &str = "QAAAAC0BDMBbCRVz+5xueB6d2Fp+VuZx+5iJvZutp/q2lPCPX4bXZSlcXplUu+nnKggp/zbUmf2AcISK19/AFyqrZZN0wG8ZL6SYlgaO4x7I9rR6h5kKQltEebn6myqcS4yiXTes3UxUrQBSnyn9uYI2xFDRlXfaHfkgoQsxVzWhv+LmSrQGevwcUf3lAtEGor9RBS5XrNfL+YG4pzW0KcHiVgvVZ+eWXCITw/S1ZDTf4Kz3OQ2wEmVqI/MoMRvqfYx1kctXSNkdhKWS9GElSr3NwhpaSuQfmvpXYFur7WNa7qDPJegsrmdZwGMVdYGqkyu8F9YuJO2M8sgpL6kCMyP04+FwJ7yz3+Clji4qHbA+8Ut/SII27Mhy/bA871uHJxrhruYCY75bLyqNcsU90UirrtUqWmS0ZaDDYv937iCo/6KgpWjfqWcUNuYjTCmrE04uCoCiv6J+bMSPNhq6QbrKtKR9+X7bVhXILeqDUjtR+dgLAlKReykwdIA7zoHbqbJdGtEO225ZrRUJiWGg8VUfl/iYxngUsZbniPDwi8NjlpTr5aUIzuB3fWbF3zH9fc0+Y6uyAN0XrQtmMM4wHoGWKkUV1u6zsvrH/OeafSLG7RQs5DA0iKDzJaUsnIYsJAw3zSw8VrEU8+M46AEtQ+T8X2smSCKTRcENiO/GazbL3/I1BnsdhAEAAQA=";

#[test]
fn a_fire_tv_is_told_from_a_google_cast() {
    testing::reset();
    assert!(FireTv::identify("192.0.2.8", None).is_none());
    testing::answer("GET", "192.0.2.9:8009", 404, "");
    assert!(FireTv::identify("192.0.2.9", None).is_none());
    testing::answer("GET", "192.0.2.7:8009/apps/FireTVRemote", 200, "<service><name>FireTVRemote</name></service>");
    assert_eq!(FireTv::identify("192.0.2.7", None).unwrap().model, "Fire TV");
    assert!(testing::requests().iter().all(|r| r.starts_with("GET")), "looked at, not started");
}

#[test]
fn the_card_that_has_the_address_is_the_one_woken_up() {
    let output = "AFTKA\nFire OS 8.1\n    link/ether 76:81:9d:86:20:9f brd ff:ff:ff:ff:ff:ff\n    link/ether 52:54:00:12:34:56 brd ff:ff:ff:ff:ff:ff\n    inet 10.0.0.2/24 brd 10.0.0.255 scope global eth0\n    link/ether 02:16:32:00:00:00 brd ff:ff:ff:ff:ff:ff\n    inet 192.0.2.7/24 brd 192.0.2.255 scope global wlan0\n";
    assert_eq!(about(output, "192.0.2.7").mac.as_deref(), Some("02:16:32:00:00:00"));
    assert_eq!(about(output, "firetv.lan").mac.as_deref(), Some("52:54:00:12:34:56"));
    let bare = about("AFTKA\n\n", "192.0.2.7");
    assert_eq!((bare.model.as_deref(), bare.system, bare.mac), (Some("AFTKA"), None, None));
}

#[test]
fn a_tv_in_deep_standby_is_already_off() {
    testing::reset();
    let tv = open(false);
    tv.act("tv", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(testing::waited_ms(), 0, "neither waited for nor woken up");
    // The service alone sleeps: the screen may be on.
    testing::respond("POST", ":8009/apps/FireTVRemote", |_, _| {
        testing_later();
        answer(201, "")
    });
    tv.act("tv", "media.tv", "set", &params(json!({"on": false}))).unwrap();
    assert_eq!(posts().last().unwrap(), "POST FireTV?action=sleep");
}

#[test]
fn an_app_opens_on_a_tv_asleep_whose_apps_are_not_known_yet() {
    testing::reset();
    let tv = open(false);
    let launch = || tv.act("tv", "media.tv", "launch_app", &params(json!({"app": "Netflix"})));
    assert!(matches!(launch(), Err(Error::Unreachable(m)) if m == SILENT), "not « not installed »");
    testing::respond("POST", ":8009/apps/FireTVRemote", |_, _| {
        testing_later();
        testing::answer_json("GET", "/FireTV/appsV2", &installed());
        answer(201, "")
    });
    launch().unwrap();
    assert_eq!(posts().last().unwrap(), "POST FireTV/app/com.netflix.ninja");
}
