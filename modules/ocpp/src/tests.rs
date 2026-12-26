use super::*;
use breezone_module_sdk::testing;
use std::rc::Rc;

const MANIFEST: &str = include_str!("../manifest.json");

fn source(config: Value) -> Ocpp {
    testing::set_lan_base("http://192.168.1.10:8427");
    testing::open(config, None)
}

fn hear(s: &Ocpp, v: &Value) -> Value {
    s.on_message(1, v.to_string().as_bytes()).unwrap();
    let id = v[1].clone();
    let sent: Vec<Value> = testing::sent().iter().filter_map(|(_, d)| serde_json::from_slice(d).ok()).collect();
    sent.into_iter().rev().find(|f| f[1] == id && f[0] != 2).unwrap_or_default()
}

fn asked(action: &str) -> Vec<Value> {
    testing::sent().iter().filter_map(|(_, d)| serde_json::from_slice::<Value>(d).ok()).filter(|f| f[0] == 2 && f[2] == action).map(|f| f[3].clone()).collect()
}

/// A station that answers what it is asked; it refuses the profiles of the whole station.
fn station_answers() {
    let refusing = Rc::new(|payload: &Value| payload["connectorId"] == 0);
    testing::answer_sent(move |_, data| {
        let f: Value = serde_json::from_slice(data).unwrap();
        if f[0] != 2 {
            return vec![];
        }
        let payload = match f[2].as_str().unwrap() {
            "GetConfiguration" => json!({"configurationKey": [
                {"key": "ChargingScheduleAllowedChargingRateUnit", "readonly": true, "value": "Current"},
                {"key": "ChargeProfileMaxStackLevel", "readonly": true, "value": "8"}]}),
            "SetChargingProfile" if refusing(&f[3]) => json!({"status": "Rejected"}),
            _ => json!({"status": "Accepted"}),
        };
        vec![json!([3, f[1], payload]).to_string().into_bytes()]
    });
}

/// The bench keeps the answers for `receive`: handled as the server would hand them over.
fn settle(s: &Ocpp) {
    while let Ok(d) = host::receive(1, 0) {
        s.on_message(1, &d).unwrap();
    }
}

fn connect(s: &Ocpp) {
    assert!(s.read().is_err());
    s.on_message(1, b"\x01CP-1").unwrap();
    settle(s);
    let boot = json!([2, "b1", "BootNotification", {"chargePointVendor": "Autel", "chargePointModel": "MaxiCharger", "chargePointSerialNumber": "AE1", "firmwareVersion": "1.2"}]);
    assert_eq!(hear(s, &boot)[2]["status"], "Accepted");
    hear(s, &json!([2, "s0", "StatusNotification", {"connectorId": 0, "status": "Available", "errorCode": "NoError"}]));
    hear(s, &json!([2, "s1", "StatusNotification", {"connectorId": 1, "status": "Available", "errorCode": "NoError"}]));
    settle(s);
}

fn metered(s: &Ocpp, wh: f64, kw: &str) {
    let values = json!([
        {"value": wh.to_string()},
        {"value": kw, "measurand": "Power.Active.Import", "unit": "kW"},
        {"value": "16.0", "measurand": "Current.Import", "unit": "A", "phase": "L1"},
        {"value": "15.9", "measurand": "Current.Import", "unit": "A", "phase": "L2"},
        {"value": "0.0", "measurand": "Current.Import", "unit": "A", "phase": "L3"},
        {"value": "231", "measurand": "Voltage", "unit": "V", "phase": "L1-N"}]);
    hear(s, &json!([2, "m", "MeterValues", {"connectorId": 1, "transactionId": 1, "meterValue": [{"timestamp": "2026-12-26T10:00:00Z", "sampledValue": values}]}]));
}

#[test]
fn nothing_to_type_but_the_address() {
    let s = source(json!({}));
    let Err(Error::Unreachable(told)) = s.read() else { panic!() };
    assert!(told.ends_with("ws://192.168.1.10:8427/link/ocpp"), "{told}");
    assert!(s.describe().unwrap().devices.is_empty());
    assert_eq!(testing::subscribed(), ["accept://ocpp/*"]);
    station_answers();
    connect(&s);
    let d = s.describe().unwrap();
    assert_eq!((d.model.as_str(), d.identity.as_deref(), d.devices.len()), ("Autel MaxiCharger", Some("ocpp-AE1"), 1));
    assert_eq!(asked("ChangeConfiguration").len(), 2);
    assert_eq!(testing::check(&s, MANIFEST)["charger"]["status"], "available");
    // After a restart, the same station is awaited, and nothing is told before it is back.
    let s: Ocpp = testing::open(json!({}), None);
    assert!(s.read().is_err());
    assert_eq!(testing::subscribed().last().unwrap(), "accept://ocpp/CP-1");
    assert_eq!(s.describe().unwrap().devices.len(), 1);
}

#[test]
fn a_charge_from_its_start_to_its_goal() {
    let s = source(json!({}));
    station_answers();
    connect(&s);
    let mut p = State::new();
    p.insert("energy".into(), json!(2));
    p.insert("limit".into(), json!(16));
    s.act("charger", "ev.charger", "start", &p).unwrap();
    assert_eq!(asked("RemoteStartTransaction"), [json!({"connectorId": 1, "idTag": "BREEZONE"})]);
    let profiles = asked("SetChargingProfile");
    let last = profiles.last().unwrap();
    assert_eq!((last["connectorId"].as_i64(), last["csChargingProfiles"]["stackLevel"].as_i64(), profiles.len()), (Some(1), Some(8), 3), "the station refuses the first ones");
    assert_eq!(last["csChargingProfiles"]["chargingSchedule"]["chargingSchedulePeriod"][0]["limit"], 16.0);

    let start = json!([2, "t1", "StartTransaction", {"connectorId": 1, "idTag": "BREEZONE", "meterStart": 5000, "timestamp": "2020-01-01T00:00:00Z"}]);
    let answer = hear(&s, &start);
    assert_eq!((answer[2]["transactionId"].as_i64(), answer[2]["idTagInfo"]["status"].as_str()), (Some(1), Some("Accepted")));
    assert_eq!(hear(&s, &start)[2]["transactionId"], 1, "told twice");
    hear(&s, &json!([2, "s2", "StatusNotification", {"connectorId": 1, "status": "Charging", "errorCode": "NoError"}]));
    metered(&s, 6000.0, "7.36");
    // The meter was unknown to Breezone: described again.
    assert!(s.read().unwrap().iter().any(|(r, _)| r == "charger-meter"));
    let state = testing::check(&s, MANIFEST)["charger"].clone();
    assert_eq!((&state["status"], &state["power"], &state["session_energy"], &state["energy_in"]), (&json!("charging"), &json!(7360.0), &json!(1.0), &json!(6.0)));
    assert_eq!((&state["phases"], &state["limit"], &state["energy_goal"]), (&json!(2), &json!(16), &json!(2.0)));
    assert!(asked("RemoteStopTransaction").is_empty());
    metered(&s, 7001.0, "7.36");
    settle(&s);
    assert_eq!(asked("RemoteStopTransaction"), [json!({"transactionId": 1})]);
    hear(&s, &json!([2, "e", "StopTransaction", {"transactionId": 1, "meterStop": 7010, "timestamp": "2020-01-01T00:00:00Z"}]));
    hear(&s, &json!([2, "s3", "StatusNotification", {"connectorId": 1, "status": "Finishing", "errorCode": "NoError"}]));
    let state = testing::check(&s, MANIFEST)["charger"].clone();
    assert_eq!((&state["status"], &state["power"], &state["session_energy"]), (&json!("plugged"), &json!(0.0), &json!(2.01)));
    // Its last values come after its end, even after a restart: it does not begin again.
    metered(&s, 7010.0, "0");
    let state = testing::check(&s, MANIFEST)["charger"].clone();
    assert_eq!((&state["session_energy"], s.station.borrow().connectors[&1].transaction.is_none()), (&json!(2.01), true));
    let s: Ocpp = testing::open(json!({}), None);
    metered(&s, 7010.0, "0");
    assert!(s.station.borrow().connectors[&1].transaction.is_none());
}

#[test]
fn badges_and_unknown_requests() {
    let s = source(json!({"badges": "04AB12, 99", "id": "CP-1"}));
    station_answers();
    connect(&s);
    let badge = |b: &str| hear(&s, &json!([2, b, "Authorize", {"idTag": b}]))[2]["idTagInfo"]["status"].clone();
    assert_eq!((badge("04ab12"), badge("1234"), badge("BREEZONE")), (json!("Accepted"), json!("Invalid"), json!("Accepted")));
    let refused = json!([2, "t9", "StartTransaction", {"connectorId": 1, "idTag": "1234", "meterStart": 1, "timestamp": "2020-01-01T00:00:00Z"}]);
    assert_eq!(hear(&s, &refused)[2]["idTagInfo"]["status"], "Invalid");
    metered(&s, 6.0, "0");
    assert_eq!(s.station.borrow().connectors[&1].transaction.as_ref().map(|t| t.id), None);
    assert_eq!(hear(&s, &json!([2, "x", "SecurityEventNotification", {}]))[2], "NotImplemented");
    assert!(<Ocpp as Driver>::open(json!({"id": "a b"}), None).is_err());
}

#[test]
fn a_station_that_leaves_and_one_that_was_charging() {
    let s = source(json!({}));
    station_answers();
    connect(&s);
    // Its charge began with another system.
    hear(&s, &json!([2, "s2", "StatusNotification", {"connectorId": 1, "status": "Charging", "errorCode": "NoError"}]));
    let value = json!([{"value": "9", "unit": "kWh"}, {"value": "10", "measurand": "Current.Import"}]);
    hear(&s, &json!([2, "m", "MeterValues", {"connectorId": 1, "transactionId": 41, "meterValue": [{"sampledValue": value}]}]));
    let state = testing::check(&s, MANIFEST)["charger"].clone();
    assert_eq!((&state["power"], &state["current"], &state["session_energy"]), (&json!(2300.0), &json!(10.0), &json!(0.0)));
    s.act("charger", "ev.charger", "stop", &State::new()).unwrap();
    assert_eq!(asked("RemoteStopTransaction"), [json!({"transactionId": 41})]);
    let now = host::now();
    s.on_message(1, &[host::LEFT]).unwrap();
    assert!(s.read().is_ok(), "gone for a moment");
    assert!(s.act("charger", "ev.charger", "start", &State::new()).is_err() || s.station.borrow().connectors[&1].transaction.is_some());
    testing::set_now(now + 600);
    assert!(s.read().is_err());
}

#[test]
fn a_station_that_takes_watts() {
    let s = source(json!({}));
    testing::answer_sent(|_, data| {
        let f: Value = serde_json::from_slice(data).unwrap();
        let payload = if f[2] == "GetConfiguration" {
            json!({"configurationKey": [{"key": "ChargingScheduleAllowedChargingRateUnit", "value": "Power"}]})
        } else {
            json!({"status": "Accepted"})
        };
        if f[0] == 2 {
            vec![json!([3, f[1], payload]).to_string().into_bytes()]
        } else {
            vec![]
        }
    });
    connect(&s);
    let mut p = State::new();
    p.insert("limit".into(), json!(10));
    s.act("charger", "ev.charger", "set_limit", &p).unwrap();
    let schedule = &asked("SetChargingProfile")[0]["csChargingProfiles"]["chargingSchedule"];
    assert_eq!((&schedule["chargingRateUnit"], &schedule["chargingSchedulePeriod"][0]["limit"]), (&json!("W"), &json!(2300.0)));
}
