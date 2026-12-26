//! Who collects at an address, and when. Everything is public and without a key:
//!
//!   GET data.geopf.fr/geocodage/search?q&limit=1 → the address, its identifier and its place (France)
//!   GET api.publidata.io/v2/search?…&address_id  → the collections of the address, for some twenty
//!     French areas (Le Havre, Lille, Nancy, Orléans, Tours, Versailles…): `schedules[]`, see hours.rs
//!   Toulouse, Bordeaux, Lyon and Nantes publish their rounds as open data.
//!
//! Only the identifier of the address goes to Publidata, and its place or its street to the towns.

use crate::{hours, plain, typed};
use breezone_module_sdk::{host, json, Error, Result, Value};
use chrono::NaiveDate;

/// The bins, by the reference of their device.
pub const KINDS: [(&str, &str); 9] = [
    ("household", "Ordures ménagères"),
    ("recycling", "Emballages et tri"),
    ("glass", "Verre"),
    ("bio", "Biodéchets"),
    ("green", "Déchets verts"),
    ("paper", "Papiers"),
    ("bulky", "Encombrants"),
    ("electric", "Appareils électriques"),
    ("tree", "Sapins de Noël"),
];

/// A collection from noon on: the bin goes out the same day.
const AFTERNOON: u16 = 12 * 60;

/// One collection: its bin, its day, and its hour when it is in the afternoon or the evening.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pickup {
    pub day: NaiveDate,
    pub kind: &'static str,
    pub from: Option<u16>,
}

/// An address found.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub label: String,
    id: String,
    city: String,
    code: String,
    street: String,
    number: Option<u32>,
    lon: f64,
    lat: f64,
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn get(host_name: &str, path: &str, query: &[(&str, &str)]) -> Result<Value> {
    let query: Vec<String> = query.iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect();
    let a = host::request("GET", &format!("https://{host_name}/{path}?{}", query.join("&")), &[("Accept", "application/json")], None, 30_000)?;
    match a.status {
        200..=299 => a.json(),
        s => Err(Error::Unreachable(format!("collecte des déchets : {host_name} répond {s}"))),
    }
}

impl Place {
    pub fn find(address: &str) -> Result<Self> {
        let v = get("data.geopf.fr", "geocodage/search", &[("q", address), ("limit", "1")])?;
        let f = &v["features"][0];
        let (p, at) = (&f["properties"], &f["geometry"]["coordinates"]);
        let text = |k: &str| p[k].as_str().unwrap_or_default().to_string();
        let exact = matches!(p["type"].as_str(), Some("housenumber" | "street")) && p["score"].as_f64().unwrap_or(0.0) >= 0.5;
        match (at[0].as_f64(), at[1].as_f64()) {
            (Some(lon), Some(lat)) if exact => Ok(Self {
                label: text("label"),
                id: text("id"),
                city: text("city"),
                code: text("citycode"),
                street: p["street"].as_str().or(p["name"].as_str()).unwrap_or_default().into(),
                number: p["housenumber"].as_str().and_then(|n| n.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()),
                lon,
                lat,
            }),
            _ => Err(Error::Invalid("collecte des déchets : adresse introuvable ; indiquez le numéro, la rue et la commune".into())),
        }
    }

    pub fn to_value(&self) -> Value {
        json!({"label": self.label, "id": self.id, "city": self.city, "code": self.code, "street": self.street, "number": self.number, "lon": self.lon, "lat": self.lat})
    }

    pub fn of(v: &Value) -> Option<Self> {
        let text = |k: &str| v[k].as_str().map(str::to_string);
        Some(Self {
            label: text("label")?,
            id: text("id")?,
            city: text("city")?,
            code: text("code")?,
            street: text("street")?,
            number: v["number"].as_u64().map(|n| n as u32),
            lon: v["lon"].as_f64()?,
            lat: v["lat"].as_f64()?,
        })
    }

    /// Metres from the place to the closest point of the lines of a GeoJSON geometry.
    fn distance(&self, shape: &Value) -> Option<f64> {
        let (kx, ky) = (111_320.0 * self.lat.to_radians().cos(), 110_540.0);
        let point = |v: &Value| Some(((v[0].as_f64()? - self.lon) * kx, (v[1].as_f64()? - self.lat) * ky));
        let line = |v: &Value| {
            let points: Vec<_> = v.as_array()?.iter().filter_map(point).collect();
            let to = |(a, b): ((f64, f64), (f64, f64))| {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let long = dx * dx + dy * dy;
                let t = if long > 0.0 { (-(a.0 * dx + a.1 * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
                (a.0 + t * dx).hypot(a.1 + t * dy)
            };
            points.iter().copied().zip(points.iter().skip(1).copied()).map(to).min_by(f64::total_cmp)
        };
        let geometry = if shape["geometry"].is_object() { &shape["geometry"] } else { shape };
        let c = &geometry["coordinates"];
        match geometry["type"].as_str()? {
            "LineString" => line(c),
            "MultiLineString" => c.as_array()?.iter().filter_map(line).min_by(f64::total_cmp),
            _ => None,
        }
    }

    /// What passes in front of the address: the closest, and all that is as close. The runs of a
    /// round (one a day) follow the same streets.
    fn in_front<'a>(&self, list: impl Iterator<Item = (&'a Value, &'a Value)>) -> Vec<&'a Value> {
        let all: Vec<(f64, &Value)> = list.filter_map(|(shape, v)| Some((self.distance(shape)?, v))).collect();
        let near = all.iter().map(|(d, _)| *d).min_by(f64::total_cmp).unwrap_or(f64::MAX);
        all.into_iter().filter(|(d, _)| *d <= 80.0 && *d <= near + 5.0).map(|(_, v)| v).collect()
    }
}

/// The collections of an address on these days, and who tells them.
pub struct Calendar {
    pub operator: &'static str,
    pub pickups: Vec<Pickup>,
}

/// Asks a town for the days of an address: none when it is not one of its own.
type Town = fn(&Place) -> Result<Vec<Told>>;

/// `None`: no operator known publishes its days for this address.
pub fn calendar(place: &Place, days: &[NaiveDate]) -> Result<Option<Calendar>> {
    let town: Option<(&'static str, Town)> = match place.code.get(..2) {
        Some("31") => Some(("Toulouse Métropole", toulouse)),
        Some("33") => Some(("Bordeaux Métropole", bordeaux)),
        Some("69") => Some(("Métropole de Lyon", lyon)),
        Some("44") => Some(("Nantes Métropole", nantes)),
        _ => None,
    };
    if let Some((operator, ask)) = town {
        let told = ask(place)?;
        if !told.is_empty() {
            let on = |(kind, rules): &Told| days.iter().filter(|d| rules.iter().any(|r| r.holds(**d))).map(|d| Pickup { day: *d, kind, from: None }).collect::<Vec<_>>();
            return Ok(Some(Calendar { operator, pickups: told.iter().flat_map(on).collect() }));
        }
    }
    let answer =
        get("api.publidata.io", "v2/search", &[("size", "999"), ("types[]", "Platform::Services::WasteCollection"), ("collection_modes[]", "truck"), ("address_id", &place.id)])?;
    let pickups = publidata(&answer, days);
    Ok((!pickups.is_empty()).then_some(Calendar { operator: "Publidata", pickups }))
}

/// The collections in an answer of Publidata.
pub fn publidata(answer: &Value, days: &[NaiveDate]) -> Vec<Pickup> {
    let mut out = vec![];
    for hit in answer["hits"]["hits"].as_array().into_iter().flatten() {
        let s = &hit["_source"];
        let name = s["name"].as_str().unwrap_or_default();
        // One round of the address; the demonstration of the service answers everywhere in France.
        if s["metas"]["sectorization"] != "single" || name.ends_with("- Démo") {
            continue;
        }
        let kinds: Vec<&'static str> = s["metas"]["garbage_types"].as_array().into_iter().flatten().filter_map(|t| garbage(t.as_str()?)).collect();
        let (mut held, mut closed) = (vec![], vec![]);
        for schedule in s["schedules"].as_array().into_iter().flatten() {
            let text = schedule["opening_hours"].as_str().unwrap_or_default();
            let Some(rules) = hours::parse(text) else {
                host::log("info", &format!("Publidata : horaire non compris, « {text} »"));
                continue;
            };
            let closes = schedule["schedule_type"].as_str().is_some_and(|t| t.starts_with("clos"));
            for r in rules {
                if closes || r.off { &mut closed } else { &mut held }.push(r);
            }
        }
        for day in days.iter().filter(|d| !closed.iter().any(|r: &hours::Rule| r.holds(**d))) {
            let starts: Vec<Option<u16>> = held.iter().filter(|r| r.holds(*day)).map(|r| r.start).collect();
            if !starts.is_empty() {
                let from = starts.iter().copied().min().flatten().filter(|m| *m >= AFTERNOON && *m < 24 * 60);
                out.extend(kinds.iter().map(|kind| Pickup { day: *day, kind, from }));
            }
        }
    }
    out
}

fn garbage(code: &str) -> Option<&'static str> {
    Some(match code {
        "omr" => "household",
        "emb" => "recycling",
        "verre" => "glass",
        "bio" | "alim" => "bio",
        "dv" => "green",
        "jrm" => "paper",
        "enc" => "bulky",
        "deee" => "electric",
        "sapin" => "tree",
        _ => {
            host::log("info", &format!("Publidata : déchets « {code} » inconnus"));
            return None;
        }
    })
}

/// The days of a bin told by a town.
type Told = (&'static str, Vec<typed::Rule>);

/// Adds the days a text tells; one that is not understood is left out.
fn add(out: &mut Vec<Told>, kind: &'static str, text: &str) {
    let Some(rules) = typed::parse(text) else {
        host::log("info", &format!("collecte des déchets : jours non compris, « {text} »"));
        return;
    };
    let i = out.iter().position(|(k, _)| *k == kind).unwrap_or_else(|| {
        out.push((kind, vec![]));
        out.len() - 1
    });
    for r in rules {
        if !out[i].1.contains(&r) {
            out[i].1.push(r);
        }
    }
}

const DATASETS: &str = "api/explore/v2.1/catalog/datasets";

fn records(host_name: &str, dataset: &str, select: &str, condition: &str) -> Result<Vec<Value>> {
    let v = get(host_name, &format!("{DATASETS}/{dataset}/records"), &[("select", select), ("where", condition), ("limit", "50")])?;
    Ok(v["results"].as_array().cloned().unwrap_or_default())
}

fn toulouse(place: &Place) -> Result<Vec<Told>> {
    let mut out = vec![];
    let near = format!("within_distance(geo_shape, geom'POINT({} {})', 80m)", place.lon, place.lat);
    for (kind, dataset) in [("household", "dechets-collecte-des-ordures-menageres"), ("recycling", "dechets-collecte-selective")] {
        let all = records("data.toulouse-metropole.fr", dataset, "libelle_voie,infobulle_pdi,geo_shape", &near)?;
        let street = all.iter().filter(|r| r["libelle_voie"].as_str().is_some_and(|s| plain(s) == plain(&place.street)));
        for r in place.in_front(street.map(|r| (&r["geo_shape"], r))) {
            add(&mut out, kind, r["infobulle_pdi"].as_str().unwrap_or_default());
        }
    }
    Ok(out)
}

fn bordeaux(place: &Place) -> Result<Vec<Told>> {
    let mut out = vec![];
    let here = format!("intersects(geo_shape, geom'POINT({} {})')", place.lon, place.lat);
    for r in records("opendata.bordeaux-metropole.fr", "en_frcol_s", "type,jour_col", &here)? {
        let days: Vec<&str> = r["jour_col"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        match r["type"].as_str() {
            Some("OM") => add(&mut out, "household", &days.join(", ")),
            Some("TRI") => add(&mut out, "recycling", &days.join(", ")),
            _ => {}
        }
    }
    Ok(out)
}

fn lyon(place: &Place) -> Result<Vec<Told>> {
    const AROUND: f64 = 0.0015;
    let area = format!("{},{},{},{},EPSG:4171", place.lon - AROUND, place.lat - AROUND, place.lon + AROUND, place.lat + AROUND);
    let v = get(
        "data.grandlyon.com",
        "geoserver/wfs",
        &[
            ("SERVICE", "WFS"),
            ("VERSION", "2.0.0"),
            ("REQUEST", "GetFeature"),
            ("typename", "gic_collecte.circuitcollecte"),
            ("outputFormat", "application/json"),
            ("SRSNAME", "EPSG:4171"),
            ("BBOX", &area),
        ],
    )?;
    let mut out = vec![];
    let features = v["features"].as_array().cloned().unwrap_or_default();
    for (kind, name) in [("household", "ordures menageres"), ("recycling", "collecte selective")] {
        let own = features.iter().filter(|f| f["properties"]["typedechet"].as_str().is_some_and(|t| plain(t) == name));
        for p in place.in_front(own.map(|f| (f, &f["properties"]))) {
            let days: Vec<&str> =
                ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"].into_iter().filter(|d| p[*d].as_str().is_some_and(|v| !v.is_empty() && v != "Non")).collect();
            if !days.is_empty() {
                add(&mut out, kind, &days.join(", "));
            }
        }
    }
    Ok(out)
}

/// Whether a note on a part of a street (« du 4 au 12 », « numéros pairs », « 2,4,6 ») is about a
/// number; None when it does not tell.
pub fn about(note: &str, number: u32) -> Option<bool> {
    let note = plain(note);
    let words: Vec<&str> = note.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let numbers: Vec<u32> = words.iter().filter_map(|w| w.parse().ok()).collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    // « numéros pairs (impairs = the next town) »: the first word counts.
    let odd = words.iter().find_map(|w| match *w {
        "impair" | "impairs" => Some(true),
        "pair" | "pairs" => Some(false),
        _ => None,
    });
    let side = odd.is_none_or(|o| (number % 2 == 1) == o);
    match numbers[..] {
        _ if has(&["sauf", "jusqu", "colonnes", "reste"]) => None,
        [from] if has(&["partir"]) => Some(side && number >= from),
        [a, b] if has(&["au"]) => Some(side && (a.min(b)..=a.max(b)).contains(&number)),
        [] => odd.map(|_| side),
        _ if has(&["au", "partir"]) || odd.is_some() => None,
        _ => Some(numbers.contains(&number)),
    }
}

fn nantes(place: &Place) -> Result<Vec<Told>> {
    let town = match plain(&place.city).as_str() {
        "nantes" => "NANTES",
        "saint-herblain" => "ST-HERBLAIN",
        "saint-sebastien-sur-loire" => "ST-SEBASTIEN",
        "orvault" => "ORVAULT",
        "bouguenais" => "BOUGUENAIS",
        _ => return Ok(vec![]),
    };
    let street = place.street.replace(['"', '\\'], " ");
    let all = records(
        "data.nantesmetropole.fr",
        "244400404_jours-collectes-dechets-nantes",
        "libelle,obs_prestation_collecte,bleu_jour_collecte,jaune_jour_collecte",
        &format!("commune=\"{town}\" and search(libelle, \"{street}\")"),
    )?;
    let text = |r: &Value, k: &str| r[k].as_str().map(plain).unwrap_or_default();
    let of_street: Vec<&Value> = all.iter().filter(|r| text(r, "libelle") == plain(&street)).collect();
    let note = |r: &Value| place.number.and_then(|n| about(&text(r, "obs_prestation_collecte"), n));
    // The part of the street with this number; else those that no note rules out.
    let mut own: Vec<&Value> = of_street.iter().copied().filter(|r| note(r) == Some(true)).collect();
    if own.is_empty() {
        own = of_street.into_iter().filter(|r| note(r) != Some(false)).collect();
    }
    let days: Vec<(String, String)> = own.iter().map(|r| (text(r, "bleu_jour_collecte"), text(r, "jaune_jour_collecte"))).collect();
    let mut out = vec![];
    // Parts of the street with other days, and no way to tell which one: nothing is said.
    if let Some((blue, yellow)) = days.first().filter(|d| days.iter().all(|x| x == *d)) {
        let told = |t: &str| !t.is_empty() && !t.contains("colonne");
        if told(blue) {
            add(&mut out, "household", blue);
        }
        // Yellow bags in the blue bin.
        let yellow = if yellow.contains("voir bac bleu") { blue } else { yellow };
        if told(yellow) {
            add(&mut out, "recycling", yellow);
        }
    }
    Ok(out)
}
