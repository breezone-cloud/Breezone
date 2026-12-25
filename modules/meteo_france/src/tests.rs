use super::*;
use breezone_module_sdk::testing;

const MANIFEST: &str = include_str!("../manifest.json");
const NOW: i64 = 1_800_000_000;

fn place(lat: &str, dept: &str, rain: i64, steps: &[(i64, i64)]) {
    testing::answer_json("GET", &format!("{API}/forecast?lat={lat}"), &json!({"position": {"dept": dept, "rain_product_available": rain}}));
    let steps: Vec<Value> = steps.iter().map(|(m, r)| json!({"dt": NOW + m * 60, "rain": r})).collect();
    testing::answer_json("GET", &format!("{API}/rain?lat={lat}"), &json!({"forecast": steps}));
}

fn vigilance(dept: &str, colour: i64, items: Value) {
    testing::answer_json("GET", &format!("{API}/v3/warning/full?domain={dept}"), &json!({"color_max": colour, "phenomenons_items": items}));
}

fn source(lat: f64) -> MeteoFrance {
    testing::open(json!({"latitude": lat, "longitude": 2.0}), None)
}

#[test]
fn the_rain_and_the_warnings() {
    testing::reset();
    testing::set_now(NOW);
    place("48.0000", "75", 1, &[(-10, 3), (-2, 1), (3, 1), (13, 2), (23, 4), (70, 1)]);
    vigilance("75", 3, json!([{"phenomenon_id": "3", "phenomenon_max_color_id": 3}, {"phenomenon_id": 1, "phenomenon_max_color_id": 2}]));
    let s = testing::check(&source(48.0), MANIFEST);
    assert_eq!((s["rain"]["code"].clone(), s["rain_text"]["text"].clone()), (json!("yes"), json!("Pluie forte dans 13 min")), "the rain of before is over");
    assert_eq!((s["warning"]["text"].clone(), s["warning_level"]["value"].clone()), (json!("Orange : orages"), json!(3)));
    assert_eq!(told(rain(&json!({"forecast": [{"dt": NOW - 120, "rain": 2}]}), NOW)), "Pluie faible en ce moment");
    assert_eq!(told(rain(&json!({"forecast": [{"dt": NOW + 4000, "rain": 2}]}), NOW)), "Pas de pluie dans l'heure");
}

#[test]
fn each_installation_has_its_own_place() {
    testing::reset();
    testing::set_now(NOW);
    place("48.0000", "75", 1, &[(0, 2)]);
    place("16.2000", "971", 0, &[]);
    vigilance("75", 1, json!([]));
    vigilance("971", 2, json!([{"phenomenon_id": 9, "phenomenon_max_color_id": 2}]));
    let (a, b) = (testing::check(&source(48.0), MANIFEST), testing::check(&source(16.2), MANIFEST));
    assert_eq!((a["warning"]["text"].clone(), a.len()), (json!("Vert"), 4));
    assert_eq!((b["warning"]["text"].clone(), b.len()), (json!("Jaune : vagues-submersion"), 2), "its rain is not forecast");
    // Out of France.
    testing::answer("GET", &format!("{API}/forecast?lat=-33.0000"), 404, "");
    assert!(matches!(source(-33.0).describe(), Err(Error::Invalid(m)) if m.contains("ne couvre pas")));
}
