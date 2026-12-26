use super::*;
use breezone_module_sdk::{serde_json, testing};
use std::{cell::RefCell, rc::Rc};

const MANIFEST: &str = include_str!("../manifest.json");

fn bench() -> Rc<RefCell<Vec<Value>>> {
    testing::reset();
    testing::set_now(1_767_225_600 + 40 * 86_400); // 2026-02-10
    testing::account("frisquet", &json!({"email": "someone@example.org", "password": "secret"}));
    testing::respond("POST", "/authentifications?app_id=", |_, body| {
        let good = String::from_utf8_lossy(body).contains("email=someone%40example.org&password=secret");
        let v = json!({"token": "t1", "utilisateur": {"sites": [{"identifiant_chaudiere": "123456", "nom": "Maison"}]}});
        host::Answer { status: if good { 200 } else { 422 }, headers: vec![], body: v.to_string().into_bytes() }
    });
    testing::answer_json(
        "GET",
        "/sites/123456?token=t1",
        &json!({
            "identifiant_chaudiere": "123456", "produit": {"chaudiere": "Hydromotrix", "gamme": "Condensation", "puissance": "25 kW"},
            "zones": [{"numero": 1, "nom": "Rez-de-chaussée", "boost_disponible": true, "carac_zone": {"MODE": 7, "SELECTEUR": 5, "TAMB": 185, "CAMB": 190, "CONS_RED": 190, "CONS_CONF": 210, "CONS_HG": 80, "DERO": true, "ACTIVITE_BOOST": false}}],
            "ecs": {"MODE_ECS": {"id": 2}}, "modes_ecs": [{"id": 1, "nom": "Max"}, {"id": 2, "nom": "Eco \u{e001}"}, {"id": 3, "nom": "Eco+"}, {"id": 5, "nom": "Stop"}],
            "environnement": {"T_EXT": 62}, "alarmes": [{"nom": "Manque d'eau"}]
        }),
    );
    testing::answer_json(
        "GET",
        "/conso?types[]=CHF&types[]=SAN&token=t1",
        &json!({"CHF": [{"annee": 2026, "mois": 1, "valeur": 900}, {"annee": 2026, "mois": 2, "valeur": 250}, {"annee": 2025, "mois": 2, "valeur": 700}]}),
    );
    let sent = Rc::new(RefCell::new(vec![]));
    let log = Rc::clone(&sent);
    testing::respond("POST", "/ordres/123456?token=t1", move |_, body| {
        log.borrow_mut().push(serde_json::from_slice(body).unwrap());
        host::Answer { status: 200, headers: vec![], body: vec![] }
    });
    sent
}

#[test]
fn a_boiler_is_read() {
    bench();
    let s = testing::check(&testing::open::<Frisquet>(json!({}), None), MANIFEST);
    let z = &s["123456/z1"];
    assert_eq!((&z["on"], &z["mode"], &z["room_temp"], &z["setpoint"], &z["demand"]), (&json!(true), &json!("auto"), &json!(18.5), &json!(19.0), &json!(true)));
    assert_eq!((&s["123456/z1/mode"]["value"], &s["123456/z1/boost"]["on"]), (&json!("Programme"), &json!(false)));
    assert_eq!((&s["123456/water"]["value"], &s["123456/water"]["options"]), (&json!("Éco, programme"), &json!(["Max", "Éco, programme", "Eco+", "Arrêt"])));
    assert_eq!((&s["123456/outdoor"]["temperature"], &s["123456/alarm"]["text"]), (&json!(6.2), &json!("Manque d'eau")));
    assert_eq!((&s["123456/gas/CHF/month"]["value"], &s["123456/gas/CHF/year"]["value"]), (&json!(250.0), &json!(1150.0)));
}

#[test]
fn a_boiler_is_commanded() {
    let sent = bench();
    let f = testing::open::<Frisquet>(json!({}), None);
    let act = |r: &str, t: &str, a: &str, p: Value| f.act(r, t, a, &p.as_object().unwrap().clone());
    act("123456/z1", "climate.zone", "set", json!({"setpoint": 19.3})).unwrap();
    act("123456/z1", "climate.zone", "set", json!({"mode": "heating", "setpoint": 21})).unwrap();
    act("123456/z1/mode", "generic.select", "set", json!({"value": "Programme"})).unwrap();
    act("123456/z1/boost", "generic.switch", "set", json!({"on": true})).unwrap();
    act("123456/water", "generic.select", "set", json!({"value": "Arrêt"})).unwrap();
    assert!(act("123456/z1", "climate.zone", "set", json!({"mode": "cooling"})).is_err());
    assert!(act("999/z1", "climate.zone", "set", json!({"on": true})).is_err());
    let order = |k: &str, v: &str| json!({"cle": k, "valeur": v});
    assert_eq!(
        *sent.borrow(),
        [
            json!([order("CONS_RED_Z1", "195")]),
            json!([order("SELECTEUR_Z1", "6")]),
            json!([order("CONS_CONF_Z1", "210")]),
            json!([order("SELECTEUR_Z1", "5"), order("MODE_DERO", "0")]),
            json!([order("ACTIVITE_BOOST_Z1", "1")]),
            json!([order("MODE_ECS", "5")]),
        ]
    );
    // What was asked is shown while the boiler has not taken it.
    let s = testing::check(&f, MANIFEST);
    assert_eq!((&s["123456/water"]["value"], &s["123456/z1/boost"]["on"]), (&json!("Arrêt"), &json!(true)));
}

#[test]
fn the_account_is_checked() {
    bench();
    Account::check().unwrap();
    assert_eq!(host::account("frisquet").unwrap()["shown"], json!({"devices": ["Maison"]}));
    testing::account("frisquet", &json!({"email": "someone@example.org", "password": "other"}));
    assert!(matches!(Account::check(), Err(Error::Invalid(e)) if e.contains("password")));
    // A refusal is said again without insisting, until the account is checked again.
    let refused = || matches!(testing::open::<Frisquet>(json!({}), None).read(), Err(Error::Invalid(e)) if e.contains("password"));
    assert!(refused());
    let asked = testing::requests().len();
    assert!(refused());
    assert_eq!(testing::requests().len(), asked);
    assert!(Account::check().is_err());
    assert!(testing::requests().len() > asked);
}
