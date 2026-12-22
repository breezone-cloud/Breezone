//! Where an address is, looked up when someone asks for it (never while they type): in France by the
//! Géoplateforme of the State, elsewhere by Photon (OpenStreetMap). Neither needs a key. The address
//! is not kept: only the point it leads to is, and the name of its city.

use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, PartialEq, Serialize)]
pub struct Found {
    /// The address in full.
    pub label: String,
    /// Its city, as an installation names it ("Annecy, Haute-Savoie").
    pub city: String,
    pub latitude: f64,
    pub longitude: f64,
    /// A street or a building; `false`: a whole city.
    pub exact: bool,
}

/// The places `query` may be, the likeliest first.
pub async fn search(query: &str, country: &str) -> reqwest::Result<Vec<Found>> {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(10)).user_agent("Breezone").build()?;
    let french = country == "FR";
    let request = if french {
        http.get("https://data.geopf.fr/geocodage/search").query(&[("q", query), ("limit", "5")])
    } else {
        http.get("https://photon.komoot.io/api/").query(&[("q", query), ("countrycode", country), ("lang", "fr"), ("limit", "5")])
    };
    let answer: Value = request.send().await?.error_for_status()?.json().await?;
    Ok(if french { from_geoplateforme(&answer) } else { from_photon(&answer) })
}

fn features(answer: &Value) -> impl Iterator<Item = (&Value, f64, f64)> {
    answer["features"].as_array().into_iter().flatten().filter_map(|f| {
        let at = &f["geometry"]["coordinates"];
        Some((&f["properties"], at[1].as_f64()?, at[0].as_f64()?))
    })
}

fn city_in(city: &str, area: Option<&str>) -> String {
    match area.map(str::trim).filter(|a| !a.is_empty() && *a != city) {
        Some(area) => format!("{city}, {area}"),
        None => city.to_string(),
    }
}

fn from_geoplateforme(answer: &Value) -> Vec<Found> {
    let mut best = None;
    features(answer)
        .filter_map(|(p, latitude, longitude)| {
            // It always answers something: what is far less likely than the first is left out.
            let score = p["score"].as_f64()?;
            if score < *best.get_or_insert(score) - 0.15 {
                return None;
            }
            // "74, Haute-Savoie, Auvergne-Rhône-Alpes"
            let area = p["context"].as_str().and_then(|c| c.split(',').nth(1));
            let kind = p["type"].as_str()?;
            let city = city_in(p["city"].as_str()?, area);
            let label = if kind == "municipality" { city.clone() } else { p["label"].as_str()?.to_string() };
            // A hamlet is no more a building than a city is.
            Some(Found { label, city, latitude, longitude, exact: matches!(kind, "housenumber" | "street") })
        })
        .collect()
}

fn from_photon(answer: &Value) -> Vec<Found> {
    let mut list: Vec<Found> = vec![];
    for (p, latitude, longitude) in features(answer) {
        let text = |k: &str| p[k].as_str().filter(|v| !v.is_empty());
        let exact = matches!(text("type"), Some("house" | "street"));
        let Some(city) = text("city").or(text("name")) else { continue };
        let city = city_in(city, text("county").or(text("state")));
        let label = if exact {
            let street = text("street").or(text("name")).unwrap_or_default();
            let street = [Some(street), text("housenumber")].into_iter().flatten().collect::<Vec<_>>().join(" ");
            let town = [text("postcode"), text("city")].into_iter().flatten().collect::<Vec<_>>().join(" ");
            [street, town].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
        } else {
            city.clone()
        };
        // A city comes both as a place and as its boundary.
        if !list.iter().any(|f| f.label == label) {
            list.push(Found { label, city, latitude, longitude, exact });
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn feature(at: [f64; 2], properties: &Value) -> Value {
        json!({"geometry": {"coordinates": at}, "properties": properties})
    }

    #[test]
    fn a_french_address_and_a_french_city() {
        let context = "74, Haute-Savoie, Auvergne-Rhône-Alpes";
        let address = |label: &str, score: f64| feature([6.12, 45.9], &json!({"label": label, "score": score, "city": "Annecy", "context": context, "type": "housenumber"}));
        let found = from_geoplateforme(&json!({"features": [
            address("1bis Rue de la Paix 74000 Annecy", 0.9), address("1 Rue de la Paix 74000 Annecy", 0.8), address("Avenue de la Plaine 74000 Annecy", 0.5)
        ]}));
        assert_eq!(found.len(), 2, "the unlikely one is left out");
        assert_eq!(found[0], Found { label: "1bis Rue de la Paix 74000 Annecy".into(), city: "Annecy, Haute-Savoie".into(), latitude: 45.9, longitude: 6.12, exact: true });

        let city = from_geoplateforme(
            &json!({"features": [feature([6.12, 45.9], &json!({"label": "Annecy", "score": 0.95, "city": "Annecy", "context": context, "type": "municipality"}))]}),
        );
        assert_eq!((city[0].label.as_str(), city[0].exact), ("Annecy, Haute-Savoie", false));
        let hamlet = from_geoplateforme(
            &json!({"features": [feature([6.87, 45.92], &json!({"label": "Chamonix 74400 Chamonix-Mont-Blanc", "score": 0.9, "city": "Chamonix-Mont-Blanc", "context": context, "type": "locality"}))]}),
        );
        assert_eq!((hamlet[0].label.as_str(), hamlet[0].exact), ("Chamonix 74400 Chamonix-Mont-Blanc", false));
        assert!(from_geoplateforme(&json!({"features": []})).is_empty());
    }

    #[test]
    fn an_address_and_a_city_elsewhere() {
        let found = from_photon(&json!({"features": [
            feature([4.36, 50.84], &json!({"type": "house", "housenumber": "16", "street": "Rue de la Loi", "city": "Bruxelles", "county": "Bruxelles-Capitale", "postcode": "1000"})),
            feature([4.35, 50.84], &json!({"type": "city", "name": "Bruxelles", "county": "Bruxelles-Capitale"})),
            feature([4.35, 50.85], &json!({"type": "other", "name": "Bruxelles", "city": "Bruxelles", "county": "Bruxelles-Capitale"})),
        ]}));
        let shown: Vec<_> = found.iter().map(|f| (f.label.as_str(), f.city.as_str(), f.exact)).collect();
        assert_eq!(shown, [("Rue de la Loi 16, 1000 Bruxelles", "Bruxelles, Bruxelles-Capitale", true), ("Bruxelles, Bruxelles-Capitale", "Bruxelles, Bruxelles-Capitale", false)]);
    }
}
