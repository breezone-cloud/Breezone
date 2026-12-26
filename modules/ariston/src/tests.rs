use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::{cell::RefCell, rc::Rc};

const MANIFEST: &str = include_str!("../manifest.json");

fn bench() -> Rc<RefCell<Vec<(&'static str, Value)>>> {
    testing::reset();
    testing::set_now(1_767_225_600);
    testing::account("ariston", &json!({"email": "someone@example.org", "password": "secret"}));
    testing::respond("POST", "/accounts/login", |_, body| {
        let good = serde_json::from_slice::<Value>(body).unwrap() == json!({"usr": "someone@example.org", "pwd": "secret"});
        host::Answer { status: if good { 200 } else { 401 }, headers: vec![], body: json!({"token": "t1"}).to_string().into_bytes() }
    });
    testing::respond("GET", "/remote/plants", |headers, _| {
        // The first access ended.
        let ok = headers.contains(&("ar.authToken", "t1"));
        host::Answer {
            status: if ok { 200 } else { 405 },
            headers: vec![],
            body: json!([{"gw": "AA11", "name": "Chaudière", "sys": 3}, {"gw": "ZZ", "sys": 9}]).to_string().into_bytes(),
        }
    });
    testing::respond("GET", "/remote/plants/AA11/features", |_, _| host::Answer {
        status: 200,
        headers: vec![],
        body: json!({"zones": [{"num": 1, "name": "Salon"}, {"num": 2, "isHidden": true}]}).to_string().into_bytes(),
    });
    testing::answer_json("GET", "/velis/plants", &json!([{"gw": "BB22", "name": "Ballon", "sys": 4, "wheType": 2}, {"gw": "CC33", "name": "Nuos", "sys": 4, "wheType": 4}]));
    let i = |id: &str, zone: i64, value: Value| json!({"id": id, "zone": zone, "value": value, "min": 10.0, "max": 30.0, "step": 0.5, "options": [0, 1, 2, 3]});
    let mut mode = i("PlantMode", 0, json!(1));
    mode["options"] = json!([0, 1, 5]);
    let mut outside = i("OutsideTemp", 0, json!(100.0));
    outside["max"] = json!(100.0);
    let items = vec![
        mode,
        outside,
        i("IsFlameOn", 0, json!(1)),
        i("HeatingCircuitPressure", 0, json!(1.34)),
        i("DhwTemp", 0, json!(20.0)),
        i("ZoneMeasuredTemp", 1, json!(19.4)),
        i("ZoneComfortTemp", 1, json!(20.5)),
        i("ZoneMode", 1, json!(3)),
        i("ZoneHeatRequest", 1, json!(1)),
    ];
    testing::answer_json("POST", "/remote/dataItems/AA11/get", &json!({"items": items}));
    testing::answer_json("GET", "/velis/sePlantData/BB22", &json!({"on": true, "temp": 48.0, "reqTemp": 53.0, "mode": 1, "heatReq": false, "avShw": 2}));
    testing::answer_json("GET", "/velis/slpPlantData/CC33", &json!({"on": true, "waterTemp": 50.5, "comfortTemp": 55.0, "reducedTemp": 45.0, "opMode": 0}));
    let sent = Rc::new(RefCell::new(vec![]));
    for path in [
        "/dataItems/AA11/set",
        "/sePlantData/BB22/switch",
        "/sePlantData/BB22/mode",
        "/sePlantData/BB22/temperature",
        "/slpPlantData/CC33/temperatures",
        "/slpPlantData/CC33/operativeMode",
    ] {
        let log = Rc::clone(&sent);
        testing::respond("POST", path, move |_, body| {
            log.borrow_mut().push((path.rsplit('/').next().unwrap(), serde_json::from_slice(body).unwrap()));
            host::Answer { status: 200, headers: vec![], body: vec![] }
        });
    }
    sent
}

#[test]
fn boilers_and_water_heaters_are_read() {
    bench();
    let s = testing::check(&testing::open::<Ariston>(json!({}), None), MANIFEST);
    let z = &s["AA11/z1"];
    assert_eq!((&z["mode"], &z["room_temp"], &z["setpoint"], &z["demand"]), (&json!("auto"), &json!(19.4), &json!(20.5), &json!(true)));
    assert_eq!((&s["AA11/mode"]["value"], &s["AA11/flame"]["code"], &s["AA11/pressure"]["value"]), (&json!("Hiver"), &json!("yes"), &json!(1.3)));
    assert!(!s.contains_key("AA11/outdoor") && !s.contains_key("AA11/z2"));
    assert_eq!(
        (&s["BB22/tank"]["temperature"], &s["BB22/water"]["value"], &s["BB22/mode"]["value"], &s["BB22/showers"]["value"]),
        (&json!(48.0), &json!(53.0), &json!("i-Memory"), &json!(2.0))
    );
    assert_eq!(s["CC33/mode"]["value"], "Green");
}

#[test]
fn boilers_and_water_heaters_are_commanded() {
    let sent = bench();
    let d = testing::open::<Ariston>(json!({}), None);
    let act = |r: &str, t: &str, p: Value| d.act(r, t, "set", &p.as_object().unwrap().clone());
    act("AA11/z1", "climate.zone", json!({"mode": "heating", "setpoint": 21.3})).unwrap();
    act("AA11/z1", "climate.zone", json!({"on": false})).unwrap();
    act("AA11/mode", "generic.select", json!({"value": "Arrêt"})).unwrap();
    act("BB22/on", "generic.switch", json!({"on": false})).unwrap();
    act("BB22/mode", "generic.select", json!({"value": "Boost"})).unwrap();
    act("BB22/water", "generic.number", json!({"value": 60})).unwrap();
    act("CC33/water", "generic.number", json!({"value": 58})).unwrap();
    assert!(act("AA11/z1", "climate.zone", json!({"mode": "cooling"})).is_err());
    assert!(act("AA11/mode", "generic.select", json!({"value": "Vacances"})).is_err());
    let sent = sent.borrow();
    let item = |n: usize| sent[n].1["items"][0].clone();
    assert_eq!(item(0), json!({"id": "ZoneMode", "prevValue": 3.0, "value": 2.0, "zone": 1}));
    assert_eq!(item(1), json!({"id": "ZoneComfortTemp", "prevValue": 20.5, "value": 21.5, "zone": 1}));
    assert_eq!((&item(2)["value"], &item(3)["value"]), (&json!(0.0), &json!(5.0)));
    assert_eq!(
        sent[4..],
        [
            ("switch", json!(false)),
            ("mode", json!({"new": 7})),
            ("temperature", json!({"new": 60.0})),
            ("temperatures", json!({"new": {"comfort": 58.0, "reduced": 45.0}, "old": {"comfort": 55.0, "reduced": 45.0}})),
        ]
    );
}

#[test]
fn the_account_is_checked_and_its_access_renewed() {
    bench();
    Account::check().unwrap();
    assert_eq!(host::account("ariston").unwrap()["shown"], json!({"devices": ["Chaudière", "Ballon", "Nuos"]}));
    testing::account("ariston", &json!({"email": "someone@example.org", "password": "secret", "access_token": "old", "expires_at": 9_999_999_999_i64}));
    testing::open::<Ariston>(json!({}), None).read().unwrap();
    testing::account("ariston", &json!({"email": "someone@example.org", "password": "other"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("password")));
    // A refusal is said again without insisting, until the account is checked again.
    let refused = || matches!(testing::open::<Ariston>(json!({}), None).read(), Err(Error::Invalid(e)) if e.contains("password"));
    assert!(refused());
    let asked = testing::requests().len();
    assert!(refused());
    assert_eq!(testing::requests().len(), asked);
    assert!(Account::check().is_err());
    assert!(testing::requests().len() > asked);
}
