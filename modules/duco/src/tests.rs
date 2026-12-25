use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn w(v: Value) -> Value {
    json!({"Val": v})
}

fn unit(host_: &str, serial: &str, co2: i64) {
    let url = |p: &str| format!("http://{host_}{p}");
    testing::answer_json(
        "GET",
        &url("/info?module=General"),
        &json!({"General": {"Board": {"BoxName": w(json!("SILENT_CONNECT")), "SerialBoardBox": w(json!(serial)), "SwVersion": w(json!("19004.1.0"))}}}),
    );
    testing::answer_json(
        "GET",
        &url("/info/nodes"),
        &json!({"Nodes": [
            {"Node": 1, "General": {"Type": w(json!("BOX")), "Name": w(json!(""))}, "Ventilation": {"State": w(json!("AUTO")), "FlowLvlTgt": w(json!(30))}, "Sensor": {}},
            {"Node": 2, "General": {"Type": w(json!("UCCO2")), "Name": w(json!("Chambre"))}, "Ventilation": {"State": w(json!("CNT2"))}, "Sensor": {"Co2": w(json!(co2)), "Temp": w(json!(19.5)), "Rh": w(json!(0))}}
        ]}),
    );
    testing::answer_json(
        "GET",
        &url("/action/nodes"),
        &json!({"Nodes": [{"Node": 1, "Actions": [{"Action": "SetVentilationState", "ValType": "Enum", "Enum": ["AUTO", "MAN3", "CNT2", "NEW"]}]}, {"Node": 2, "Actions": []}]}),
    );
}

fn source(host_: &str) -> Duco {
    testing::open(json!({"host": host_}), None)
}

#[test]
fn reads_the_unit_and_its_rooms() {
    testing::reset();
    unit("10.0.8.10", "P1", 640);
    let d = source("10.0.8.10");
    let s = testing::check(&d, MANIFEST);
    assert_eq!(s["mode-1"], json!({"value": "Automatique", "options": ["Automatique", "Niveau 2", "Niveau 3, 15 min"]}).as_object().unwrap().clone());
    assert_eq!(s["flow-1"]["value"], 30.0);
    assert_eq!(s["air-2"], json!({"co2": 640.0, "temperature": 19.5}).as_object().unwrap().clone(), "no humidity sensor");
    assert_eq!(s.len(), 3, "a room sensor that accepts nothing has no mode");
    assert_eq!(d.describe().unwrap().identity.as_deref(), Some("duco-P1"));
}

#[test]
fn changes_the_mode() {
    testing::reset();
    unit("10.0.8.11", "P1", 640);
    testing::respond("POST", "http://10.0.8.11/action/nodes/1", |_, body| {
        assert_eq!(body, br#"{"Action":"SetVentilationState","Val":"MAN3"}"#);
        host::Answer { status: 200, headers: vec![], body: br#"{"Code":200,"Result":"SUCCESS"}"#.to_vec() }
    });
    let d = source("10.0.8.11");
    let set = |r: &str, v: &str| d.act(r, "generic.select", "set", &State::from_iter([("value".to_string(), json!(v))]));
    set("mode-1", "Niveau 3, 15 min").unwrap();
    assert!(set("mode-1", "Absence").is_err(), "not accepted by this unit");
    assert!(set("mode-2", "Automatique").is_err());
}

#[test]
fn each_installation_has_its_own_unit() {
    testing::reset();
    unit("10.0.8.12", "P1", 640);
    unit("10.0.8.13", "P2", 910);
    let co2 = |h: &str| testing::check(&source(h), MANIFEST)["air-2"]["co2"].clone();
    assert_eq!((co2("10.0.8.12"), co2("10.0.8.13")), (json!(640.0), json!(910.0)));
    testing::answer("GET", "http://10.0.8.14/info", 404, "");
    assert!(matches!(source("10.0.8.14").describe(), Err(Error::Invalid(_))));
}
