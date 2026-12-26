//! The gas GRDF read on the Gazpar meter, through the customer area (there is no public API):
//!
//!   GET  https://monespace.grdf.fr/                       → the sign-in page and its state
//!   POST https://connexion.grdf.fr/idp/idx/identify       {identifier, stateHandle}
//!   POST https://connexion.grdf.fr/idp/idx/challenge/answer {credentials, stateHandle} → where to go
//!   GET  /api/e-conso/pce                                 → the meters of the account
//!   GET  /api/e-conso/pce/consommation/informatives       → a reading a day, one to three days late
//!
//! Signs in only when it reads, a few times a day; what was read is kept from one start to the next.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{day_text, devices, form, header, measure, need, number, round, shown, states, text, unsupported, Browser, Maker, Shown, REFUSED_S};

const SITE: &str = "https://monespace.grdf.fr";
const SIGN_IN: &str = "https://connexion.grdf.fr/idp/idx";
const GRDF: Maker = Maker { kind: "grdf", name: "GRDF" };
const AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36";
/// GRDF publishes once a day: what is read is kept this long.
const FRESH_S: i64 = 6 * 3600;
/// After a failure, the next attempt waits: GRDF locks an account that insists.
const AGAIN_S: i64 = 3600;
const KEPT: &str = "read";

/// The state of the sign-in, in its page.
fn state_token(page: &str) -> Option<String> {
    let rest = page.split_once("\"stateToken\"")?.1.split_once('"')?.1;
    let raw = rest.split('"').next()?;
    let mut parts = raw.split("\\x");
    let mut out = parts.next()?.to_string();
    for p in parts {
        out.push(char::from(u8::from_str_radix(p.get(..2)?, 16).ok()?));
        out.push_str(p.get(2..)?);
    }
    (!out.is_empty()).then_some(out)
}

fn sign_in(account: &Value) -> Result<Browser> {
    let (email, password) = (need(account, "email")?, need(account, "password")?);
    let b = Browser::new(AGENT);
    let (_, page) = b.follow("GET", &format!("{SITE}/"), &[], None, |_| false)?;
    let state = state_token(&String::from_utf8_lossy(&page.body)).ok_or_else(|| GRDF.unexpected())?;
    b.set(".grdf.fr", "ln", &email);
    let post = |path: &str, body: Value| {
        let headers = [("Accept", "application/json; okta-version=1.0.0"), ("Content-Type", "application/json")];
        b.page("POST", &format!("{SIGN_IN}/{path}"), &headers, Some(&body.to_string())).map(|a| a.json().unwrap_or(Value::Null))
    };
    let state = text(&post("identify", json!({"identifier": email, "stateHandle": state}))?, "stateHandle").ok_or_else(|| GRDF.refused())?;
    let done = post("challenge/answer", json!({"credentials": {"passcode": password}, "stateHandle": state}))?;
    let next = match text(&done["success"], "href") {
        Some(n) => n,
        // The password was good, and GRDF wants something more.
        None if done["remediation"]["value"].as_array().is_some_and(|r| r.iter().any(|r| r["name"].as_str().is_some_and(|n| n.starts_with("select-authenticator")))) => {
            return Err(Error::Invalid("GRDF asks for a second check on this account: sign in once on its site, then again here".into()));
        }
        None => return Err(GRDF.refused()),
    };
    b.follow("GET", &next, &[], None, |_| false)?;
    b.cookie("auth_token").ok_or_else(|| GRDF.unexpected())?;
    // The site does this first, and the session starts there.
    get(&b, "/e-connexion/users/whoami").ok();
    Ok(b)
}

fn get(b: &Browser, path: &str) -> Result<Value> {
    let a = b.page("GET", &format!("{SITE}/api{path}"), &[("Accept", "application/json"), ("domain", "grdf.fr")], None)?;
    let page = header(&a, "content-type").is_some_and(|t| t.contains("text/html"));
    if a.status != 200 || page {
        return Err(GRDF.unexpected());
    }
    a.json().map_err(|_| GRDF.unexpected())
}

/// The meters: their number, and the name given on the site.
fn meters(b: &Browser) -> Result<Vec<(String, String)>> {
    let v = get(b, "/e-conso/pce")?;
    let all = v.as_array().ok_or_else(|| GRDF.unexpected())?;
    let id = |m: &Value| ["idObject", "pce"].iter().find_map(|k| text(m, k).or_else(|| m[*k].as_u64().map(|n| n.to_string())));
    Ok(all.iter().filter_map(|m| Some((id(m)?, text(m, "alias").unwrap_or_else(|| "Gaz".into())))).collect())
}

/// What is kept: `{at, meters: [{id, name, days: [{day, energy, volume, index}]}]}`.
fn read() -> Result<Value> {
    let b = sign_in(&host::account(GRDF.kind)?)?;
    let all = meters(&b)?;
    if all.is_empty() {
        return Err(GRDF.empty());
    }
    let now = host::now();
    let mut out = vec![];
    for (id, name) in all {
        let query = form(&[("dateDebut", &day_text(now - 400 * 86_400)), ("dateFin", &day_text(now)), ("pceList[]", &id)]);
        let v = get(&b, &format!("/e-conso/pce/consommation/informatives?{query}"))?;
        let mut days: Vec<Value> = v[id.as_str()]["releves"].as_array().into_iter().flatten().filter_map(reading).collect();
        days.sort_by_key(|d| d["day"].as_str().unwrap_or_default().to_string());
        out.push(json!({"id": id, "name": name, "days": days}));
    }
    Ok(json!({"at": now, "meters": out}))
}

fn reading(r: &Value) -> Option<Value> {
    let day = text(r, "journeeGaziere")?.get(..10)?.to_string();
    if !day.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() }) {
        return None;
    }
    if r["qualificationReleve"].as_str().is_some_and(|q| q.starts_with("Absence")) {
        return None;
    }
    let energy = number(&r["energieConsomme"])?;
    Some(json!({"day": day, "energy": energy, "volume": number(&r["volumeBrutConsomme"]), "index": number(&r["indexFin"])}))
}

fn total(days: &[Value], prefix: &str, until: &str) -> f64 {
    let of = |d: &&Value| d["day"].as_str().is_some_and(|d| d.starts_with(prefix) && d <= until);
    round(days.iter().filter(of).filter_map(|d| d["energy"].as_f64()).sum(), 2)
}

fn shown_of(kept: &Value) -> Vec<Shown> {
    let mut out = vec![];
    let several = kept["meters"].as_array().map_or(0, Vec::len) > 1;
    for m in kept["meters"].as_array().into_iter().flatten() {
        let (id, name) = (m["id"].as_str().unwrap_or_default(), m["name"].as_str().unwrap_or("Gaz"));
        let days_read = m["days"].as_array().map(Vec::as_slice).unwrap_or_default();
        let Some(last) = days_read.last() else { continue };
        let title = |label: &str| if several { format!("{name} ({}) – {label}", &id[id.len().saturating_sub(4)..]) } else { format!("{name} – {label}") };
        let day = last["day"].as_str().unwrap_or_default();
        let (month, year) = (&day[..7], &day[..4]);
        let date = format!("{}/{}/{}", &day[8..10], &day[5..7], &day[..4]);
        let mut push = |key: &str, label: &str, v: Option<f64>, unit: &str| {
            if let Some(v) = v {
                out.push(measure(format!("{id}/{key}"), title(label), v, unit));
            }
        };
        push("day", "dernier jour relevé", last["energy"].as_f64(), "kWh");
        push("volume", "volume du dernier jour", last["volume"].as_f64(), "m³");
        push("month", "ce mois", Some(total(days_read, month, day)), "kWh");
        push("year", "cette année", Some(total(days_read, year, day)), "kWh");
        // The same days, a year before.
        let before = format!("{:04}", year.parse::<i64>().unwrap_or(0) - 1);
        let (then, same) = (format!("{before}{}", &month[4..]), format!("{before}{}", &day[4..]));
        let known = days_read.first().is_some_and(|d| d["day"].as_str().is_some_and(|d| *d <= *format!("{then}-01")));
        push("month_before", "mêmes jours il y a un an", known.then(|| total(days_read, &then, &same)), "kWh");
        push("index", "compteur", last["index"].as_f64(), "m³");
        out.push(shown(format!("{id}/date"), "sensor", "generic.sensor@1", title("dernier relevé"), json!({"text": date})));
    }
    out
}

pub struct Grdf;

impl Grdf {
    fn kept(&self) -> Result<Value> {
        let kept: Option<Value> = host::store_get(KEPT).and_then(|b| serde_json::from_slice(&b).ok());
        let now = host::now();
        let old = kept.as_ref().is_none_or(|k| now - k["at"].as_i64().unwrap_or(0) > FRESH_S);
        let failed = kept.as_ref().is_some_and(|k| now - k["failed"].as_i64().unwrap_or(0) < AGAIN_S);
        match kept {
            Some(k) if !old || failed => Ok(k),
            kept => match (Self::again(), kept) {
                (Ok(v), _) => {
                    host::store_set(KEPT, Some(v.to_string().as_bytes()));
                    Ok(v)
                }
                // What was read stays shown: only its next attempt waits.
                (Err(Error::Unreachable(why)), Some(mut k)) => {
                    host::log("warn", &why);
                    k["failed"] = json!(now);
                    host::store_set(KEPT, Some(k.to_string().as_bytes()));
                    Ok(k)
                }
                (Err(e), _) => Err(e),
            },
        }
    }

    /// Reads, unless GRDF refused not long ago.
    fn again() -> Result<Value> {
        GRDF.held(&host::account(GRDF.kind)?)?;
        read().map_err(|e| match e {
            Error::Invalid(_) => GRDF.hold(e, REFUSED_S),
            e => GRDF.hold(e, AGAIN_S),
        })
    }
}

impl Driver for Grdf {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Grdf)
    }

    fn describe(&self) -> Result<Described> {
        let kept = self.kept()?;
        let identity = text(&kept["meters"][0], "id").map(|i| format!("grdf-{i}"));
        Ok(Described { model: "Gazpar".into(), firmware: None, identity, devices: devices(&shown_of(&kept)) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(states(shown_of(&self.kept()?)))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(unsupported(reference, trait_name, action))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        GRDF.release()?;
        let b = sign_in(&host::account(GRDF.kind)?)?;
        GRDF.tell(&meters(&b)?.into_iter().map(|(_, name)| name).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Grdf, service: Account);
