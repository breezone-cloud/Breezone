use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn json_answer(status: u16, v: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

/// A bridge that takes the token hashed, or plain.
fn bridge(host_: &str, token: &'static str, plain: bool, locks: Value) {
    let ok = move |headers: &[(&str, &str)]| {
        let given = headers.iter().find(|(k, _)| *k == "api_token").unwrap().1;
        if plain {
            return given == token;
        }
        let (digest, ms) = given.split_at(given.len().min(64));
        Sha256::digest(format!("{token}{ms}")).iter().map(|b| format!("{b:02x}")).collect::<String>() == digest
    };
    let no = || json_answer(401, &Value::Null);
    testing::respond("GET", &format!("http://{host_}/v1.0/bridge"), move |h, _| if ok(h) { json_answer(200, &json!({"serialNumber": "1945", "version": "2.2"})) } else { no() });
    testing::respond("GET", &format!("http://{host_}/v1.0/lock"), move |h, _| if ok(h) { json_answer(200, &locks) } else { no() });
}

fn lock(id: i64, name: &str, state: i64) -> Value {
    json!({"id": id, "name": name, "type": 2, "state": state, "jammed": 0, "isConnected": 1, "batteryLevel": 80, "doorState": 3, "deviceSettings": {"pullSpringEnabled": 1}})
}

fn source(host_: &str, token: &str) -> Tedee {
    testing::open(json!({"host": host_}), Some(json!({"token": token})))
}

#[test]
fn reads_the_locks() {
    testing::reset();
    testing::set_now(1_700_000_000);
    let mut away = lock(3, "Cave", 6);
    away["isConnected"] = json!(0);
    bridge("10.0.8.20", "abc", false, json!([lock(1, "Entrée", 6), away, {"id": 9, "type": 3, "name": "Clavier"}]));
    let t = source("10.0.8.20", "abc");
    assert_eq!(t.describe().unwrap().devices.len(), 4, "the keypad is no lock");
    let s: std::collections::HashMap<_, _> = t.read().unwrap().into_iter().collect();
    assert_eq!(s["lock-1"], json!({"locked": true, "status": "locked", "openable": true, "battery": 80.0}).as_object().unwrap().clone());
    assert_eq!(s["door-1"]["open"], false);
    assert!(!s.contains_key("lock-3"), "out of reach");
}

#[test]
fn a_bridge_with_a_plain_token() {
    testing::reset();
    bridge("10.0.8.21", "abc", true, json!([lock(1, "Entrée", 4)]));
    let t = source("10.0.8.21", "abc");
    let s = testing::check(&t, MANIFEST);
    assert_eq!((s["lock-1"]["locked"].clone(), s["lock-1"]["status"].clone()), (json!(false), json!("unlocking")));
    let before = testing::requests().len();
    t.read().unwrap();
    assert_eq!(testing::requests().len(), before + 1, "the way that worked is kept");
}

#[test]
fn orders() {
    testing::reset();
    bridge("10.0.8.22", "abc", false, json!([lock(1, "Entrée", 6)]));
    for path in ["lock", "unlock?mode=3", "pull"] {
        testing::answer("POST", &format!("http://10.0.8.22/v1.0/lock/1/{path}"), 204, "");
    }
    let t = source("10.0.8.22", "abc");
    let set = |locked: bool| t.act("lock-1", "lock", "set", &State::from_iter([("locked".to_string(), json!(locked))]));
    set(true).unwrap();
    set(false).unwrap();
    t.act("lock-1", "lock", "open", &State::new()).unwrap();
    let sent = format!("{:?}", testing::requests());
    assert!(sent.contains("/lock/1/lock") && sent.contains("/lock/1/unlock?mode=3") && sent.contains("/lock/1/pull"), "{sent}");
    testing::answer("POST", "http://10.0.8.22/v1.0/lock/1/lock", 405, "");
    assert!(matches!(set(true), Err(Error::Unreachable(_))));
}

#[test]
fn each_installation_has_its_own_bridge() {
    testing::reset();
    bridge("10.0.8.23", "abc", false, json!([lock(1, "Entrée", 6)]));
    bridge("10.0.8.24", "xyz", false, json!([lock(1, "Garage", 2)]));
    let name = |t: &Tedee| t.describe().unwrap().devices[0].name.clone();
    assert_eq!((name(&source("10.0.8.23", "abc")), name(&source("10.0.8.24", "xyz"))), ("Entrée".into(), "Garage".into()));
    assert!(matches!(source("10.0.8.24", "abc").read(), Err(Error::Invalid(_))), "the token of another home");
}
