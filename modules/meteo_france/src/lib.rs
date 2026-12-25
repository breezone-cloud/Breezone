//! Météo-France: the rain within the hour, by steps of 5 to 10 minutes, and the weather warnings
//! (« vigilance ») of the department of the home. The service of their own application, as
//! `meteofrance-api` (Home Assistant) uses it, with the token that application carries.
//!
//!   GET webservice.meteofrance.com/rain?lat=&lon= → {position: {dept}, forecast: [{dt, rain: 1..4}]}
//!   GET webservice.meteofrance.com/forecast?lat=&lon= → {position: {dept, rain_product_available}}
//!   GET webservice.meteofrance.com/v3/warning/full?domain={dept}
//!     → {color_max: 1..4, phenomenons_items: [{phenomenon_id, phenomenon_max_color_id}]}

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, State, Value};
use std::cell::RefCell;

const API: &str = "https://webservice.meteofrance.com";
const TOKEN: &str = "__Wj7dVSTjV9YGu1guveLyDq0g7S7TfTjaHBTPTpO0kj8__";
const TIMEOUT_MS: u32 = 20_000;
const HOUR: i64 = 3600;
const RAINS: [&str; 3] = ["Pluie faible", "Pluie modérée", "Pluie forte"];
const COLOURS: [&str; 4] = ["Vert", "Jaune", "Orange", "Rouge"];
const PHENOMENA: [&str; 9] = ["vent violent", "pluie-inondation", "orages", "crues", "neige-verglas", "canicule", "grand froid", "avalanches", "vagues-submersion"];

/// The place, once known: its department, and whether its rain is forecast.
#[derive(Clone, Debug, PartialEq)]
struct Place {
    department: Option<String>,
    rain: bool,
}

pub struct MeteoFrance {
    latitude: f64,
    longitude: f64,
    place: RefCell<Option<Place>>,
}

fn integer(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.parse().ok())
}

/// The rain of the coming hour: when it begins (or 0 now), and its strength at most, from 1 to 3.
fn rain(v: &Value, now: i64) -> Option<(i64, usize)> {
    let steps: Vec<(i64, i64)> = v["forecast"].as_array().into_iter().flatten().filter_map(|f| Some((integer(&f["dt"])?, integer(&f["rain"])?))).collect();
    // The step that began before now is the present one.
    let begun = steps.iter().map(|(at, _)| *at).filter(|at| *at <= now).max().unwrap_or(now);
    let wet: Vec<_> = steps.iter().filter(|(at, r)| *at >= begun && *at < now + HOUR && (2..=4).contains(r)).collect();
    let strongest = wet.iter().map(|(_, r)| *r).max()?;
    Some(((wet[0].0 - now).max(0), usize::try_from(strongest - 1).ok()?))
}

fn told(rain: Option<(i64, usize)>) -> String {
    match rain {
        None => "Pas de pluie dans l'heure".into(),
        Some((s, strength)) => {
            let what = RAINS[strength.clamp(1, 3) - 1];
            let minutes = (s + 30) / 60;
            if minutes == 0 {
                format!("{what} en ce moment")
            } else {
                format!("{what} dans {minutes} min")
            }
        }
    }
}

/// The colour of the department, from 1 (green) to 4 (red), and what it is for.
fn warning(v: &Value) -> Option<(i64, String)> {
    let colour = integer(&v["color_max"]).filter(|c| (1..=4).contains(c))?;
    let name = COLOURS[usize::try_from(colour - 1).ok()?];
    let what: Vec<&str> = v["phenomenons_items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| colour > 1 && integer(&p["phenomenon_max_color_id"]) == Some(colour))
        .filter_map(|p| PHENOMENA.get(usize::try_from(integer(&p["phenomenon_id"])? - 1).ok()?).copied())
        .collect();
    Some((colour, if what.is_empty() { name.to_string() } else { format!("{name} : {}", what.join(", ")) }))
}

impl MeteoFrance {
    fn get(&self, path: &str) -> Result<Option<Value>> {
        let a = host::request("GET", &format!("{API}/{path}&token={TOKEN}"), &[], None, TIMEOUT_MS)?;
        match a.status {
            200 => a.json().map(Some),
            // A place it does not cover.
            400 | 404 => Ok(None),
            s => Err(Error::Unreachable(format!("Météo-France: HTTP {s}"))),
        }
    }

    fn here(&self, what: &str) -> Result<Option<Value>> {
        self.get(&format!("{what}?lat={:.4}&lon={:.4}&lang=fr", self.latitude, self.longitude))
    }

    fn place(&self) -> Result<Place> {
        if let Some(p) = self.place.borrow().clone() {
            return Ok(p);
        }
        let v = self.here("forecast")?.unwrap_or_default();
        let p = &v["position"];
        let department = p["dept"].as_str().filter(|d| (2..=3).contains(&d.len()) && d.chars().all(|c| c.is_ascii_alphanumeric())).map(str::to_string);
        let rain = p["rain_product_available"] == 1 || p["rain_product_available"] == true;
        if department.is_none() && !rain {
            return Err(Error::Invalid("Météo-France ne couvre pas cet endroit : vérifiez l'emplacement de la maison".into()));
        }
        let place = Place { department, rain };
        *self.place.borrow_mut() = Some(place.clone());
        Ok(place)
    }
}

impl Driver for MeteoFrance {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let n = |k: &str, max: f64| config[k].as_f64().filter(|x| x.abs() <= max);
        let (latitude, longitude) =
            n("latitude", 90.0).zip(n("longitude", 180.0)).ok_or_else(|| Error::Invalid("placez d'abord la maison sur la carte, ou donnez sa latitude et sa longitude".into()))?;
        Ok(MeteoFrance { latitude, longitude, place: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        *self.place.borrow_mut() = None;
        let place = self.place()?;
        let mut devices = vec![];
        let mut add = |id: &str, name: &str| devices.push(device(id, "sensor", &["generic.sensor@1"], name));
        if place.rain {
            add("rain", "Pluie dans l'heure");
            add("rain_text", "Pluie dans l'heure – détail");
        }
        if place.department.is_some() {
            add("warning", "Vigilance météo");
            add("warning_level", "Vigilance météo – niveau (1 à 4)");
        }
        Ok(Described { model: "Météo-France".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let place = self.place()?;
        let one = |id: &str, k: &str, v: Value| (id.to_string(), State::from_iter([(k.to_string(), v)]));
        let mut out = vec![];
        if place.rain {
            // Empty while they compute it: nothing rather than « no rain ».
            if let Some(v) = self.here("rain")?.filter(|v| v["forecast"].as_array().is_some_and(|f| !f.is_empty())) {
                let r = rain(&v, host::now());
                out.push(one("rain", "code", json!(if r.is_some() { "yes" } else { "no" })));
                out.push(one("rain_text", "text", json!(told(r))));
            }
        }
        if let Some(d) = &place.department {
            if let Some((level, text)) = self.get(&format!("v3/warning/full?domain={d}"))?.as_ref().and_then(warning) {
                out.push(one("warning", "text", json!(text)));
                out.push(one("warning_level", "value", json!(level)));
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }
}

module!(MeteoFrance);
