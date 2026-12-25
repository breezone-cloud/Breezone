use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn answer(f: impl Fn(&str, &Value) -> Value + 'static) {
    testing::respond("POST", API, move |headers, body| {
        assert!(headers.iter().any(|(k, v)| *k == "Authorization" && v.starts_with("Bearer ")));
        let v: Value = serde_json::from_slice(body).unwrap();
        host::Answer { status: 200, headers: vec![], body: f(v["query"].as_str().unwrap(), &v["variables"]).to_string().into_bytes() }
    });
}

fn two_homes() -> Value {
    json!({"data": {"viewer": {"homes": [
        {"id": "h-1", "appNickname": "Hytte", "features": {"realTimeConsumptionEnabled": true}, "currentSubscription": {"status": "running"}},
        {"id": "h-2", "appNickname": null, "address": {"address1": "Storgata 1"}, "features": {"realTimeConsumptionEnabled": false}, "currentSubscription": {"status": "running"}}
    ]}}})
}

fn price(start: &str, total: f64) -> Value {
    json!({"startsAt": start, "total": total, "currency": "NOK"})
}

#[test]
fn the_live_power_of_a_home() {
    testing::reset();
    testing::set_now(1_000);
    testing::account(ACCOUNT, &json!({"token": "abc"}));
    answer(|_, _| two_homes());
    testing::answer_sent(|_, d| {
        let v: Value = serde_json::from_slice(d).unwrap();
        let said = match v["type"].as_str().unwrap() {
            "connection_init" => vec![json!({"type": "connection_ack"}), json!({"type": "ping"})],
            "subscribe" => vec![json!({"type": "next", "id": v["id"], "payload": {"data": {"liveMeasurement": {"power": 0, "powerProduction": 1500, "voltagePhase1": 231.5}}}})],
            _ => vec![],
        };
        said.iter().map(|s| s.to_string().into_bytes()).collect()
    });
    let t: Tibber = testing::open(json!({}), None);
    let s = testing::check(&t, MANIFEST);
    assert_eq!(s.len(), 1, "only the home with a Pulse");
    assert_eq!(s["h-1"], json!({"power": -1500.0, "voltage": 231.5}).as_object().unwrap().clone());
    assert!(testing::sent().iter().any(|(_, m)| m == br#"{"type":"pong"}"#));
    t.on_message(1, json!({"type": "next", "id": "h-1", "payload": {"data": {"liveMeasurement": {"power": 420}}}}).to_string().as_bytes()).unwrap();
    assert_eq!(t.read().unwrap()[0].1["power"], json!(420.0));
    // Silent: opened again, not more than once a minute.
    testing::answer_sent(|_, _| vec![]);
    testing::set_now(1_200);
    assert!(t.read().is_err());
    assert!(t.read().is_err());
    assert_eq!(testing::subscribed().len(), 2);
}

#[test]
fn the_prices_of_the_contract() {
    testing::reset();
    testing::account(ACCOUNT, &json!({"token": "abc", "homes": [{"id": "h-1", "name": "Hytte"}, {"id": "h-2", "name": "Storgata 1"}]}));
    assert_eq!(offers()[0]["params"][0]["values"], json!(["h-1", "h-2"]));
    answer(|q, v| {
        assert_eq!(v["home"], "h-2");
        let sub = if q.contains("priceInfoRange") {
            json!({"priceInfoRange": {"edges": [{"node": price("2026-12-24T23:00:00.000+01:00", 0.9)}, {"node": price("2026-12-25T00:00:00.000+01:00", 9.0)}]}})
        } else {
            json!({"priceInfo": {"today": [price("2026-12-25T00:00:00.000+01:00", 1.25), price("2026-12-25T00:15:00.000+01:00", 1.5)], "tomorrow": []}})
        };
        json!({"data": {"viewer": {"home": {"currentSubscription": sub}}}})
    });
    let asked = |from: &str, currency: &str| {
        Account::query("tariff.offers@1", "prices", json!({"offer": "contract", "from": from, "until": "2026-12-25", "currency": currency, "params": {"home": "h-2"}}))
    };
    assert_eq!(
        asked("2026-12-25", "NOK").unwrap(),
        json!([
            {"start": "2026-12-25T00:00:00.000+01:00", "end": "2026-12-25T00:15:00.000+01:00", "price": 1.25},
            {"start": "2026-12-25T00:15:00.000+01:00", "end": "2026-12-25T23:59:59+01:00", "price": 1.5}
        ])
    );
    let v = asked("2026-12-24", "NOK").unwrap();
    assert_eq!((v.as_array().unwrap().len(), v[0]["price"].clone(), v[0]["end"].clone()), (3, json!(0.9), json!("2026-12-25T00:00:00.000+01:00")));
    assert!(matches!(asked("2026-12-25", "EUR"), Err(Error::Invalid(m)) if m.contains("NOK")));
}

#[test]
fn the_account() {
    testing::reset();
    assert!(Account::check().is_err(), "no account");
    testing::account(ACCOUNT, &json!({"token": "abc"}));
    answer(|_, _| two_homes());
    Account::check().unwrap();
    assert_eq!(known_homes(), [("h-1".to_string(), "Hytte".to_string()), ("h-2".into(), "Storgata 1".into())]);
    testing::reset();
    testing::account(ACCOUNT, &json!({"token": "abc"}));
    testing::answer("POST", API, 200, r#"{"errors": [{"message": "no", "extensions": {"code": "UNAUTHENTICATED"}}], "data": null}"#);
    assert!(matches!(Account::check(), Err(Error::Invalid(m)) if m.contains("jeton")));
    // Another account, without a Pulse: nothing of the first.
    testing::reset();
    testing::account(ACCOUNT, &json!({"token": "other"}));
    answer(|_, _| json!({"data": {"viewer": {"homes": [{"id": "x", "features": {"realTimeConsumptionEnabled": false}, "currentSubscription": null}]}}}));
    let t: Tibber = testing::open(json!({}), None);
    assert!(matches!(t.describe(), Err(Error::Invalid(m)) if m.contains("Pulse")));
    assert!(offers()[0]["params"].as_array().unwrap().is_empty());
}
