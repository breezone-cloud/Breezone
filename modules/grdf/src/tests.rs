use super::*;
use breezone_module_sdk::{testing, Header};

const MANIFEST: &str = include_str!("../manifest.json");
const METER: &str = "12345678901234";

fn answer(status: u16, headers: &[(&str, &str)], body: &str) -> host::Answer {
    host::Answer { status, headers: headers.iter().map(|(n, v)| Header { name: (*n).into(), value: (*v).into() }).collect(), body: body.as_bytes().to_vec() }
}

fn bench() {
    testing::reset();
    testing::set_now(1_776_754_800); // 2026-04-21
    testing::account("grdf", &json!({"email": "someone@example.org", "password": "secret"}));
    testing::respond("GET", "monespace.grdf.fr/", |_, _| answer(302, &[("Location", "https://connexion.grdf.fr/start")], ""));
    testing::respond("GET", "connexion.grdf.fr/start", |_, _| answer(200, &[], r#"<script>var x = {"stateToken":"02.id\x2Dabc\x2E9","y":1}</script>"#));
    testing::respond("POST", "idx/identify", |headers, body| {
        assert!(headers.iter().any(|(k, v)| *k == "Cookie" && v.contains("ln=someone@example.org")));
        assert_eq!(serde_json::from_slice::<Value>(body).unwrap()["stateHandle"], "02.id-abc.9");
        answer(200, &[], r#"{"stateHandle":"h2"}"#)
    });
    testing::respond("POST", "idx/challenge/answer", |_, body| {
        let good = serde_json::from_slice::<Value>(body).unwrap() == json!({"credentials": {"passcode": "secret"}, "stateHandle": "h2"});
        if good {
            answer(200, &[], r#"{"success":{"href":"https://connexion.grdf.fr/done"}}"#)
        } else {
            answer(401, &[], r#"{"messages":{}}"#)
        }
    });
    testing::respond("GET", "connexion.grdf.fr/done", |_, _| answer(302, &[("Location", "https://monespace.grdf.fr/client/in")], ""));
    testing::respond("GET", "monespace.grdf.fr/client/in", |_, _| answer(200, &[("Set-Cookie", "auth_token=jwt; Path=/")], ""));
    testing::respond("GET", "/api/e-conso/pce", |headers, _| {
        assert!(headers.iter().any(|(k, v)| *k == "Cookie" && v.contains("auth_token=jwt")));
        answer(200, &[("Content-Type", "application/json")], &json!([{"idObject": METER, "alias": "Maison"}]).to_string())
    });
    testing::respond("GET", "/api/e-conso/pce/consommation/informatives", |_, _| {
        let r = |day: &str, kwh: f64, m3: f64, index: i64| json!({"journeeGaziere": day, "energieConsomme": kwh, "volumeBrutConsomme": m3, "indexFin": index, "qualificationReleve": "Mesuré"});
        let mut all = vec![
            r("2026-04-19", 22.5, 2.0, 1012),
            r("2026-04-18", 30.0, 2.7, 1010),
            r("2025-04-01", 40.0, 3.6, 500),
            r("2025-04-19", 10.0, 0.9, 520),
            r("2025-04-20", 99.0, 8.9, 529),
            r("2026-01-02", 100.0, 9.0, 900),
        ];
        all.push(json!({"journeeGaziere": "2026-04-20", "qualificationReleve": "Absence de Données", "energieConsomme": 0}));
        answer(200, &[("Content-Type", "application/json")], &json!({METER: {"idPce": METER, "releves": all}}).to_string())
    });
}

#[test]
fn the_gas_is_read_once_and_kept() {
    bench();
    let s = testing::check(&testing::open::<Grdf>(json!({}), None), MANIFEST);
    let v = |k: &str| s[&format!("{METER}/{k}")].clone();
    assert_eq!((&v("day")["value"], &v("month")["value"], &v("year")["value"]), (&json!(22.5), &json!(52.5), &json!(152.5)));
    assert_eq!((&v("month_before")["value"], &v("index")["value"], &v("date")["text"]), (&json!(50.0), &json!(1012.0), &json!("19/04/2026")));
    let calls = testing::requests().len();
    testing::set_now(1_776_754_800 + 3600);
    testing::open::<Grdf>(json!({}), None).read().unwrap();
    assert_eq!(testing::requests().len(), calls);
    // A site down leaves what was read, and is not asked again at once.
    testing::set_now(1_776_754_800 + 7 * 3600);
    testing::respond("GET", "monespace.grdf.fr/", |_, _| answer(503, &[], ""));
    let g = testing::open::<Grdf>(json!({}), None);
    assert_eq!(g.read().unwrap().len(), 7);
    let calls = testing::requests().len();
    g.read().unwrap();
    assert_eq!(testing::requests().len(), calls);
}

#[test]
fn the_account_is_checked() {
    bench();
    Account::check().unwrap();
    assert_eq!(host::account("grdf").unwrap()["shown"], json!({"devices": ["Maison"]}));
    testing::account("grdf", &json!({"email": "someone@example.org", "password": "other"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("password")));
}

#[test]
fn a_refusal_is_not_insisted_upon() {
    bench();
    testing::account("grdf", &json!({"email": "someone@example.org", "password": "other"}));
    let refused = || matches!(testing::open::<Grdf>(json!({}), None).read(), Err(Error::Invalid(e)) if e.contains("password"));
    assert!(refused());
    let asked = testing::requests().len();
    assert!(refused());
    assert_eq!(testing::requests().len(), asked);
    // Another password is tried at once.
    host::account_update(&json!({"password": "secret"})).unwrap();
    Account::check().unwrap();
    assert_eq!(testing::open::<Grdf>(json!({}), None).read().unwrap().len(), 7);
    // The site down at the first reading.
    bench();
    testing::respond("GET", "monespace.grdf.fr/", |_, _| answer(503, &[], ""));
    let down = || matches!(testing::open::<Grdf>(json!({}), None).read(), Err(Error::Unreachable(_)));
    assert!(down());
    let asked = testing::requests().len();
    assert!(down());
    assert_eq!(testing::requests().len(), asked);
}
