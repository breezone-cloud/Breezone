#![allow(clippy::unwrap_used, reason = "tests")]
use super::*;
use breezone_module_sdk::testing;

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

/// This hour (winter) in France.
fn at(day: &str, hour: i64) -> i64 {
    d(day).and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp() + (hour - 1) * 3600
}

/// The days a rule holds, among those of a stretch.
fn held(text: &str, from: &str, count: u64) -> Vec<String> {
    let rules = hours::parse(text).unwrap_or_else(|| panic!("{text}"));
    (0..count).map(|n| d(from) + Days::new(n)).filter(|x| rules.iter().any(|r| r.holds(*x))).map(|x| x.to_string()).collect()
}

fn typed_days(text: &str, from: &str, count: u64) -> Vec<String> {
    let rules = typed::parse(text).unwrap_or_else(|| panic!("{text}"));
    (0..count).map(|n| d(from) + Days::new(n)).filter(|x| rules.iter().any(|r| r.holds(*x))).map(|x| x.to_string()).collect()
}

#[test]
fn the_hours_of_publidata_are_read() {
    // Written as in its answers of December 2026.
    let from = "2026-12-28"; // a Monday, week 53
    assert_eq!(held("Mo,We,Fr 06:00-23:59", from, 7), ["2026-12-28", "2026-12-30", "2027-01-01"]);
    assert_eq!(held("week 2-52/2 Mo 12:00-17:00", from, 40), ["2027-01-11", "2027-01-25"]);
    assert_eq!(held("week 1-17,19-52 Mo", from, 14), ["2027-01-04"]);
    assert_eq!(held("week 4,10,15-50/5 Fr 05:00-13:00", from, 120), ["2027-01-29", "2027-03-12", "2027-04-16"]);
    assert_eq!(held("Th[2] 06:00-23:59", from, 60), ["2027-01-14", "2027-02-11"]);
    assert_eq!(held("Feb,May,Aug,Nov Th[4]", from, 160), ["2027-02-25", "2027-05-27"]);
    assert_eq!(held("Mo[-1]", from, 40), ["2026-12-28", "2027-01-25"]);
    assert_eq!(held("2026 Dec 28 00:00-23:59", from, 400), ["2026-12-28"]);
    assert_eq!(held("2027 Jan,Apr Tu[1]", from, 500), ["2027-01-05", "2027-04-06"]);
    assert_eq!(held("2026-2027 Dec: We[2,4]", from, 400), ["2027-12-08", "2027-12-22"]);
    assert_eq!(held("2026,2027 week 1 Tu", from, 400), ["2027-01-05"]);
    assert_eq!(held("2024 Jan 01-2027 Jan 12 week 01-53/2 Mo", from, 40), ["2026-12-28", "2027-01-04"]);
    assert_eq!(held("2025 Jan 17,2027 Jan 15,2028 Jan 14 06:00-23:59", from, 60), ["2027-01-15"]);
    assert_eq!(held("Jan 04-31 Th 05:00-13:00", from, 60), ["2027-01-07", "2027-01-14", "2027-01-21", "2027-01-28"]);
    assert_eq!(held("Apr-Nov Sa[2] 13:00-19:00", from, 140), ["2027-04-10", "2027-05-08"]);
    assert_eq!(held("Dec 30-Jan 02 off \"Closed; until 8:00\"".split(';').next().unwrap(), from, 10).len(), 4);
    assert_eq!(held("Mo-We", from, 7).len(), 3);
    assert_eq!(hours::parse("Mo,Tu 18:00-24:00").unwrap()[0].start, Some(1080));
    assert_eq!(hours::parse("We 9:00-12:00,14:00-18:00").unwrap()[0].start, Some(540));
    assert!(hours::parse("2022 Jan 01-2022 Nov 13 off").unwrap()[0].off);
    for not in ["", "PH off", "sunrise-sunset", "week", "Mo[", "week 60 Mo", "Mo 99:99", "du lundi au vendredi"] {
        assert_eq!(hours::parse(not), None, "{not}");
    }
}

#[test]
fn the_days_people_write_are_read() {
    let from = "2026-12-28";
    assert_eq!(typed_days("Lundi, jeudi", from, 7), ["2026-12-28", "2026-12-31"]);
    assert_eq!(typed_days("Le lundi, mercredi et vendredi", from, 7).len(), 3);
    assert_eq!(typed_days("Mardi - mercredi - vendredi", from, 7).len(), 3);
    assert_eq!(typed_days("du lundi au vendredi", from, 7).len(), 5);
    assert_eq!(typed_days("7 jours / 7", from, 7).len(), 7);
    assert_eq!(typed_days("Mercredi semaine paire", from, 21), ["2027-01-13"]);
    assert_eq!(typed_days("mercredis des semaines impaires", from, 14), ["2026-12-30", "2027-01-06"]);
    assert_eq!(typed_days("1er et 3e mardis du mois", from, 31), ["2027-01-05", "2027-01-19"]);
    assert_eq!(typed_days("dernier vendredi du mois", from, 35), ["2027-01-29"]);
    assert_eq!(typed_days("vendredi de novembre à janvier", from, 60).len(), 5);
    assert_eq!(typed_days("lundi ; 1er jeudi du mois", from, 14), ["2026-12-28", "2027-01-04", "2027-01-07"]);
    assert_eq!(typed_days("05/01/2027, 2027-01-07 ; 09/01/27", from, 30), ["2027-01-05", "2027-01-07", "2027-01-09"]);
    assert_eq!(typed_days("Monday and Thursday, even weeks", from, 21), ["2027-01-11", "2027-01-14"]);
    assert_eq!(typed_days("miércoles semanas pares", from, 21), ["2027-01-13"]);
    // Half understood is not understood.
    for not in [
        "",
        "un jour sur deux",
        "semaines paires",
        "Jeudi d'un côté de la voie ; Vendredi de l'autre",
        "lundi toutes les 3 semaines",
        "mardi du 1er avril au 1er novembre",
        "05/13/2027",
        "en colonnes",
    ] {
        assert_eq!(typed::parse(not), None, "{not}");
    }
}

fn address(code: &str, city: &str, street: &str, number: &str, lon: f64, lat: f64) {
    testing::reset();
    testing::set_now(at("2026-12-23", 19));
    testing::answer_json(
        "GET",
        "https://data.geopf.fr/geocodage/search?q=",
        &json!({"features": [{"geometry": {"coordinates": [lon, lat]}, "properties": {
            "label": format!("{number} {street} {city}"), "score": 0.96, "housenumber": number, "id": format!("{code}_0770_0000{number}"), "citycode": code, "city": city,
            "type": "housenumber", "street": street
        }}]}),
    );
}

fn open(config: Value) -> Waste {
    testing::open(config, None)
}

fn next(w: &Waste, kind: &str) -> Vec<String> {
    w.collections().iter().find(|(k, _, _)| *k == kind).map(|(_, _, p)| p.iter().take(4).map(|p| p.day.to_string()).collect()).unwrap_or_default()
}

/// An answer of Publidata, shortened.
fn publidata() {
    let hit = |name: &str, kinds: &[&str], sector: &str, schedules: Vec<(&str, &str)>| {
        let schedules: Vec<Value> = schedules.into_iter().map(|(t, h)| json!({"schedule_type": t, "opening_hours": h})).collect();
        json!({"_source": {"name": name, "metas": {"garbage_types": kinds, "sectorization": sector}, "schedules": schedules}})
    };
    testing::answer_json(
        "GET",
        "https://api.publidata.io/v2/search?",
        &json!({"hits": {"hits": [
            hit("Secteur COL130 - OMR", &["omr"], "single", vec![
                ("regular", "Mo,We,Fr 06:00-23:59"), ("closing_exception", "2026 Dec 25 off"), ("exception", "2026 Dec 26 06:00-23:59")]),
            hit("Secteur PAV44 - OMR", &["omr"], "single", vec![("regular", "Mo 06:00-23:59")]),
            hit("Secteur EMB", &["emb", "jrm"], "single", vec![("regular", "Mo 18:00-24:00"), ("regular", "sunrise")]),
            hit("Collecte Sapins", &["sapin"], "multiple", vec![("regular", "Fr 06:00-12:00")]),
            hit("Collecte du verre - Camion - Démo", &["verre"], "single", vec![("week", "week 2-53/3 We 05:00-13:00")])
        ]}}),
    );
}

#[test]
fn the_operator_of_the_address_gives_the_days_and_their_shifts() {
    address("78481", "Le Pecq", "Rue de Paris", "1", 2.106669, 48.895732);
    publidata();
    let w = open(json!({"address": "1 rue de Paris, Le Pecq", "timezone": "Europe/Paris"}));
    let states = testing::check(&w, include_str!("../manifest.json"));
    let kinds: Vec<&str> = w.collections().iter().map(|(k, _, _)| *k).collect();
    assert_eq!(kinds, ["household", "recycling", "paper"], "neither the other sectors nor the demonstration");
    assert_eq!(next(&w, "household"), ["2026-12-23", "2026-12-26", "2026-12-28", "2026-12-30"], "not on Christmas Day, the day after");
    let household = &states["household"];
    assert_eq!((&household["busy"], &household["title"], &household["ends_in"]), (&json!(true), &json!("Ordures ménagères"), &json!(300)));
    assert_eq!((&household["next_at"], &household["next_in"]), (&json!("2026-12-26"), &json!(2 * 1440 + 300)));
    // In the evening: from its hour.
    assert_eq!((&states["recycling"]["next_at"], &states["recycling"]["busy"]), (&json!("2026-12-28 18:00"), &json!(false)));
    // The bins of a same day make one collection.
    testing::set_now(at("2026-12-27", 19));
    let all = &w.read().unwrap()[0];
    assert_eq!((all.0.as_str(), &all.1["next_title"], &all.1["next_in"]), (ALL, &json!("Ordures ménagères · Emballages et tri · Papiers"), &json!(300)));
    // Only the identifier of the address goes there.
    let asked = testing::requests();
    let asked = asked.iter().find(|r| r.contains("publidata")).unwrap();
    assert!(asked.contains("address_id=78481_0770_00001") && !asked.contains("lat=") && !asked.contains("Paris"), "{asked}");
}

#[test]
fn the_days_hold_without_the_operator_and_through_a_restart() {
    address("78481", "Le Pecq", "Rue de Paris", "1", 2.106669, 48.895732);
    publidata();
    let config = json!({"address": "1 rue de Paris, Le Pecq", "timezone": "Europe/Paris"});
    let w = open(config.clone());
    w.read().unwrap();
    let asked = testing::requests().len();
    w.read().unwrap();
    assert_eq!(testing::requests().len(), asked, "once a day");
    testing::answer("GET", "https://api.publidata.io", 503, b"".to_vec());
    testing::set_now(at("2027-01-20", 8));
    let w = open(config);
    w.read().unwrap();
    assert_eq!(next(&w, "household")[..2], ["2027-01-20", "2027-01-22"]);
    assert_eq!(testing::requests().iter().filter(|r| r.contains("geopf")).count(), 1, "the address is found once");
    // Too long without news; another address does not take the days of the former one.
    testing::set_now(at("2027-05-01", 8));
    assert!(w.read().is_err());
    assert!(open(json!({"address": "2 rue de Paris, Le Pecq"})).read().is_err());
}

#[test]
fn an_address_without_operator_asks_for_the_days() {
    address("23096", "Guéret", "Grande Rue", "1", 1.87, 46.17);
    testing::answer_json("GET", "https://api.publidata.io", &json!({"hits": {"hits": []}}));
    let Err(Error::Invalid(m)) = open(json!({"address": "1 Grande Rue, Guéret"})).describe() else { panic!("refused") };
    assert!(m.contains("indiquez les jours"), "{m}");
    // With days typed, the module works all the same.
    let w = open(json!({"address": "1 Grande Rue, Guéret", "household": "jeudi"}));
    assert_eq!(w.describe().unwrap().devices.len(), 2);
}

#[test]
fn days_typed_need_no_network_and_win_over_the_operator() {
    address("78481", "Le Pecq", "Rue de Paris", "1", 2.106669, 48.895732);
    publidata();
    let w = open(json!({"address": "1 rue de Paris, Le Pecq", "household": "mardi", "glass": "1er jeudi du mois"}));
    w.read().unwrap();
    assert_eq!(next(&w, "household")[0], "2026-12-29");
    assert_eq!((next(&w, "glass")[0].as_str(), next(&w, "recycling")[0].as_str()), ("2027-01-07", "2026-12-28"));

    testing::reset();
    testing::set_now(at("2026-12-23", 19));
    let w = open(json!({"household": "lundi, jeudi", "timezone": "Europe/Paris"}));
    let states = testing::check(&w, include_str!("../manifest.json"));
    assert_eq!((&states[ALL]["next_at"], &states[ALL]["next_in"]), (&json!("2026-12-24"), &json!(300)));
    assert!(testing::requests().is_empty());
    assert!(<Waste as Driver>::open(json!({}), None).is_err());
    assert!(<Waste as Driver>::open(json!({"household": "parfois"}), None).is_err());
}

#[test]
fn a_vague_address_is_refused() {
    testing::reset();
    testing::set_now(at("2026-12-23", 19));
    testing::answer_json(
        "GET",
        "https://data.geopf.fr",
        &json!({"features": [{"geometry": {"coordinates": [2.1, 48.8]}, "properties": {"label": "Le Pecq", "type": "municipality", "score": 0.97, "id": "78481"}}]}),
    );
    assert!(matches!(open(json!({"address": "Le Pecq"})).describe(), Err(Error::Invalid(_))));
}

#[test]
fn toulouse_takes_the_street_in_front() {
    address("31555", "Toulouse", "Rue de la Colombette", "10", 1.450873, 43.604472);
    let part = |street: &str, days: &str, north: f64| {
        json!({"libelle_voie": street, "infobulle_pdi": days, "geo_shape": {"type": "Feature", "geometry": {"type": "MultiLineString",
            "coordinates": [[[1.4504, 43.604472 + north], [1.4512, 43.604472 + north]]]}}})
    };
    testing::answer_json(
        "GET",
        "dechets-collecte-des-ordures-menageres/records",
        &json!({"results": [part("Boulevard Lazare Carnot", "Mardi", 0.00001), part("Rue de la Colombette", "Le lundi, mercredi et vendredi", 0.00003), part("Rue de la Colombette", "Jeudi", 0.0005)]}),
    );
    testing::answer_json("GET", "dechets-collecte-selective/records", &json!({"results": [part("Rue de la Colombette", "Jeudi semaine paire", 0.00003)]}));
    let w = open(json!({"address": "10 rue de la Colombette, Toulouse"}));
    w.read().unwrap();
    assert_eq!(next(&w, "household"), ["2026-12-23", "2026-12-25", "2026-12-28", "2026-12-30"]);
    assert_eq!(next(&w, "recycling")[0], "2026-12-24");
    assert!(w.describe().unwrap().model.starts_with("Toulouse"));
}

#[test]
fn lyon_joins_the_runs_of_a_round() {
    address("69383", "Lyon", "Rue Garibaldi", "1", 4.8522, 45.7535);
    let run = |kind: &str, day: &str, east: f64| {
        let mut p = json!({"typedechet": kind, "lundi": "Non", "mardi": "Non", "mercredi": "Non", "jeudi": "Non", "vendredi": "Non", "samedi": "Non"});
        p[day] = json!("Matin");
        json!({"geometry": {"type": "MultiLineString", "coordinates": [[[4.8522 + east, 45.753], [4.8522 + east, 45.754]]]}, "properties": p})
    };
    testing::answer_json(
        "GET",
        "https://data.grandlyon.com/geoserver/wfs?",
        &json!({"features": [run("Ordures Ménagères", "lundi", 0.0001), run("Ordures Ménagères", "jeudi", 0.00012), run("Ordures Ménagères", "mardi", 0.001), run("Collecte Sélective", "vendredi", 0.0001)]}),
    );
    let w = open(json!({"address": "1 rue Garibaldi, Lyon"}));
    w.read().unwrap();
    assert_eq!(next(&w, "household")[..2], ["2026-12-24", "2026-12-28"]);
    assert_eq!(next(&w, "recycling")[0], "2026-12-25");
}

#[test]
fn bordeaux_gives_the_area_of_the_address() {
    address("33063", "Bordeaux", "Cours Pasteur", "1", -0.5735, 44.8352);
    testing::answer_json("GET", "en_frcol_s/records", &json!({"results": [{"type": "OM", "jour_col": ["LUNDI", "MERCREDI"]}, {"type": "TRI", "jour_col": ["MARDI"]}]}));
    let w = open(json!({"address": "1 cours Pasteur, Bordeaux"}));
    w.read().unwrap();
    assert_eq!((next(&w, "household")[0].as_str(), next(&w, "recycling")[0].as_str()), ("2026-12-23", "2026-12-29"));
}

#[test]
fn nantes_tells_the_parts_of_a_street() {
    for (note, number, about) in [
        ("numéros pairs (impairs = st herblain)", 4, Some(true)),
        ("numéros pairs (impairs = st herblain)", 5, Some(false)),
        ("Du N°4 au n°12", 8, Some(true)),
        ("Du N°4 au n°12", 14, Some(false)),
        ("2,4,6,14,16,20", 5, Some(false)),
        ("90 et 108", 108, Some(true)),
        ("à partir du 30", 31, Some(true)),
        ("tous les numéros sauf 13 et 15", 13, None),
        ("Aucun changement", 3, None),
    ] {
        assert_eq!(operators::about(note, number), about, "{note} {number}");
    }
    let row = |note: Option<&str>, blue: &str, yellow: &str| json!({"libelle": "Rue de Strasbourg", "obs_prestation_collecte": note, "bleu_jour_collecte": blue, "jaune_jour_collecte": yellow});
    let days = |rows: Vec<Value>| {
        address("44109", "Nantes", "Rue de Strasbourg", "8", -1.55, 47.21);
        testing::answer_json("GET", "jours-collectes-dechets-nantes/records", &json!({"results": rows}));
        testing::answer_json("GET", "https://api.publidata.io", &json!({"hits": {"hits": []}}));
        let w = open(json!({"address": "8 rue de Strasbourg, Nantes"}));
        w.read().map(|_| (next(&w, "household").first().cloned().unwrap_or_default(), next(&w, "recycling").first().cloned().unwrap_or_default()))
    };
    let day = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(days(vec![row(None, "Mardi - mercredi - vendredi", "_TRI'SAC bacs -> voir Bac Bleu")]).unwrap(), day("2026-12-23", "2026-12-23"));
    assert_eq!(days(vec![row(Some("Du N°4 au n°12"), "Jeudi", "lundi"), row(None, "Mardi", "lundi")]).unwrap(), day("2026-12-24", "2026-12-28"));
    assert!(days(vec![row(None, "Jeudi", "lundi"), row(None, "Mardi", "lundi")]).is_err(), "no way to tell");
    assert!(days(vec![row(None, "en colonnes", "en colonnes")]).is_err());
}
