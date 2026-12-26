use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn answer(status: u16, v: &Value) -> host::Answer {
    host::Answer { status, headers: vec![], body: v.to_string().into_bytes() }
}

fn bench(account: Value) {
    testing::reset();
    testing::set_now(1_767_225_600);
    testing::account("stellantis", &account);
    for part in ["code=good", "refresh_token=r0"] {
        testing::respond("POST", part, |headers, _| {
            assert!(headers.iter().any(|(k, v)| *k == "Authorization" && v.starts_with("Basic ")));
            answer(200, &json!({"access_token": "t1", "refresh_token": "r1", "expires_in": 3599}))
        });
    }
    testing::respond("POST", "code=late", |_, _| answer(400, &json!({"error": "invalid_grant"})));
    let guarded = |v: Value| {
        move |headers: &[(&str, &str)], _: &[u8]| {
            assert!(headers.contains(&("Accept", "application/hal+json")) && headers.contains(&("x-introspect-realm", "clientsB2CPeugeot")));
            if headers.contains(&("Authorization", "Bearer t1")) {
                answer(200, &v)
            } else {
                answer(401, &json!({}))
            }
        }
    };
    testing::respond(
        "GET",
        "/vehicles?client_id=1eebc2d5-5df3-459b-a624-20abfcf82530&locale=fr-FR",
        guarded(json!({"_embedded": {"vehicles": [
            {"id": "a1", "vin": "VF3E", "brand": "PEUGEOT", "label": "e-208", "motorization": "Electric"},
            {"id": "b2", "vin": "VF3T", "brand": "Peugeot", "label": "PEUGEOT 3008", "motorization": "Thermic"},
            {"id": "c3", "vin": "VF3N", "brand": "Peugeot", "label": "108", "motorization": "Thermic"}]}})),
    );
    testing::respond("GET", "/a1/status", guarded(electric(62, 210)));
    testing::respond(
        "GET",
        "/b2/status",
        guarded(json!({"energy": [{"type": "Fuel", "level": 40, "autonomy": 380}, {"type": "Electric", "level": 0}], "odometer": {"mileage": 54_321.6},
            "doorsState": {"lockedStates": ["Locked", "CargoDoorsUnlocked"]}})),
    );
    testing::respond("GET", "/c3/status", |_, _| answer(404, &json!({"code": 40400})));
}

fn electric(level: i64, range: i64) -> Value {
    json!({
        "energies": [{"type": "Electric", "level": level, "autonomy": range, "extension": {"electric": {"charging": {"status": "InProgress", "plugged": true, "remainingTime": "PT1H30M"}}}},
            {"type": "Fuel", "level": 0}],
        "odometer": {"mileage": 0}, "environment": {"air": {"temp": 8.5}},
        "doorsState": {"lockedStates": ["SuperLocked"], "opening": [{"identifier": "Driver", "state": "Closed"}, {"identifier": "Trunk", "state": "Open"}]},
        "preconditionning": {"airConditioning": {"status": "Disabled"}}, "lastPosition": {"geometry": {"coordinates": [2.0, 48.0]}}})
}

fn linked(access: &str) -> Value {
    json!({"brand": "Peugeot", "refresh_token": "r0", "access_token": access, "expires_at": 9_999_999_999_i64, "signed": "peugeot fr-FR"})
}

#[test]
fn the_cars_are_read() {
    bench(linked("t1"));
    let d = testing::open::<Stellantis>(json!({}), None);
    let s = testing::check(&d, MANIFEST);
    assert_eq!((&s["VF3E"]["soc"], &s["VF3E"]["status"], &s["VF3E/range"]["value"]), (&json!(62), &json!("charging"), &json!(210.0)));
    assert_eq!((&s["VF3E/remaining"]["value"], &s["VF3E/plugged"]["code"], &s["VF3E/locked"]["code"]), (&json!(90.0), &json!("yes"), &json!("yes")));
    assert_eq!((&s["VF3E/doors"]["code"], &s["VF3E/climate_on"]["code"], &s["VF3E/outside"]["value"]), (&json!("yes"), &json!("no"), &json!(8.5)));
    assert!(!s.contains_key("VF3E/fuel") && !s.contains_key("VF3E/mileage"));
    assert_eq!((&s["VF3T"]["value"], &s["VF3T/fuel"]["value"], &s["VF3T/fuel_range"]["value"]), (&json!(54_322.0), &json!(40.0), &json!(380.0)));
    assert_eq!(s["VF3T/locked"]["code"], "no");
    let names: Vec<_> = d.describe().unwrap().devices.into_iter().map(|d| d.name).collect();
    assert!(names.contains(&"Peugeot e-208".to_string()) && names.contains(&"Peugeot 3008".to_string()));
    // Neither its place nor its numbers in a report.
    let report = d.diagnostic().unwrap().to_string();
    assert!(!report.contains("lastPosition") && !report.contains("VF3E"));

    // A car asleep: what it last said stays.
    testing::set_now(1_767_225_600 + 400);
    testing::respond("GET", "/a1/status", |_, _| answer(200, &electric(100, 0)));
    let read = d.read().unwrap();
    assert_eq!(read.iter().find(|(r, _)| r == "VF3E").unwrap().1["soc"], 62);
}

#[test]
fn an_access_that_ended_is_renewed() {
    bench(linked("old"));
    testing::open::<Stellantis>(json!({}), None).read().unwrap();
    assert_eq!(host::account("stellantis").unwrap()["refresh_token"], "r1");
}

#[test]
fn the_account_is_linked() {
    bench(json!({"brand": "peugeot", "country": "France"}));
    let said = |r: Result<()>| match r {
        Err(Error::Invalid(e)) => e,
        r => panic!("{r:?}"),
    };
    let e = said(Account::check());
    assert!(e.contains("https://idpcvs.peugeot.com/am/oauth2/authorize?client_id=1eebc2d5") && e.contains("redirect_uri=mymap%3A%2F%2Foauth2redirect%2Ffr&"), "{e}");
    for pasted in [
        "good",
        "mymap://oauth2redirect/fr?code=good&scope=openid",
        "Failed to launch 'mymap://oauth2redirect/fr?scope=openid&code=good' because the scheme does not have a registered handler.",
    ] {
        bench(json!({"brand": "Peugeot", "code": pasted}));
        Account::check().unwrap();
        let a = host::account("stellantis").unwrap();
        assert_eq!((&a["shown"], &a["refresh_token"], a.get("code")), (&json!({"devices": ["Peugeot e-208", "Peugeot 3008", "Peugeot 108"]}), &json!("r1"), None));
    }
    bench(json!({"brand": "Peugeot", "code": "late"}));
    assert!(said(Account::check()).starts_with("Stellantis refuses the code"));
    // The access of another brand is not taken for this one.
    let mut other = linked("t1");
    other["brand"] = json!("Citroën");
    other["country"] = json!("Belgique");
    bench(other);
    assert!(said(Account::check()).contains("idpcvs.citroen.com/am/oauth2/authorize?client_id=5364defc"));
    assert!(said(account::way(&json!({"brand": "Renault"})).map(|_| ())).contains("Peugeot, Citroën"));
    assert!(said(account::way(&json!({"brand": "Opel", "country": "GB"})).map(|_| ())).contains("Opel"));
    assert_eq!(account::way(&json!({"brand": "Vauxhall"})).unwrap().locale, "en-GB");
}

#[test]
fn durations() {
    assert_eq!((minutes("PT1H30M"), minutes("P1DT30S"), minutes("PT"), minutes("x")), (Some(90.0), Some(1441.0), Some(0.0), None));
}
