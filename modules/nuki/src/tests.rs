use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
const AT: &str = "http://192.168.1.90:8080";

/// Answers `path` whatever the seal of the token, new at each request.
fn bridge(list: Value) -> Nuki {
    testing::reset();
    testing::set_now(1_766_430_000);
    let info = json!({"bridgeType": 1, "ids": {"hardwareId": 123_456_789, "serverId": 42}, "versions": {"firmwareVersion": "2.19.0"}});
    testing::answer_json("GET", &format!("{AT}/info"), &info);
    testing::answer_json("GET", &format!("{AT}/list"), &list);
    testing::answer_json("GET", &format!("{AT}/lockAction"), &json!({"success": true, "batteryCritical": false}));
    testing::open(json!({"host": "192.168.1.90"}), Some(json!("abc123")))
}

fn lock(state: i64) -> Value {
    json!({"deviceType": 4, "nukiId": 1, "name": "Entrée", "lastKnownState": {"mode": 2, "state": state, "batteryCritical": false, "batteryChargeState": 84, "doorsensorState": 3}})
}

fn opener(state: i64, mode: i64, rang: &str) -> Value {
    json!({"deviceType": 2, "nukiId": 2, "name": "Interphone", "mode": mode, "lastKnownState": {"mode": mode, "state": state, "ringactionTimestamp": rang, "ringactionState": false}})
}

fn of(n: &Nuki, reference: &str) -> Option<State> {
    n.read().unwrap().into_iter().find(|(r, _)| r == reference).map(|(_, s)| s)
}

fn actions() -> Vec<String> {
    testing::requests().iter().filter(|r| r.contains("/lockAction")).map(|r| r.split("&nukiId=").nth(1).unwrap().to_string()).collect()
}

#[test]
fn dates_as_the_bridge_reads_them() {
    assert_eq!(iso(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso(1_709_210_096), "2024-02-29T12:34:56Z");
    assert_eq!(iso(1_766_430_000), "2025-12-22T19:00:00Z");
}

#[test]
fn the_token_is_sealed_as_the_bridge_opens_it() {
    let q = sealed("abc123", 0, 7, [9; 24]).unwrap();
    let c = q.split("ctoken=").nth(1).unwrap().split('&').next().unwrap();
    let bytes: Vec<u8> = (0..c.len()).step_by(2).map(|i| u8::from_str_radix(&c[i..i + 2], 16).unwrap()).collect();
    let mut k = Key::default();
    k.copy_from_slice(&Sha256::digest(b"abc123"));
    let mut n = Nonce::default();
    n.copy_from_slice(&[9; 24]);
    assert_eq!(XSalsa20Poly1305::new(&k).decrypt(&n, bytes.as_slice()).unwrap(), b"1970-01-01T00:00:00Z,7");
    assert!(!q.contains("abc123"));
}

#[test]
fn a_lock_its_door_and_an_opener() {
    let n = bridge(json!([lock(1), opener(1, 2, "")]));
    let d = n.describe().unwrap();
    assert_eq!(d.identity.as_deref(), Some("nuki-75BCD15"));
    assert_eq!(d.devices.iter().map(|d| d.reference.as_str()).collect::<Vec<_>>(), ["1", "1/door", "2"]);
    let all = testing::check(&n, MANIFEST);
    assert_eq!((&all["1"]["locked"], &all["1"]["status"], &all["1"]["battery"]), (&json!(true), &json!("locked"), &json!(84.0)));
    assert_eq!(all["1/door"]["open"], json!(true));
    assert_eq!((&all["2"]["locked"], &all["2"]["openable"]), (&json!(true), &json!(true)));
}

#[test]
fn a_lock_that_does_not_know_is_never_said_locked() {
    for (code, status) in [(254, Some("jammed")), (0, None), (255, None), (2, Some("unlocking")), (5, Some("open"))] {
        let s = of(&bridge(json!([lock(code)])), "1");
        assert_eq!(s.as_ref().map(|s| s["status"].as_str().unwrap()), status, "state {code}");
        assert!(s.is_none_or(|s| s["locked"] == false), "state {code}");
    }
    assert_eq!(of(&bridge(json!([lock(255)])), "1/door").unwrap()["open"], json!(true), "its door is still told");
}

#[test]
fn orders_with_the_type_of_each_device() {
    let n = bridge(json!([lock(3), opener(1, 3, "")]));
    let set = |r: &str, locked: bool| n.act(r, "lock", "set", json!({"locked": locked}).as_object().unwrap()).unwrap();
    set("1", true);
    set("1", false);
    n.act("1", "lock", "open", &State::new()).unwrap();
    // The continuous mode of an opener is ended along with « ring to open ».
    set("2", true);
    assert_eq!(
        actions(),
        [
            "1&deviceType=4&action=2&noWait=1",
            "1&deviceType=4&action=1&noWait=1",
            "1&deviceType=4&action=3&noWait=1",
            "2&deviceType=2&action=2&noWait=1",
            "2&deviceType=2&action=5&noWait=1"
        ]
    );
    assert!(testing::waited_ms() >= 2_000, "half a second between two requests");
    assert!(n.act("3", "lock", "open", &State::new()).is_err(), "a lock of another bridge");
}

#[test]
fn a_ring_is_told_once_and_an_old_one_never() {
    let n = bridge(json!([opener(1, 2, "2026-12-01T10:00:00+00:00")]));
    n.read().unwrap();
    assert!(testing::presses().is_empty());
    testing::answer_json("GET", &format!("{AT}/list"), &json!([opener(1, 2, "2026-12-22T10:00:00+00:00")]));
    n.read().unwrap();
    n.read().unwrap();
    assert_eq!(testing::presses(), [("2".to_string(), 1, "single".to_string())]);
}

#[test]
fn the_bridge_gives_its_token_once_its_button_is_pressed() {
    bridge(json!([]));
    testing::answer_json("GET", &format!("{AT}/auth"), &json!({"success": false}));
    let input = || json!({"host": "192.168.1.90", "lang": "fr"});
    assert!(matches!(Nuki::pair("link", input()), Ok(Paired::Waiting(_))));
    testing::answer_json("GET", &format!("{AT}/auth"), &json!({"success": true, "token": "k3y"}));
    let Ok(Paired::Done(s)) = Nuki::pair("link", input()) else { panic!("paired") };
    assert_eq!((s.secret.as_str(), s.config.contains("75BCD15")), ("k3y", true));
}
