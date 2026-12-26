use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_767_225_600;

fn answer(status: u16, v: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

fn fixed(v: &str) -> Value {
    json!({"typology": "fixed", "mandatory": 1, "fixedValue": v})
}

fn range(min: &str, max: &str, usual: &str) -> Value {
    json!({"typology": "range", "mandatory": 1, "minimumValue": min, "maximumValue": max, "incrementValue": "1", "defaultValue": usual})
}

fn list(values: Value, usual: &str) -> Value {
    json!({"typology": "enum", "mandatory": 1, "enumValues": values, "defaultValue": usual})
}

fn command(parameters: Value) -> Value {
    json!({"description": "x", "protocolType": "MQTT", "parameters": parameters, "ancillaryParameters": {"programFamily": list(json!(["dashboard"]), "[dashboard]"), "programRules": fixed("x")}})
}

fn jwt(serial: usize) -> String {
    format!("h.{}.s{serial}", URL_SAFE_NO_PAD.encode(json!({"exp": NOW + 3600}).to_string()))
}

#[derive(Default)]
struct Cloud {
    logins: usize,
    accesses: usize,
    /// The only access taken.
    good: String,
    sent: Vec<Value>,
}

fn bench(all: &[(&str, &str, Value, Value)]) -> Rc<RefCell<Cloud>> {
    testing::reset();
    testing::set_now(NOW);
    testing::account("hon", &json!({"email": "a@b.fr", "password": "pass"}));
    let cloud: Rc<RefCell<Cloud>> = Rc::default();
    let c = Rc::clone(&cloud);
    testing::respond("GET", "/ciam/authorize?username=a%40b.fr&password=pass&code_challenge=", move |headers, _| {
        assert!(headers.contains(&("x-api-key", KEY)));
        c.borrow_mut().logins += 1;
        answer(200, &json!({"session_id": format!("s{}", c.borrow().logins)}))
    });
    let c = Rc::clone(&cloud);
    testing::respond("POST", "/ciam/token", move |_, body| {
        let v: Value = serde_json::from_slice(body).unwrap();
        let mut c = c.borrow_mut();
        assert!(v["code_verifier"].as_str().unwrap().len() > 42);
        if v["session_id"] != format!("s{}", c.logins) {
            return answer(401, &json!({}));
        }
        c.accesses += 1;
        c.good = jwt(c.accesses);
        answer(200, &json!({"tokens": {"id_token": c.good, "cognito_token": "cog"}}))
    });
    let guarded = |cloud: &Rc<RefCell<Cloud>>, v: Value| {
        let c = Rc::clone(cloud);
        move |headers: &[(&str, &str)], _: &[u8]| {
            let good = headers.contains(&("cognito-token", "cog")) && headers.contains(&("id-token", c.borrow().good.as_str()));
            answer(if good { 200 } else { 403 }, &v)
        }
    };
    let entries: Vec<Value> = all
        .iter()
        .map(|(mac, kind, ..)| json!({"macAddress": mac, "applianceTypeName": kind, "applianceModelId": 12, "nickName": kind, "serialNumber": "0123456789ABCDEFGHIJ"}))
        .collect();
    testing::respond("POST", "/appliance-list", guarded(&cloud, json!({"modules": {"applianceList": {"payload": {"appliances": entries}}}})));
    for (mac, kind, able, said) in all {
        let shadow: breezone_module_sdk::Map<String, Value> = said.as_object().unwrap().iter().map(|(k, v)| (k.clone(), json!({"parNewVal": v}))).collect();
        let context = json!({"payload": {"shadow": {"parameters": shadow}, "lastConnEvent": {"category": "CONNECTED"}}});
        testing::respond("GET", &format!("/commands/v1/context?macAddress={mac}&applianceType={kind}&category=CYCLE"), guarded(&cloud, context));
        testing::respond(
            "GET",
            &format!("/commands/v1/retrieve?applianceType={kind}&applianceModelId=12&macAddress={mac}&os=android&appVersion={APP}&code=0123456789A"),
            guarded(&cloud, json!({"payload": able})),
        );
    }
    let c = Rc::clone(&cloud);
    testing::respond("POST", "/commands/v1/send", move |_, body| {
        c.borrow_mut().sent.push(serde_json::from_slice(body).unwrap());
        answer(200, &json!({"payload": {"resultCode": "0"}}))
    });
    cloud
}

fn act(d: &Hon, reference: &str, action: &str, p: Value) -> Result<()> {
    d.act(reference, "x", action, &p.as_object().unwrap().clone())
}

fn state(d: &Hon, reference: &str) -> State {
    d.read().unwrap().into_iter().find(|(r, _)| r == reference).unwrap().1
}

#[test]
fn machines_with_programs() {
    let programs = json!({
        "PROGRAMS.WM_WD.COTTONS": command(json!({"prCode": fixed("1"), "temp": list(json!([0, 20, 40]), "40"), "delayTime": range("0", "1410", "0"), "prStr": fixed("")})),
        "PROGRAMS.WM_WD.IOT_WASH_DARK": command(json!({"prCode": fixed("205")})),
        "PROGRAMS.WM_WD.IOT_GUIDED_X": command(json!({"prCode": fixed("9")}))});
    let washer = json!({"startProgram": programs, "pauseProgram": command(json!({"pause": fixed("1")})), "stopProgram": command(json!({"onOffStatus": fixed("0")})), "options": {"opt1": "prewash"}});
    let dishes = json!({"startProgram": {"PROGRAMS.DW.ECO": command(json!({"prCode": fixed("8")}))}, "stopProgram": command(json!({"onOffStatus": fixed("0")}))});
    let cloud = bench(&[
        (
            "aa-01",
            "WM",
            washer,
            json!({"machMode": "7", "prPhase": "10", "prCode": "0", "remainingTimeMM": "83", "remoteCtrValid": "1", "doorStatus": "0", "errors": "00", "totalWaterUsed": "2571", "totalElectricityUsed": "33.34", "detWarn": "1"}),
        ),
        (
            "aa-02",
            "DW",
            dishes,
            json!({"machMode": "2", "prPhase": "6", "prCode": "8", "remainingTimeMM": "56", "remoteCtrValid": "0", "doorStatus": "1", "errors": "E3", "saltStatus": "1"}),
        ),
    ]);
    let d = testing::open::<Hon>(json!({}), None);
    let s = testing::check(&d, MANIFEST);
    assert_eq!((&s["aa01/state"]["text"], s["aa01/state"].get("value"), &s["aa01/next"]["options"]), (&json!("Terminé"), None, &json!(["Cottons", "Wash dark"])));
    assert_eq!((&s["aa01/energy"]["energy_in"], &s["aa01/water"]["value"], &s["aa01/detWarn"]["code"]), (&json!(33.34), &json!(2571.0), &json!("yes")));
    assert_eq!((&s["aa02/state"]["value"], &s["aa02/program"]["text"], &s["aa02/door"]["open"]), (&json!(56.0), &json!("Eco – Rinçage chaud"), &json!(true)));
    assert_eq!((&s["aa02/error"]["text"], &s["aa02/saltStatus"]["code"]), (&json!("Code E3"), &json!("yes")));
    assert!(!s.contains_key("aa02/next"));

    act(&d, "aa01/next", "set", json!({"value": "Cottons"})).unwrap();
    assert!(cloud.borrow().sent.is_empty());
    act(&d, "aa01/start", "press", json!({})).unwrap();
    let sent = cloud.borrow().sent[0].clone();
    assert_eq!((&sent["commandName"], &sent["programName"], &sent["timestamp"]), (&json!("startProgram"), &json!("PROGRAMS.WM_WD.COTTONS"), &json!("2026-01-01T00:00:00.000Z")));
    assert_eq!(sent["parameters"], json!({"prCode": "1", "temp": "40", "delayTime": "0", "prStr": "PROGRAMS.WM_WD.COTTONS"}));
    assert_eq!((&sent["ancillaryParameters"], &sent["applianceOptions"]), (&json!({"programFamily": "[dashboard]"}), &json!({"opt1": "prewash"})));
    assert_eq!(state(&d, "aa01/state")["text"], "En marche");
    assert!(act(&d, "aa01/start", "press", json!({})).is_err());
    act(&d, "aa01/pause", "press", json!({})).unwrap();
    assert_eq!((&cloud.borrow().sent[1]["parameters"], &state(&d, "aa01/state")["text"]), (&json!({"pause": "1"}), &json!("En pause")));
    // What heats is not started, and the remote control must be allowed.
    assert!(matches!(act(&d, "aa02/start", "press", json!({})), Err(Error::Invalid(_) | Error::Unsupported(_))));
    assert!(matches!(act(&d, "aa02/stop", "press", json!({})), Err(Error::Invalid(e)) if e.contains("remote control")));
    assert_eq!(cloud.borrow().logins, 1);
}

#[test]
fn an_air_conditioner() {
    let settings = json!({
        "onOffStatus": fixed("1"), "machMode": list(json!([0, 1, 2, 4, 6]), "0"), "windSpeed": list(json!([1, 2, 3, 5]), "5"), "tempSel": range("16", "30", "22"),
        "windDirectionVertical": list(json!([2, 5, 8]), "5"), "windDirectionHorizontal": fixed("0"), "muteStatus": range("0", "1", "0")});
    let stop = json!({"onOffStatus": fixed("0"), "tempSel": range("16", "30", "22")});
    let able = json!({"settings": {"setConfig": command(json!({})), "setParameters": command(settings)}, "stopProgram": command(stop)});
    let said = json!({"onOffStatus": "0", "machMode": "2", "windSpeed": "5", "tempSel": "27.00", "tempIndoor": "28.50", "tempOutdoor": "42.00", "windDirectionVertical": "5", "windDirectionHorizontal": "0", "muteStatus": "1", "totalElectricityUsed": "0"});
    let cloud = bench(&[("ac-01", "AC", able, said)]);
    let d = testing::open::<Hon>(json!({}), None);
    let s = testing::check(&d, MANIFEST);
    assert_eq!((&s["ac01"]["mode"], &s["ac01"]["setpoint"], &s["ac01"]["room_temp"]), (&json!("stop"), &json!(27.0), &json!(28.5)));
    assert_eq!((&s["ac01/fan"]["options"], &s["ac01/quiet"]["on"], &s["ac01/swing"]["on"]), (&json!(["Auto", "Lente", "Moyenne", "Rapide"]), &json!(true), &json!(false)));
    assert!(!s.contains_key("ac01/swing_h") && !s.contains_key("ac01/energy"));
    // A setting does not switch it on; the others stay as they are.
    act(&d, "ac01/fan", "set", json!({"value": "Rapide"})).unwrap();
    assert_eq!(
        cloud.borrow().sent[0]["parameters"],
        json!({"onOffStatus": "0", "machMode": "2", "windSpeed": "1", "tempSel": "27", "windDirectionVertical": "5", "windDirectionHorizontal": "0", "muteStatus": "1"})
    );
    act(&d, "ac01", "set", json!({"mode": "cooling", "setpoint": 24.2})).unwrap();
    let p = cloud.borrow().sent[1]["parameters"].clone();
    assert_eq!((&p["onOffStatus"], &p["machMode"], &p["tempSel"], &p["windSpeed"]), (&json!("1"), &json!("1"), &json!("24"), &json!("1")));
    assert_eq!(state(&d, "ac01")["mode"], "cooling");
    act(&d, "ac01/swing", "set", json!({"on": true})).unwrap();
    act(&d, "ac01/swing", "set", json!({"on": false})).unwrap();
    assert_eq!((&cloud.borrow().sent[2]["parameters"]["windDirectionVertical"], &cloud.borrow().sent[3]["parameters"]["windDirectionVertical"]), (&json!("8"), &json!("5")));
    act(&d, "ac01", "set", json!({"on": false})).unwrap();
    assert_eq!((&cloud.borrow().sent[4]["commandName"], &cloud.borrow().sent[4]["parameters"]), (&json!("stopProgram"), &json!({"onOffStatus": "0", "tempSel": "24"})));
    assert_eq!(state(&d, "ac01")["on"], false);
}

#[test]
fn a_fridge_and_a_hood() {
    let flags = json!({"quickModeZ2": {"typology": "fixed", "mandatory": 0, "fixedValue": "0"}, "holidayMode": {"typology": "fixed", "mandatory": 0, "fixedValue": "0"}});
    let fridge = json!({
        "settings": {"setParameters": command(json!({"tempSelZ1": range("1", "9", "5"), "tempSelZ2": range("-24", "-14", "-18")}))},
        "startProgram": {"PROGRAMS.REF.SUPER_FREEZE": command(json!({"quickModeZ2": fixed("1")}))}, "stopProgram": command(flags)});
    let hood = json!({"settings": command(json!({"windSpeed": range("0", "4", "0"), "lightStatus": range("0", "1", "0")}))});
    let cloud = bench(&[
        (
            "fe-01",
            "REF",
            fridge,
            json!({"tempZ1": "4", "tempZ2": "-38", "tempSelZ1": "5", "tempSelZ2": "-19", "quickModeZ2": "0", "holidayMode": "0", "tempEnv": "23", "humidityEnv": "60", "doorStatusZ1": "1"}),
        ),
        ("fe-02", "HO", hood, json!({"onOffStatus": "1", "windSpeed": "2", "lightStatus": "0"})),
    ]);
    let d = testing::open::<Hon>(json!({}), None);
    let s = testing::check(&d, MANIFEST);
    assert_eq!((&s["fe01/temperature1"]["temperature"], &s["fe01/target2"]["min"], &s["fe01/room"]["humidity"]), (&json!(4.0), &json!(-24.0), &json!(60.0)));
    assert!(!s.contains_key("fe01/temperature2") && !s.contains_key("fe01/holiday"));
    assert_eq!((&s["fe01/door1"]["open"], &s["fe02/fan"]["speed"]), (&json!(true), &json!(50)));
    act(&d, "fe01/target2", "set", json!({"value": -20})).unwrap();
    act(&d, "fe01/super_freeze", "set", json!({"on": true})).unwrap();
    assert_eq!(state(&d, "fe01/super_freeze")["on"], true);
    act(&d, "fe01/super_freeze", "set", json!({"on": false})).unwrap();
    act(&d, "fe02/fan", "set", json!({"speed": 70})).unwrap();
    act(&d, "fe02/light", "set", json!({"on": true})).unwrap();
    let sent: Vec<Value> = cloud.borrow().sent.iter().map(|s| s["parameters"].clone()).collect();
    assert_eq!(
        sent,
        [
            json!({"tempSelZ1": "5", "tempSelZ2": "-20"}),
            json!({"quickModeZ2": "1"}),
            json!({"quickModeZ2": "0"}),
            json!({"windSpeed": "3", "lightStatus": "0"}),
            json!({"windSpeed": "3", "lightStatus": "1"})
        ]
    );
}

#[test]
fn the_account_signs_in_as_little_as_it_can() {
    let one = [("aa-01", "WM", json!({}), json!({"machMode": "0"}))];
    let cloud = bench(&one);
    Account::check().unwrap();
    assert_eq!(host::account("hon").unwrap()["shown"], json!({"devices": ["WM"]}));
    let d = testing::open::<Hon>(json!({}), None);
    d.read().unwrap();
    // At its end, the access is taken again with the same session.
    testing::set_now(NOW + 3600);
    d.read().unwrap();
    assert_eq!((cloud.borrow().logins, cloud.borrow().accesses), (1, 2));
    // Refused before its end: a whole sign-in.
    cloud.borrow_mut().good = "none".into();
    host::account_update(&json!({"expires_at": NOW + 99_999})).unwrap();
    testing::set_now(NOW + 4000);
    d.read().unwrap();
    assert_eq!(cloud.borrow().logins, 2);

    let _cloud = bench(&one);
    let tries = Rc::new(Cell::new(0));
    let t = Rc::clone(&tries);
    testing::respond("GET", "/ciam/authorize", move |_, _| {
        t.set(t.get() + 1);
        answer(401, &json!({"message": "Invalid username or password"}))
    });
    let d = testing::open::<Hon>(json!({}), None);
    assert!(matches!(d.read(), Err(Error::Invalid(e)) if e == "hOn refuses the e-mail or the password"));
    assert!(matches!(d.read(), Err(Error::Invalid(e)) if e.contains("in a few minutes")));
    assert_eq!(tries.get(), 1);
}
