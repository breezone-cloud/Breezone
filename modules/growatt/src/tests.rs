use super::*;
use breezone_module_sdk::{testing, Header};

const MANIFEST: &str = include_str!("../manifest.json");

fn login_answer(good: bool) -> host::Answer {
    let body = if good { json!({"back": {"success": true, "user": {"id": 42}, "data": []}}) } else { json!({"back": {"success": false, "msg": "501"}}) };
    host::Answer { status: 200, headers: vec![Header { name: "Set-Cookie".into(), value: "JSESSIONID=s1; Path=/".into() }], body: body.to_string().into_bytes() }
}

fn bench(devices: Value) {
    testing::reset();
    testing::set_now(1_767_225_600);
    testing::account("growatt", &json!({"username": "someone", "password": "secret"}));
    testing::respond("POST", "openapi.growatt.com/newTwoLoginAPI.do", |_, _| login_answer(false));
    testing::respond("POST", "openapi-au.growatt.com/newTwoLoginAPI.do", |_, _| login_answer(false));
    testing::respond("POST", "openapi-us.growatt.com/newTwoLoginAPI.do", |_, body| login_answer(body == format!("userName=someone&password={}", hashed("secret")).as_bytes()));
    testing::respond("GET", "openapi-us.growatt.com/PlantListAPI.do?userId=42", |headers, _| {
        assert!(headers.contains(&("Cookie", "JSESSIONID=s1")));
        host::Answer { status: 200, headers: vec![], body: json!({"back": {"data": [{"plantId": "77", "plantName": "Toit"}], "success": true}}).to_string().into_bytes() }
    });
    testing::answer_json("GET", "op=getAllDeviceListTwo&plantId=77", &json!({"deviceList": devices, "invTodayPpv": "1200", "todayEnergy": "3.4", "totalEnergy": "812.5"}));
}

#[test]
fn a_hybrid_is_read() {
    bench(json!([{"deviceType": "mix", "deviceSn": "MIX1", "deviceAilas": "Hybride"}]));
    testing::answer_json(
        "POST",
        "getSystemStatus_KW",
        &json!({"obj": {"ppv": 2.5, "vPv1": "310", "vPv2": "0", "SOC": "64", "chargePower": "1.2", "pdisCharge1": 0, "pactouser": "0", "pactogrid": "0.8", "lost": "mix.status.normal"}}),
    );
    testing::answer_json("POST", "getEnergyOverview", &json!({"obj": {"epvToday": "9.1", "epvTotal": "4100", "etogridTotal": "900", "etouserTotal": "1500"}}));
    let s = testing::check(&testing::open::<Growatt>(json!({}), None), MANIFEST);
    assert_eq!((&s["MIX1"]["power"], &s["MIX1"]["energy_today"], &s["MIX1"]["panels"]), (&json!(2500.0), &json!(9.1), &json!(1)));
    assert_eq!((&s["MIX1/battery"]["soc"], &s["MIX1/battery"]["status"], &s["MIX1/battery"]["power"]), (&json!(64), &json!("charging"), &json!(1200.0)));
    assert_eq!((&s["MIX1/grid"]["power"], &s["MIX1/grid"]["energy_in"], &s["MIX1/grid"]["energy_out"]), (&json!(-800.0), &json!(1500.0), &json!(900.0)));
}

#[test]
fn other_inverters_are_read() {
    bench(json!([{"deviceType": "tlx", "deviceSn": "TLX1"}, {"deviceType": "inverter", "deviceSn": "INV1"}, {"deviceType": "datalog", "deviceSn": "X"}]));
    testing::answer_json(
        "GET",
        "getTlxDetailData&id=TLX1",
        &json!({"data": {"tlxBean": {"ppv": 640.5, "vpv1": 200, "vpv2": 201, "eacToday": 2.5, "eacTotal": 310, "temp1": 41.2}}}),
    );
    testing::answer_json("GET", "getInverterDetailData&inverterId=INV1", &json!({"data": {"pac": "0", "eToday": "1.0", "lost": true}}));
    let s = testing::check(&testing::open::<Growatt>(json!({}), None), MANIFEST);
    assert_eq!((&s["TLX1"]["power"], &s["TLX1"]["energy_total"], &s["TLX1"]["panels"]), (&json!(641.0), &json!(310.0), &json!(2)));
    assert_eq!(s["INV1"]["power"], 0.0);
    assert_eq!(s.len(), 2);
    // Without a device it knows, the plant shows its totals.
    bench(json!([{"deviceType": "max", "deviceSn": "M1"}]));
    let s = testing::check(&testing::open::<Growatt>(json!({}), None), MANIFEST);
    assert_eq!((&s["plant77"]["power"], &s["plant77"]["energy_today"]), (&json!(1200.0), &json!(3.4)));
}

#[test]
fn the_account_is_checked_and_not_insisted_upon() {
    bench(json!([]));
    Account::check().unwrap();
    let a = host::account("growatt").unwrap();
    assert_eq!((&a["shown"], &a["server"]), (&json!({"devices": ["Toit"]}), &json!("https://openapi-us.growatt.com")));
    // A session that ends at once is not opened again before a while.
    testing::respond("GET", "PlantListAPI.do", |_, _| host::Answer { status: 200, headers: vec![], body: b"<html>".to_vec() });
    let g = testing::open::<Growatt>(json!({}), None);
    assert!(matches!(g.read(), Err(Error::Unreachable(e)) if e.contains("session")));
    testing::account("growatt", &json!({"username": "someone", "password": "other"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("password")));
    // Refused: said again without asking Growatt, until something else is typed or half a day.
    let refused = |g: &Growatt| matches!(g.read(), Err(Error::Invalid(e)) if e.contains("password"));
    let asked = testing::requests().len();
    assert!(refused(&testing::open::<Growatt>(json!({}), None)) && refused(&g));
    assert_eq!(testing::requests().len(), asked);
    testing::set_now(1_767_225_600 + REFUSED_S);
    assert!(refused(&g));
    assert_eq!(testing::requests().len(), asked + 3, "each server once");
    host::account_update(&json!({"password": "secret"})).unwrap();
    let plants = json!({"back": {"data": [{"plantId": "77", "plantName": "Toit"}], "success": true}}).to_string();
    testing::respond("GET", "PlantListAPI.do", move |_, _| host::Answer { status: 200, headers: vec![], body: plants.clone().into_bytes() });
    Account::check().unwrap();
}

#[test]
fn the_password_is_written_as_the_application_does() {
    // md5("a") = 0cc175b9c0f1b6a831c399e269772661
    assert_eq!(hashed("a"), "ccc175b9c0f1b6a831c399e269772661");
}
