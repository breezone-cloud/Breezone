use super::*;
use breezone_module_sdk::testing;
use modbus::bench::field;

const MANIFEST: &str = include_str!("../manifest.json");

fn url(path: &str) -> String {
    format!("{HOST}{path}")
}

fn ok(result: &Value) -> Value {
    json!({"errno": 0, "msg": "success", "result": result})
}

fn values(serial: &str, all: &[(&str, f64)]) -> Value {
    json!({"deviceSN": serial, "time": "2026-12-27 12:00:00 CET+0100", "datas": all.iter().map(|(k, v)| json!({"variable": k, "value": v, "unit": "kW"})).collect::<Vec<_>>()})
}

fn start(serials: &[&str]) -> FoxEss {
    testing::reset();
    testing::set_now(1_766_800_000);
    let list: Vec<Value> = serials.iter().map(|s| json!({"deviceSN": s, "deviceType": "H3-10.0-E", "hasBattery": true, "status": 1})).collect();
    testing::answer_json("POST", &url("/op/v0/device/list"), &ok(&json!({"data": list, "total": serials.len()})));
    let live: Vec<Value> = serials
        .iter()
        .map(|s| {
            values(
                s,
                &[
                    ("pvPower", 4.2),
                    ("pv1Volt", 410.0),
                    ("pv1Current", 5.1),
                    ("pv1Power", 2.1),
                    ("pv2Volt", 400.0),
                    ("pv2Current", 5.2),
                    ("pv2Power", 2.1),
                    ("pv3Volt", 0.0),
                    ("feedinPower", 0.7),
                    ("gridConsumptionPower", 0.0),
                    ("batChargePower", 1.5),
                    ("batDischargePower", 0.0),
                    ("SoC", 62.0),
                    ("invTemperation", 38.2),
                    ("RVolt", 233.4),
                    ("RFreq", 50.02),
                ],
            )
        })
        .collect();
    testing::answer_json("POST", &url("/op/v1/device/real/query"), &ok(&json!(live)));
    for s in serials {
        testing::answer_json("GET", &url(&format!("/op/v0/device/generation?sn={s}")), &ok(&json!({"today": 12.3, "month": 300.0, "cumulative": 4567.8})));
        testing::answer_json("GET", &url(&format!("/op/v0/device/battery/soc/get?sn={s}")), &ok(&json!({"minSoc": 15, "minSocOnGrid": 20})));
    }
    testing::open(json!({}), Some(json!({"api_key": "0123-abcd"})))
}

#[test]
fn an_inverter_and_its_battery() {
    let me = start(&["66BH300000001"]);
    let about = me.describe().unwrap();
    assert_eq!((about.model.as_str(), about.identity.as_deref()), ("FoxESS H3-10.0-E", Some("66BH300000001")));
    let s = testing::check(&me, MANIFEST);
    let v = |r: &str, k: &str| field(&s, r, k).clone();
    assert_eq!(
        (v("inverter", "power"), v("inverter", "energy_today"), v("inverter", "energy_total"), v("inverter", "panels")),
        (json!(4200.0), json!(12.3), json!(4567.8), json!(2))
    );
    assert_eq!((v("meter", "power"), v("battery", "power"), v("battery", "soc"), v("battery/reserve", "value")), (json!(-700.0), json!(1500.0), json!(62), json!(20.0)));

    // The list, the energies and the settings are not asked at each read.
    let before = testing::requests().len();
    me.read().unwrap();
    assert_eq!(testing::requests().len() - before, 1);

    testing::respond("POST", &url("/op/v0/device/battery/soc/set"), |_, body| {
        let v: Value = serde_json_from(body);
        assert_eq!(v, json!({"sn": "66BH300000001", "minSoc": 12.0, "minSocOnGrid": 12.0}));
        host::Answer { status: 200, body: br#"{"errno":0,"result":null}"#.to_vec(), headers: vec![] }
    });
    me.act("battery/reserve", "generic.number", "set", json!({"value": 12}).as_object().unwrap()).unwrap();
    assert_eq!(field(&me.read().unwrap().into_iter().collect(), "battery/reserve", "value"), &json!(12.0));
}

fn serde_json_from(body: &[u8]) -> Value {
    host::Answer { status: 200, body: body.to_vec(), headers: vec![] }.json().unwrap()
}

#[test]
fn two_inverters() {
    let me = start(&["66BH300000001", "66BH300000002"]);
    let s = testing::check(&me, MANIFEST);
    assert_eq!((field(&s, "inverter:66BH300000002", "power"), field(&s, "pv:66BH300000002:1", "inverter")), (&json!(4200.0), &json!("inverter:66BH300000002")));
    assert!(s.contains_key("battery:66BH300000001/reserve"));
}

#[test]
fn requests_are_signed_and_a_refused_key_rests() {
    // The digest of the text with backslashes, not of line ends.
    assert_eq!(signature("/op/v0/device/list", "key", 1000), "60f499081cdba9c63f71a41d2c687608");
    let me = start(&["66BH300000001"]);
    testing::answer_json("POST", &url("/op/v0/device/list"), &json!({"errno": 41809, "msg": "illegal signature"}));
    assert!(matches!(me.read(), Err(Error::Invalid(m)) if m == REFUSED));
    let before = testing::requests().len();
    assert!(me.read().is_err());
    assert_eq!(testing::requests().len(), before, "not asked again at once");
    testing::set_now(1_766_800_000 + REFUSED_S);
    assert!(me.read().is_err());
    assert_eq!(testing::requests().len(), before + 1);
}

#[test]
fn an_error_of_foxess_loses_nothing() {
    let me = start(&["66BH300000001"]);
    let seen = |me: &FoxEss| {
        let s: std::collections::HashMap<String, State> = me.read().unwrap().into_iter().collect();
        (field(&s, "inverter", "energy_today").clone(), field(&s, "inverter", "energy_total").clone(), s.get("battery/reserve").map(|r| r["value"].clone()))
    };
    let whole = (json!(12.3), json!(4567.8), Some(json!(20.0)));
    assert_eq!(seen(&me), whole);

    let (energy, reserve) = (url("/op/v0/device/generation?sn=66BH300000001"), url("/op/v0/device/battery/soc/get?sn=66BH300000001"));
    let busy = json!({"errno": 41203, "msg": "timeout"});
    testing::answer_json("GET", &energy, &busy);
    testing::answer_json("GET", &reserve, &busy);
    testing::set_now(1_766_800_000 + SETTINGS_S);
    assert_eq!(seen(&me), whole);
    let before = testing::requests().len();
    seen(&me);
    assert_eq!(testing::requests().len() - before, 1, "not asked again at each read");

    // The charge kept off the grid is not known: it is not written over.
    let set = || me.act("battery/reserve", "generic.number", "set", json!({"value": 50}).as_object().unwrap());
    assert!(set().is_err());
    assert!(!testing::requests().iter().any(|r| r.contains("soc/set")));

    testing::answer_json("GET", &energy, &ok(&json!({"today": 14.0, "cumulative": 4569.5})));
    testing::answer_json("GET", &reserve, &ok(&json!({"minSoc": 15, "minSocOnGrid": 30})));
    testing::set_now(1_766_800_000 + SETTINGS_S + AGAIN_S);
    assert_eq!(seen(&me), (json!(14.0), json!(4569.5), Some(json!(30.0))));

    testing::answer_json("GET", &energy, &busy);
    testing::set_now(1_766_800_000 + 86_400);
    assert_eq!(seen(&me).0, json!(0.0), "another day");
}
