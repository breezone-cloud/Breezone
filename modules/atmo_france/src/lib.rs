//! The air of a French commune, from the regional observatories (Atmo France) through the open
//! data of Atmo Data:
//!
//!   POST /api/login {username, password}          → the access, for an hour
//!   GET  /api/data/112/{filter}                   → the ATMO index, by commune or intercommunality
//!   GET  /api/data/114/{filter}                   → the pollution episodes, by department
//!   GET  /api/data/122/{filter}                   → the pollen index
//!
//! The commune comes from the postcode, by the address service of the State. Everything is
//! published once a day, at the end of the morning.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{day_text, devices, encode, need, number, shown, states, text, unsupported, Maker, Shown};
use std::cell::RefCell;

const API: &str = "https://admindata.atmo-france.org";
const ATMO: Maker = Maker { kind: "atmo_france", name: "Atmo France" };
/// What is read is kept this long.
const FRESH_S: i64 = 4 * 3600;
const POLLUTANTS: [(&str, &str); 5] = [("no2", "dioxyde d'azote"), ("o3", "ozone"), ("pm10", "particules PM10"), ("pm25", "particules PM2,5"), ("so2", "dioxyde de soufre")];
const TAXA: [(&str, &str); 6] = [("ambr", "ambroisie"), ("arm", "armoise"), ("aul", "aulne"), ("boul", "bouleau"), ("gram", "graminées"), ("oliv", "olivier")];

fn air(level: i64) -> &'static str {
    ["Indisponible", "Bon", "Moyen", "Dégradé", "Mauvais", "Très mauvais", "Extrêmement mauvais"].get(level as usize).copied().unwrap_or("Événement particulier")
}

fn pollen(level: i64) -> &'static str {
    ["Indisponible", "Très faible", "Faible", "Modéré", "Élevé", "Très élevé", "Extrêmement élevé"].get(level as usize).copied().unwrap_or("Indisponible")
}

fn login(account: &Value) -> Result<Value> {
    let body = json!({"username": need(account, "username")?, "password": need(account, "password")?}).to_string();
    let a = ATMO.send("POST", &format!("{API}/api/login"), &[("Content-Type", "application/json"), ("Accept", "application/json")], Some(&body))?;
    let token = text(&a.json().unwrap_or(Value::Null), "token").filter(|_| a.status == 200);
    let token = token.ok_or_else(|| Error::Invalid("Atmo Data refuses the name or the password".into()))?;
    Ok(json!({"access_token": token, "expires_at": host::now() + 3600}))
}

fn feed(number: u32, zones: &[&str], from: &str) -> Result<Vec<Value>> {
    let filter = json!({"code_zone": {"operator": "IN", "value": zones}, "date_ech": {"operator": ">=", "value": from}}).to_string();
    let url = format!("{API}/api/data/{number}/{}?withGeom=false", encode(&filter));
    let (status, v) = ATMO.call(login, |token| ATMO.send("GET", &url, &[("Authorization", &format!("Bearer {token}")), ("Accept", "application/json")], None))?;
    // A day without data is an empty answer.
    let v = if (200..300).contains(&status) && v.is_null() { json!({"features": []}) } else { ATMO.good((status, v))? };
    let rows = v["features"].as_array().ok_or_else(|| ATMO.unexpected())?;
    Ok(rows.iter().map(|f| f["properties"].clone()).filter(Value::is_object).collect())
}

struct Commune {
    code: String,
    name: String,
    epci: Option<String>,
    department: String,
}

/// The commune of « 31000 », « 71000 Sancé » or « Toulouse »: the most populated that fits.
fn commune(place: &str) -> Result<Commune> {
    let (codes, names): (Vec<&str>, Vec<&str>) = place.split([' ', ',', '(', ')']).filter(|w| !w.is_empty()).partition(|w| w.len() == 5 && w.bytes().all(|b| b.is_ascii_digit()));
    let name = names.join(" ");
    let mut url = "https://geo.api.gouv.fr/communes?boost=population&limit=20&fields=nom,code,codeEpci,codeDepartement,population".to_string();
    for (key, value) in [("codePostal", codes.first().copied().unwrap_or_default()), ("nom", &name)] {
        if !value.is_empty() {
            url = format!("{url}&{key}={}", encode(value));
        }
    }
    let v = ATMO.good(ATMO.send("GET", &url, &[("Accept", "application/json")], None).map(|a| (a.status, a.json().unwrap_or(Value::Null)))?)?;
    let all = v.as_array().map(Vec::as_slice).unwrap_or_default();
    // With a name, the service ranks by likeness; alone, a postcode gives its largest commune.
    let best = if name.is_empty() { all.iter().max_by_key(|c| c["population"].as_i64().unwrap_or(0)) } else { all.first() };
    let best = best.filter(|_| !place.trim().is_empty()).ok_or_else(|| Error::Invalid(format!("« {place} »: no commune of this name or postcode")))?;
    Ok(Commune {
        code: need(best, "code").map_err(|_| ATMO.unexpected())?,
        name: need(best, "nom").map_err(|_| ATMO.unexpected())?,
        epci: text(best, "codeEpci"),
        department: text(best, "codeDepartement").unwrap_or_default(),
    })
}

/// The row of a day: of the commune, of its intercommunality otherwise, the last published.
fn row<'a>(rows: &'a [Value], place: &Commune, day: &str) -> Option<&'a Value> {
    let of = |zone: &str| {
        let fits = |r: &&Value| zone_of(r).as_deref() == Some(zone) && r["date_ech"].as_str().is_some_and(|d| d.starts_with(day));
        rows.iter().filter(fits).max_by_key(|r| r["date_maj"].as_str().unwrap_or_default().to_string())
    };
    of(&place.code).or_else(|| of(place.epci.as_deref()?))
}

fn zone_of(r: &Value) -> Option<String> {
    text(r, "code_zone").or_else(|| r["code_zone"].as_i64().map(|n| n.to_string()))
}

fn level(r: &Value, key: &str) -> Option<i64> {
    number(&r[format!("code_{key}").as_str()]).map(|n| n as i64).filter(|n| (0..=8).contains(n))
}

/// A level is a number only when it says how good the air is.
fn graded(reference: String, name: String, level: i64, words: fn(i64) -> &'static str) -> Shown {
    shown(reference, "sensor", "generic.sensor@1", name, json!({"value": (1..=6).contains(&level).then_some(level), "text": words(level)}))
}

/// How serious the episodes of the day are, and of what.
fn episode(rows: &[Value], day: &str) -> String {
    let mut worst: (u8, Vec<String>) = (0, vec![]);
    for r in rows.iter().filter(|r| r["date_ech"].as_str().is_some_and(|d| d.starts_with(day))) {
        let state = text(r, "etat").unwrap_or_default().to_uppercase();
        let rank = match () {
            () if state.contains("PERSISTANCE") => 2,
            () if state.contains("ALERTE") => 3,
            () if state.contains("INFORMATION") => 1,
            () => 0,
        };
        if rank > worst.0 {
            worst = (rank, vec![]);
        }
        if let Some(of) = text(r, "lib_pol").filter(|p| rank > 0 && rank == worst.0 && !worst.1.contains(p)) {
            worst.1.push(of);
        }
    }
    let word = ["Aucun épisode", "Information et recommandation", "Alerte sur persistance", "Alerte"][usize::from(worst.0)];
    if worst.1.is_empty() {
        word.into()
    } else {
        format!("{word} ({})", worst.1.join(", "))
    }
}

fn read() -> Result<(String, Vec<Shown>)> {
    let place = commune(&need(&host::account(ATMO.kind)?, "place")?)?;
    let now = host::now();
    let days = [day_text(now), day_text(now + 86_400)];
    let zones: Vec<&str> = [Some(place.code.as_str()), place.epci.as_deref()].into_iter().flatten().collect();
    let index = feed(112, &zones, &days[0])?;
    let pollens = feed(122, &zones, &days[0])?;
    let episodes = feed(114, &[&place.department], &days[0])?;
    let mut out = vec![];
    for (day, at, when) in [(&days[0], "", ""), (&days[1], "/tomorrow", " demain")] {
        let (air_row, pollen_row) = (row(&index, &place, day), row(&pollens, &place, day));
        if let Some(l) = air_row.and_then(|r| level(r, "qual")) {
            out.push(graded(format!("air{at}"), format!("Qualité de l'air{when}"), l, air));
        }
        if let Some(l) = pollen_row.and_then(|r| level(r, "qual")) {
            out.push(graded(format!("pollen{at}"), format!("Pollens{when}"), l, pollen));
        }
        if !at.is_empty() {
            continue;
        }
        for (key, name) in POLLUTANTS {
            if let Some(l) = air_row.and_then(|r| level(r, key)) {
                out.push(graded(format!("air/{key}"), format!("Air – {name}"), l, air));
            }
        }
        for (key, name) in TAXA {
            if let Some(l) = pollen_row.and_then(|r| level(r, key)) {
                out.push(graded(format!("pollen/{key}"), format!("Pollens – {name}"), l, pollen));
            }
        }
        out.push(shown("episode", "sensor", "generic.sensor@1", "Épisode de pollution", json!({"text": episode(&episodes, day)})));
    }
    Ok((format!("{} ({})", place.name, place.code), out))
}

pub struct Atmo {
    kept: RefCell<(i64, String, Vec<Shown>)>,
}

impl Atmo {
    fn shown(&self) -> Result<Vec<Shown>> {
        let now = host::now();
        let mut kept = self.kept.borrow_mut();
        // The levels are those of the day: another day reads again.
        if kept.2.is_empty() || now - kept.0 > FRESH_S || day_text(now) != day_text(kept.0) {
            let (place, all) = read()?;
            *kept = (now, place, all);
        }
        Ok(kept.2.clone())
    }
}

impl Driver for Atmo {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Atmo { kept: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let all = self.shown()?;
        let place = self.kept.borrow().1.clone();
        Ok(Described { model: "Atmo France".into(), firmware: None, identity: Some(format!("atmo_france-{place}")), devices: devices(&all) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(states(self.shown()?))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(unsupported(reference, trait_name, action))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        ATMO.restart()?;
        let account = host::account(ATMO.kind)?;
        let place = commune(&need(&account, "place")?)?;
        ATMO.token(login)?;
        ATMO.tell(&[place.name])
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Atmo, service: Account);
