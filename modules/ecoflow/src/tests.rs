#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;
use std::collections::HashMap;
use std::rc::Rc;

const API: &str = "https://api-e.ecoflow.com/iot-open/sign";

fn home() -> EcoFlow {
    testing::reset();
    testing::set_now(1_800_000_000);
    testing::account(api::ACCOUNT, &json!({"access_key": "ak", "secret_key": "sk", "region": "eu"}));
    let device = |sn: &str, name: &str, online: u8| json!({"sn": sn, "deviceName": name, "online": online});
    let list = [
        device("R331", "Delta 2", 1),
        device("HW51", "PowerStream", 1),
        device("BK11", "Stream", 1),
        device("HW52", "Prise", 1),
        device("OLD", "River", 0),
        device("MR51", "Delta Pro 3", 1),
    ];
    testing::answer_json("GET", &format!("{API}/device/list"), &json!({"code": "0", "message": "Success", "data": list}));
    for (sn, data) in [
        (
            "R331",
            json!({"bms_emsStatus.lcdShowSoc": 80, "pd.soc": 81, "pd.wattsInSum": 0, "pd.wattsOutSum": 120, "mppt.inWatts": 0, "mppt.cfgAcEnabled": 1, "pd.carState": 0, "bms_emsStatus.maxChargeSoc": 90, "bms_emsStatus.minDsgSoc": 10}),
        ),
        (
            "HW51",
            json!({"20_1.pv1InputWatts": 1500, "20_1.pv2InputWatts": 1000, "20_1.batSoc": 55, "20_1.batInputWatts": 500, "20_1.invOutputWatts": 2000, "20_1.permanentWatts": 2000, "20_1.upperLimit": 100, "20_1.lowerLimit": 5}),
        ),
        (
            "BK11",
            json!({"cmsBattSoc": 0.0, "soc": 46, "powGetBpCms": 1915.08, "powGetPvSum": 2051.4, "powGetSysGrid": -135.0, "powGetSysLoad": 0.0, "relay2Onoff": true, "backupReverseSoc": 5}),
        ),
        ("HW52", json!({"2_1.switchSta": true, "2_1.watts": 123})),
        ("MR51", json!({"cmsBattSoc": 77.4, "powInSumW": 900.0, "powOutSumW": 100.0, "flowInfoAcHvOut": 4, "cmsMaxChgSoc": 100})),
    ] {
        testing::answer_json("GET", &format!("{API}/device/quota/all?sn={sn}"), &json!({"code": "0", "data": data}));
    }
    EcoFlow::open(json!({}), None).unwrap()
}

fn state(v: Value) -> State {
    v.as_object().unwrap().clone()
}

/// The example of the documentation of EcoFlow, computed apart.
#[test]
fn a_request_is_signed_by_its_values_in_order() {
    let keys = Keys::new("", "Fp4SvIprYSDPXtYJidEtUAd1o", "WIbFEKre0s6sLnh4ei7SPUeYnptHG6V");
    let params = json!({"sn": "123456789", "params": {"cmdSet": 11, "id": 24, "eps": 0}});
    let said = api::sign(&keys, "345164", "1671171709428", &params).unwrap();
    assert_eq!(said, "07c13b65e037faf3b153d51613638fa80003c4c38d2407379a7f52851af1473e");
}

#[test]
fn each_family_is_told_in_watts() {
    let e = home();
    let s = testing::check(&e, include_str!("../manifest.json"));
    assert_eq!(s["R331"], state(json!({"soc": 80, "status": "discharging", "power": -120.0, "solar_power": 0.0, "output_power": 120.0})));
    assert_eq!((&s["R331/ac"]["on"], &s["R331/dc"]["on"], &s["R331/limit"]["value"]), (&json!(true), &json!(false), &json!(90.0)));
    assert_eq!(
        (&s["HW51"]["power"], &s["HW51/solar"]["power"], &s["HW51/inverter"]["power"], &s["HW51/output"]["value"]),
        (&json!(50.0), &json!(250.0), &json!(200.0), &json!(200.0))
    );
    assert_eq!((&s["BK11"]["soc"], &s["BK11"]["status"], &s["BK11/grid"]["power"]), (&json!(46), &json!("charging"), &json!(-135.0)));
    assert_eq!(s["HW52"], state(json!({"on": true, "power": 12.3})));
    assert_eq!((&s["MR51"]["power"], &s["MR51/ac"]["on"]), (&json!(800.0), &json!(false)));
    assert!(!s.contains_key("OLD"), "a device that is off is not read");
}

#[test]
fn orders_go_in_the_words_of_the_family() {
    let e = home();
    e.read().unwrap();
    let sent = Rc::new(RefCell::new(vec![]));
    let kept = Rc::clone(&sent);
    testing::respond("PUT", &format!("{API}/device/quota"), move |headers, body| {
        assert!(headers.iter().any(|(k, v)| *k == "sign" && v.len() == 64));
        kept.borrow_mut().push(serde_json::from_slice::<Value>(body).unwrap());
        host::Answer { status: 200, headers: vec![], body: br#"{"code":"0","message":"Success"}"#.to_vec() }
    });
    e.act("R331/ac", "generic.switch", "set", &state(json!({"on": false}))).unwrap();
    e.act("HW51/output", "generic.number", "set", &state(json!({"value": 300}))).unwrap();
    e.act("HW52", "generic.switch", "set", &state(json!({"on": false}))).unwrap();
    e.act("MR51/ac", "generic.switch", "set", &state(json!({"on": true}))).unwrap();
    let sent = sent.borrow();
    assert_eq!((&sent[0]["sn"], &sent[0]["moduleType"], &sent[0]["params"]["enabled"]), (&json!("R331"), &json!(5), &json!(0)));
    assert_eq!(sent[1], json!({"sn": "HW51", "cmdCode": "WN511_SET_PERMANENT_WATTS_PACK", "params": {"permanentWatts": 3000}}));
    assert_eq!((&sent[2]["params"]["plugSwitch"], &sent[3]["params"]["cfgHvAcOutOpen"]), (&json!(0), &json!(true)));
    let s: HashMap<_, _> = e.read().unwrap().into_iter().collect();
    assert_eq!((&s["R331/ac"]["on"], &s["HW51/output"]["value"], &s["MR51/ac"]["on"]), (&json!(false), &json!(300.0), &json!(true)));
    assert!(e.act("R331/limit", "generic.number", "set", &state(json!({"value": 20}))).is_err());
    assert!(e.act("OTHER/ac", "generic.switch", "set", &state(json!({"on": true}))).is_err());
}

#[test]
fn wrong_keys_are_said() {
    home();
    Account::check().unwrap();
    testing::answer_json("GET", &format!("{API}/device/list"), &json!({"code": "8521", "message": "signature is wrong"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.starts_with("EcoFlow refuses these keys")));
}
