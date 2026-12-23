#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

/// Noon in France (winter).
fn at(day: &str) -> i64 {
    d(day).and_hms_opt(11, 0, 0).unwrap().and_utc().timestamp()
}

/// The answers of the service, shortened (22 December 2026).
fn service() {
    testing::reset();
    testing::set_now(at("2026-12-22"));
    let fr = |t: &str| json!([{"language": "EN", "text": "x"}, {"language": "FR", "text": t}]);
    testing::answer_json(
        "GET",
        "/Subdivisions",
        &json!([
            {"code": "FR-AR", "isoCode": "FR-ARA", "name": fr("Auvergne-Rhône-Alpes"), "children": [{"code": "FR-AR-HS", "isoCode": "FR-74", "name": fr("Haute-Savoie")}]},
            {"code": "FR-GE", "isoCode": "FR-GES", "name": fr("Grand Est"), "children": [{"code": "FR-GE-BR", "isoCode": "FR-67", "name": fr("Bas-Rhin")}]},
            {"code": "FR-CO", "isoCode": "FR-20R", "name": fr("Corse")},
            {"code": "FR-ZA", "isoCode": "", "name": fr("Zone A")}
        ]),
    );
    testing::answer_json("GET", "/Groups", &json!([{"code": "BE-FR", "name": fr("Communauté française")}]));
    testing::answer_json(
        "GET",
        "/PublicHolidays",
        &json!([
            {"startDate": "2026-12-25", "endDate": "2026-12-25", "type": "Public", "name": fr("Noël"), "nationwide": true, "temporalScope": "FullDay"},
            {"startDate": "2026-12-26", "endDate": "2026-12-26", "type": "Public", "name": fr("2ème jour de Noël"), "nationwide": false, "subdivisions": [{"code": "FR-GE-BR"}]},
            {"startDate": "2026-12-24", "endDate": "2026-12-24", "type": "Public", "name": fr("Veille"), "nationwide": true, "temporalScope": "HalfDay"}
        ]),
    );
    testing::answer_json(
        "GET",
        "/SchoolHolidays",
        &json!([
            {"startDate": "2027-02-14", "endDate": "2027-02-28", "type": "School", "name": fr("Vacances d'hiver"), "nationwide": false, "subdivisions": [{"code": "FR-AR"}, {"code": "FR-ZA"}]},
            {"startDate": "2026-12-20", "endDate": "2027-01-03", "type": "School", "name": fr("Vacances de Noël"), "nationwide": false, "subdivisions": [{"code": "FR-AR"}, {"code": "FR-ZA"}, {"code": "FR-GE"}]},
            {"startDate": "2026-12-21", "endDate": "2027-01-03", "type": "School", "name": fr("Vacances d'hiver (Noël)"), "nationwide": false, "groups": [{"code": "BE-FR"}]}
        ]),
    );
}

fn open(region: &str) -> Holidays {
    testing::open(json!({"region": region, "timezone": "Europe/Paris"}), None)
}

#[test]
fn what_is_typed_is_understood() {
    for (typed, code) in [
        ("74", "FR-74"),
        ("1", "FR-01"),
        ("74000", "FR-74"),
        ("2a", "FR-2A"),
        ("20090", "FR-2A"),
        ("20200", "FR-2B"),
        ("97400", "FR-974"),
        ("a", "FR-ZA"),
        ("Zone B", "FR-ZB"),
        ("be-fr", "BE-FR"),
        ("CH", "CH"),
    ] {
        assert_eq!(region(typed).as_deref(), Some(code), "{typed}");
    }
    for typed in ["", "Annecy", "FR-", "FR&x=1"] {
        assert_eq!(region(typed), None, "{typed}");
    }
}

#[test]
fn a_department_has_its_school_zone_and_its_own_public_holidays() {
    service();
    let s = open("74");
    assert_eq!(testing::check(&s, include_str!("../manifest.json"))[DAY]["school_holiday"], true);
    let dates = s.dates().unwrap();
    assert_eq!((dates.code.as_str(), dates.name.as_str()), ("FR-AR-HS", "Haute-Savoie"));
    let on = |day: &str| dates.state(d(day));
    let christmas = on("2026-12-25");
    assert_eq!((&christmas["public_holiday"], &christmas["day_off"], &christmas["name"]), (&json!(true), &json!(true), &json!("Noël · Vacances de Noël")));
    assert_eq!(on("2026-12-24")["public_holiday"], false, "half a day");
    assert_eq!(on("2026-12-24")["public_holiday_tomorrow"], true);
    assert_eq!(on("2026-12-26")["public_holiday"], false, "Alsace only");
    assert_eq!(on("2026-12-26")["day_off"], true, "a Saturday");
    assert_eq!((&on("2027-01-03")["school_holiday"], &on("2027-01-03")["school_holiday_tomorrow"]), (&json!(true), &json!(false)));
    let january = on("2027-01-04");
    assert_eq!((&january["days_to_school_holiday"], &january["name"], &january["day_off"]), (&json!(41), &Value::Null, &json!(false)));
    assert_eq!(on("2027-02-20")["days_to_school_holiday"], 0);

    let alsace = open("67").dates().unwrap().state(d("2026-12-26"));
    assert_eq!(alsace["public_holiday"], true);
}

#[test]
fn a_region_without_school_dates_says_nothing_of_them() {
    service();
    let s = open("FR-CO");
    let state = testing::check(&s, include_str!("../manifest.json"))[DAY].clone();
    assert_eq!((&state["school_holiday"], &state["days_to_school_holiday"], &state["public_holiday"]), (&Value::Null, &Value::Null, &json!(false)));
}

#[test]
fn other_countries_and_unknown_regions() {
    service();
    assert_eq!(open("BE-FR").dates().unwrap().state(d("2026-12-21"))["name"], "Vacances d'hiver (Noël)");
    assert!(matches!(open("FR-XX").describe(), Err(Error::Invalid(_))));
    assert!(<Holidays as Driver>::open(json!({"region": "Annecy"}), None).is_err());
}

#[test]
fn the_dates_hold_without_the_service_and_the_day_turns_at_midnight() {
    service();
    let s = open("74");
    s.read().unwrap();
    let asked = testing::requests().len();
    // 23:30 then 00:30 in France: the same dates, another day.
    testing::set_now(at("2026-12-24") + 11 * 3600 + 1800);
    assert_eq!(s.read().unwrap()[0].1["public_holiday"], false);
    testing::set_now(at("2026-12-24") + 12 * 3600 + 1800);
    assert_eq!(s.read().unwrap()[0].1["public_holiday"], true);
    assert_eq!(testing::requests().len(), asked, "not asked again");
    // The service away for a month; after a restart, from the store.
    for path in ["/Subdivisions", "/PublicHolidays", "/SchoolHolidays"] {
        testing::answer("GET", path, 503, b"".to_vec());
    }
    testing::set_now(at("2027-02-15"));
    assert_eq!(open("74").read().unwrap()[0].1["school_holiday"], true);
    // Another region typed: not the dates of the former one.
    assert!(open("67").read().is_err());
}
