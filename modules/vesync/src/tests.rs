#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

/// The account, on the American server: its token, and what its devices were told.
struct Fake {
    token: RefCell<String>,
    told: RefCell<Vec<String>>,
    logins: RefCell<u32>,
}

fn device(kind: &str, name: &str) -> Value {
    json!({"cid": format!("cid-{name}"), "uuid": format!("uuid-{name}"), "configModule": "m", "deviceType": kind, "deviceName": name, "connectionStatus": "online"})
}

fn answer(v: Value) -> host::Answer {
    host::Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
}

fn status(kind: &str) -> Value {
    match kind {
        "Core300S" => json!({"enabled": true, "mode": "manual", "level": 2, "air_quality_value": 7, "filter_life": 81, "child_lock": false, "configuration": {"display": true}}),
        "LAP-V201S-WEU" => {
            json!({"powerSwitch": 1, "workMode": "pet", "manualSpeedLevel": 1, "fanSpeedLevel": 4, "PM25": 12, "filterLifePercent": 50, "childLockSwitch": 1, "screenSwitch": 0})
        }
        "Classic300S" => json!({"enabled": false, "mode": "auto", "humidity": 41, "mist_virtual_level": 3, "water_lacks": true, "configuration": {"auto_target_humidity": 0}}),
        "LUH-A603S-WUS" => json!({"powerSwitch": 1, "workMode": "humidity", "humidity": 44, "targetHumidity": 50, "virtualLevel": 9, "waterLacksState": 0}),
        "LTF-F422S-WUS" => json!({"powerSwitch": 1, "workMode": "advancedSleep", "manualSpeedLevel": 1, "fanSpeedLevel": 6, "oscillationSwitch": 1}),
        "ESW10-EU" => json!({"enabled": true}),
        k => panic!("{k}"),
    }
}

fn cloud(devices: Vec<Value>) -> Rc<Fake> {
    testing::reset();
    testing::set_now(1_000);
    let hash = "5ebe2294ecd0e0f08eab7690d2a6ee69"; // MD5 of « secret »
    testing::account("vesync", &json!({"email": "emma@example.com", "password": "secret"}));
    let me = Rc::new(Fake { token: RefCell::new("t1".into()), told: RefCell::default(), logins: RefCell::default() });
    testing::respond("POST", "smartapi.vesync.eu/globalPlatform/api/accountAuth", move |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        if v["password"] != hash {
            return answer(json!({"code": -11_201_022, "msg": "password incorrect"}));
        }
        answer(json!({"code": 0, "result": {"authorizeCode": "code-1"}}))
    });
    testing::respond("POST", "smartapi.vesync.eu/user/api/accountManage", |_, _| {
        answer(json!({"code": -11_260_022, "msg": "cross region", "result": {"bizToken": "biz", "countryCode": "US", "currentRegion": "US"}}))
    });
    let f = Rc::clone(&me);
    testing::respond("POST", "smartapi.vesync.com/user/api/accountManage", move |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        assert_eq!((&v["bizToken"], &v["regionChange"], &v["authorizeCode"], &v["userCountryCode"]), (&json!("biz"), &json!("lastRegion"), &json!("code-1"), &json!("US")));
        *f.logins.borrow_mut() += 1;
        answer(json!({"code": 0, "result": {"token": *f.token.borrow(), "accountID": "42", "countryCode": "US"}}))
    });
    let f = Rc::clone(&me);
    testing::respond("POST", "smartapi.vesync.com/cloud/", move |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        if v["token"] != *f.token.borrow() || v["accountID"] != "42" {
            return answer(json!({"code": -11_001_022, "msg": "token expired"}));
        }
        let of = devices.iter().find(|d| d["cid"] == v["cid"]);
        let kind = of.and_then(|d| d["deviceType"].as_str()).unwrap_or_default();
        match v["method"].as_str().unwrap() {
            "devices" => answer(json!({"code": 0, "result": {"total": devices.len(), "list": devices}})),
            "deviceDetail" if kind == "ESW01-EU" => {
                answer(json!({"code": 0, "result": {"deviceStatus": "on", "power": "12.34", "voltage": "231.5", "connectionStatus": "online"}}))
            }
            "bypassV2" if v["payload"]["method"].as_str().unwrap().starts_with("get") => {
                if v["cid"] == "cid-loin" {
                    return answer(json!({"code": -11_300_030, "msg": "device offline"}));
                }
                answer(json!({"code": 0, "result": {"code": 0, "result": status(kind)}}))
            }
            m => {
                let what = if m == "bypassV2" { format!("{} {}", v["payload"]["method"].as_str().unwrap(), v["payload"]["data"]) } else { format!("{m} {}", v["status"]) };
                f.told.borrow_mut().push(what);
                answer(json!({"code": 0, "result": {"code": 0}}))
            }
        }
    });
    me
}

fn open() -> VeSync {
    testing::open(json!({}), None)
}

fn params(v: Value) -> State {
    v.as_object().cloned().unwrap()
}

#[test]
fn what_each_product_says() {
    cloud(vec![
        device("Core300S", "a"),
        device("LAP-V201S-WEU", "b"),
        device("Classic300S", "c"),
        device("LUH-A603S-WUS", "d"),
        device("LTF-F422S-WUS", "e"),
        device("ESW01-EU", "f"),
        device("ESW10-EU", "g"),
        device("Core300S", "loin"),
        device("CS158-AF", "friteuse"),
    ]);
    let v = open();
    let s = testing::check(&v, MANIFEST);
    assert_eq!((&s["cid-a"]["speed"], &s["cid-a"]["preset"], &s["cid-a/pm25"]["value"], &s["cid-a/display"]["on"]), (&json!(67), &json!("Manuel"), &json!(7), &json!(true)));
    assert_eq!((&s["cid-b"]["speed"], &s["cid-b"]["preset"], &s["cid-b/lock"]["on"], &s["cid-b/filter"]["value"]), (&json!(100), &json!("Animaux"), &json!(true), &json!(50)));
    assert_eq!((&s["cid-c"]["on"], &s["cid-c/humidity"]["humidity"], &s["cid-c/water"]["text"]), (&json!(false), &json!(41), &json!("À remplir")));
    assert!(!s.contains_key("cid-c/target"), "never set");
    assert_eq!((&s["cid-d/target"]["value"], &s["cid-d/mode"]["value"], &s["cid-d/mist"]["value"]), (&json!(50), &json!("Auto"), &json!(9)));
    assert_eq!((&s["cid-e"]["speed"], &s["cid-e"]["preset"], &s["cid-e"]["oscillating"]), (&json!(50), &json!("Nuit"), &json!(true)));
    assert_eq!((&s["cid-f"]["power"], &s["cid-f"]["voltage"], &s["cid-g"]["on"]), (&json!(12.34), &json!(231.5), &json!(true)));
    assert!(!s.contains_key("cid-loin"), "unplugged: unavailable, the others are read");
    assert!(!s.keys().any(|k| k.contains("friteuse")));
}

#[test]
fn the_orders_of_each_generation() {
    let f = cloud(vec![
        device("Core300S", "a"),
        device("LAP-V201S-WEU", "b"),
        device("Classic300S", "c"),
        device("LUH-M101S-WUS", "d"),
        device("LTF-F422S-WUS", "e"),
        device("ESW01-EU", "f"),
    ]);
    let v = open();
    for (r, t, p) in [
        ("cid-a", "fan", json!({"on": true, "speed": 100})),
        ("cid-a", "fan", json!({"preset": "Nuit"})),
        ("cid-b", "fan", json!({"speed": 30})),
        ("cid-b", "fan", json!({"on": false})),
        ("cid-b/lock", "generic.switch", json!({"on": true})),
        ("cid-c/target", "generic.number", json!({"value": 95})),
        ("cid-c/mode", "generic.select", json!({"value": "Nuit"})),
        ("cid-d/mist", "generic.number", json!({"value": 4})),
        ("cid-e", "fan", json!({"preset": "Turbo", "oscillating": false})),
        ("cid-f", "switch.relay", json!({"on": false})),
    ] {
        v.act(r, t, "set", &params(p)).unwrap();
    }
    assert_eq!(
        *f.told.borrow(),
        [
            r#"setSwitch {"enabled":true,"id":0}"#,
            r#"setLevel {"id":0,"level":3,"type":"wind"}"#,
            r#"setPurifierMode {"mode":"sleep"}"#,
            r#"setLevel {"levelIdx":0,"levelType":"wind","manualSpeedLevel":2}"#,
            r#"setSwitch {"powerSwitch":0,"switchIdx":0}"#,
            r#"setChildLock {"childLockSwitch":1}"#,
            r#"setTargetHumidity {"target_humidity":80}"#,
            r#"setHumidityMode {"mode":"sleep"}"#,
            r#"virtualLevel {"levelIdx":0,"levelType":"mist","virtualLevel":4}"#,
            r#"setTowerFanMode {"workMode":"turbo"}"#,
            r#"setOscillationSwitch {"oscillationSwitch":0}"#,
            r#"deviceStatus "off""#,
        ]
    );
    assert!(v.act("cid-a", "fan", "set", &params(json!({"preset": "Turbo"}))).is_err());
}

#[test]
fn one_session_kept_until_it_ends() {
    let f = cloud(vec![device("ESW10-EU", "g")]);
    open().read().unwrap();
    // A restart.
    open().read().unwrap();
    assert_eq!(*f.logins.borrow(), 1);
    *f.token.borrow_mut() = "t2".into();
    assert_eq!(open().read().unwrap().len(), 1);
    assert_eq!(*f.logins.borrow(), 2);
}

#[test]
fn the_account_is_checked_and_its_password_kept_as_a_hash() {
    cloud(vec![device("ESW10-EU", "g"), device("CS158-AF", "friteuse")]);
    Account::check().unwrap();
    let kept = host::account("vesync").unwrap();
    assert_eq!(kept["password"], "md5:5ebe2294ecd0e0f08eab7690d2a6ee69");
    assert_eq!(kept["shown"], json!({"devices": ["g"], "not_handled": ["friteuse"]}));
    assert_eq!(open().read().unwrap().len(), 1);
}

#[test]
fn a_password_refused_is_not_tried_at_each_reading() {
    cloud(vec![]);
    testing::account("vesync", &json!({"email": "emma@example.com", "password": "wrong"}));
    let v = open();
    for _ in 0..3 {
        assert!(matches!(v.read(), Err(Error::Invalid(m)) if m.contains("password refused")));
    }
    assert_eq!(testing::requests().len(), 1);
}

/// Another account: its session and its devices are its own.
#[test]
fn nothing_of_another_installation_shows() {
    cloud(vec![device("ESW10-EU", "g")]);
    let v = open();
    v.read().unwrap();
    assert!(v.act("cid-autre", "switch.relay", "set", &params(json!({"on": true}))).is_err());
    let d = v.diagnostic().unwrap().to_string();
    assert!(!d.contains("emma") && !d.contains("t1") && !d.contains("cid-"), "{d}");
    // The session of the former account does not serve the new one.
    let mut a = host::account("vesync").unwrap();
    a["email"] = json!("paul@example.com");
    testing::account("vesync", &a);
    let before = testing::requests().len();
    v.read().unwrap();
    assert!(testing::requests()[before..].iter().any(|r| r.contains("accountAuth")));
}
