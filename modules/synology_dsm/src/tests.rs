use super::*;
use breezone_module_sdk::testing;
use std::cell::Cell;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const AT: &str = "https://192.168.1.10:5001/webapi";

fn nas() -> Synology {
    testing::reset();
    testing::set_now(1_000_000);
    let api = |v: i64| json!({"path": "entry.cgi", "minVersion": 1, "maxVersion": v});
    testing::answer_json("GET", &format!("{AT}/query.cgi"), &json!({"success": true, "data": {AUTH: api(7), INFO: api(2), LOAD: api(1), STORAGE: api(1)}}));
    testing::respond("POST", &format!("{AT}/entry.cgi"), |_, body| {
        let body = String::from_utf8_lossy(body);
        assert!(body.contains("version=7&method=login"), "{body}");
        let v =
            if body.contains("account=lecture&passwd=p%26ss%C3%A9") { json!({"success": true, "data": {"sid": "S1"}}) } else { json!({"success": false, "error": {"code": 400}}) };
        host::Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
    });
    let data = |api: &str, v: Value| testing::answer_json("GET", &format!("{AT}/entry.cgi?api={api}&"), &json!({"success": true, "data": v}));
    data(INFO, json!({"model": "DS920+", "serial": "20A0", "temperature": 41, "version_string": "DSM 7.2.1-69057"}));
    data(
        LOAD,
        json!({"cpu": {"user_load": 7, "system_load": 3, "other_load": 1, "15min_load": 60}, "memory": {"real_usage": 38}, "network": [{"device": "total", "rx": 1_250_000, "tx": 2_048}, {"device": "eth0", "rx": 1, "tx": 1}]}),
    );
    data(
        STORAGE,
        json!({"volumes": [{"id": "volume_1", "status": "normal", "size": {"total": "4000000", "used": "1000000"}}], "disks": [{"id": "sata1", "longName": "Drive 1", "temp": 33, "status": "normal"}, {"id": "sata2", "name": "Drive 2", "temp": 35, "status": "crashed"}]}),
    );
    open("p&ssé")
}

fn open(password: &str) -> Synology {
    testing::open(json!({"host": "192.168.1.10", "username": "lecture"}), Some(json!({"password": password})))
}

#[test]
fn what_a_nas_measures() {
    let n = nas();
    let d = n.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref(), d.firmware.as_deref()), ("Synology DS920+", Some("synology-20A0"), Some("DSM 7.2.1-69057")));
    let all = testing::check(&n, MANIFEST);
    assert_eq!((&all["cpu"]["value"], &all["memory"]["value"], &all["network_down"]["value"]), (&json!(11.0), &json!(38.0), &json!(10.0)));
    assert_eq!((&all["volume_1/used"]["value"], &all["volume_1/status"]["text"]), (&json!(25.0), &json!("Normal")));
    assert_eq!((&all["sata1/temperature"]["temperature"], &all["sata2/status"]["text"]), (&json!(33.0), &json!("En panne")));
    assert_eq!(testing::requests().iter().filter(|r| r.starts_with("POST")).count(), 1, "one session for all");
}

#[test]
fn the_disks_are_not_kept_awake() {
    let n = nas();
    let asked = || testing::requests().iter().filter(|r| r.contains(STORAGE) && r.contains("action=load_info")).count();
    n.read().unwrap();
    testing::set_now(1_000_000 + 60);
    n.read().unwrap();
    assert_eq!(asked(), 1);
    testing::set_now(1_000_000 + STORAGE_S);
    n.read().unwrap();
    assert_eq!(asked(), 2);
}

#[test]
fn the_password_is_never_in_an_address() {
    let n = nas();
    n.read().unwrap();
    assert!(testing::requests().iter().all(|r| !r.contains("p%26ss") && !r.contains("passwd")));
    n.close();
    assert!(testing::requests().last().unwrap().contains("method=logout"));
}

#[test]
fn a_session_that_ended_is_opened_again_once() {
    let n = nas();
    let tries = Rc::new(Cell::new(0));
    let seen = Rc::clone(&tries);
    testing::respond("GET", &format!("{AT}/entry.cgi?api={INFO}&"), move |_, _| {
        seen.set(seen.get() + 1);
        let v = if seen.get() == 1 { json!({"success": false, "error": {"code": 119}}) } else { json!({"success": true, "data": {"model": "DS920+"}}) };
        host::Answer { status: 200, headers: vec![], body: v.to_string().into_bytes() }
    });
    n.read().unwrap();
    assert_eq!((tries.get(), testing::requests().iter().filter(|r| r.starts_with("POST")).count()), (2, 2));
}

#[test]
fn a_refused_account_is_left_alone() {
    nas();
    let n = open("wrong");
    assert!(matches!(n.read(), Err(Error::Invalid(_))));
    let asked = testing::requests().len();
    assert!(matches!(n.read(), Err(Error::Invalid(_))));
    assert_eq!(testing::requests().len(), asked);
}

#[test]
fn a_storage_that_does_not_answer_leaves_the_rest() {
    let n = nas();
    testing::answer_json("GET", &format!("{AT}/entry.cgi?api={STORAGE}&"), &json!({"success": false, "error": {"code": 117}}));
    let refs: Vec<String> = n.read().unwrap().into_iter().map(|(r, _)| r).collect();
    assert_eq!(refs, ["cpu", "memory", "network_down", "network_up", "temperature"]);
}
