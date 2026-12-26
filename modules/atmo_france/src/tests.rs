use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");

fn bench(place: &str) {
    testing::reset();
    testing::set_now(1_776_754_800); // 2026-04-21 07:00 UTC
    testing::account("atmo_france", &json!({"username": "someone", "password": "secret", "place": place}));
    testing::answer_json(
        "GET",
        "geo.api.gouv.fr/communes",
        &json!([{"nom": "Petite", "code": "71002", "codeEpci": "200", "codeDepartement": "71", "population": 300}, {"nom": "Mâcon", "code": "71270", "codeEpci": "200070308", "codeDepartement": "71", "population": 34000}]),
    );
    testing::answer_json("POST", "/api/login", &json!({"token": "jwt"}));
    let features = |rows: Value| json!({"type": "FeatureCollection", "features": rows.as_array().unwrap().iter().map(|r| json!({"properties": r})).collect::<Vec<_>>()});
    testing::answer_json(
        "GET",
        "/api/data/112/",
        &features(json!([
            {"code_zone": "200070308", "date_ech": "2026-04-21", "date_maj": "2026/04/20 11:00", "code_qual": 4, "code_no2": 1, "code_o3": 4},
            {"code_zone": "71270", "date_ech": "2026-04-21", "date_maj": "2026/04/20 11:00", "code_qual": 2, "code_no2": 1, "code_o3": 2, "code_pm10": 1, "code_pm25": 2, "code_so2": 0},
            {"code_zone": "71270", "date_ech": "2026-04-21", "date_maj": "2026/04/21 05:00", "code_qual": 3, "code_no2": 1, "code_o3": 3, "code_pm10": 1, "code_pm25": 2, "code_so2": 0},
            {"code_zone": 200_070_308, "date_ech": "2026-04-22", "code_qual": 7}])),
    );
    testing::answer_json("GET", "/api/data/122/", &features(json!([{"code_zone": "71270", "date_ech": "2026-04-21", "code_qual": 4, "code_boul": 4, "code_gram": 2}])));
    testing::answer_json(
        "GET",
        "/api/data/114/",
        &features(
            json!([{"code_zone": "71", "date_ech": "2026-04-21", "etat": "PAS DE DEPASSEMENT", "lib_pol": "NO2"}, {"code_zone": "71", "date_ech": "2026-04-21", "etat": "ALERTE SUR PERSISTANCE", "lib_pol": "PM10"}]),
        ),
    );
}

#[test]
fn the_air_of_the_day_is_read() {
    bench("71000");
    let s = testing::check(&testing::open::<Atmo>(json!({}), None), MANIFEST);
    assert_eq!((&s["air"]["value"], &s["air"]["text"]), (&json!(3), &json!("Dégradé")));
    assert_eq!((s["air/tomorrow"].get("value"), &s["air/tomorrow"]["text"]), (None, &json!("Événement particulier")));
    assert_eq!((&s["air/o3"]["value"], &s["air/so2"]["text"]), (&json!(3), &json!("Indisponible")));
    assert_eq!((&s["pollen"]["text"], &s["pollen/boul"]["value"]), (&json!("Élevé"), &json!(4)));
    assert_eq!(s["episode"]["text"], "Alerte sur persistance (PM10)");
    assert!(!s.contains_key("pollen/tomorrow"));
    // Everything was read once.
    assert_eq!(testing::requests().iter().filter(|r| r.contains("/api/data/")).count(), 3);
}

#[test]
fn the_account_and_its_place_are_checked() {
    bench("Mâcon 71000");
    Account::check().unwrap();
    assert!(testing::requests()[0].contains("codePostal=71000&nom=M%C3%A2con"));
    testing::answer_json("GET", "geo.api.gouv.fr/communes", &json!([]));
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("commune")));
    bench("71000");
    testing::answer("POST", "/api/login", 401, "{}");
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("password")));
}
