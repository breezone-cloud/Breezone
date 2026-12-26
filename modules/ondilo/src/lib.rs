//! Ondilo ICO pool and spa analysers, through Ondilo's customer API.
//!
//!   GET /pools                                 → the pools of the account
//!   GET /pools/{id}/lastmeasures?types[]=…      → the last measure of each type
//!   GET /pools/{id}/recommendations            → what it advises
//!
//! `customer_api` is the client of everyone, without a secret. The ICO measures every hour, and
//! Ondilo takes 30 calls an hour: each pool is read 65 minutes after its last measure.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, Service, State, Value};
use std::cell::RefCell;

const AUTH: &str = "https://interop.ondilo.com/oauth2";
const API: &str = "https://interop.ondilo.com/api/customer/v1";
const CLIENT: &str = "customer_api";
/// Reserved for documentation: nobody can have it, so the code is sent to no one.
const REDIRECT: &str = "https://192.0.2.1/breezone";
const ACCOUNT: &str = "ondilo";
const TIMEOUT_MS: u32 = 20_000;
const REFUSED: &str = "Ondilo refuses this account: connect it again in Settings › Accounts and services";

const EVERY_S: i64 = 1200;
/// The next measure comes about an hour after the last one.
const NEXT_S: i64 = 65 * 60;
const LIST_S: i64 = 12 * 3600;
/// The ICO has said nothing for too long: out of the water, or put away for the winter.
const STALE_S: i64 = 24 * 3600;

/// Type, label, unit; the temperature and the battery go on the pool itself.
const MEASURES: &[(&str, &str, &str)] = &[("ph", "pH", ""), ("orp", "redox", "mV"), ("salt", "sel", "mg/L"), ("tds", "solides dissous", "ppm")];

struct Pool {
    id: String,
    name: String,
    /// Type, value, time.
    measures: Vec<(String, f64, i64)>,
    advice: Vec<String>,
    next_at: i64,
}

#[derive(Default)]
struct Kept {
    pools: Vec<Pool>,
    listed_at: i64,
}

/// The seconds of `2020-03-23T16:08:51+0000`.
fn time(text: &str) -> Option<i64> {
    let n = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    // Days since 1970 (Howard Hinnant's algorithm).
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * m + 2) / 5 + d - 1 - 719_468;
    let at = days * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?;
    let zone = text.get(19..).unwrap_or_default().trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let digits: String = zone.chars().filter(char::is_ascii_digit).collect();
    let off = digits.get(..4).and_then(|z| Some(z[..2].parse::<i64>().ok()? * 3600 + z[2..].parse::<i64>().ok()? * 60)).unwrap_or(0);
    Some(if zone.starts_with('-') { at + off } else { at - off })
}

fn code_of(text: &str) -> Option<String> {
    let t = text.trim();
    let code = match t.split_once("code=") {
        Some((_, rest)) => rest.split(['&', '#']).next().unwrap_or_default(),
        None => t,
    };
    (!code.is_empty() && !code.contains("://") && code.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~' | '%'))).then(|| code.to_string())
}

/// Trades the code of an authorisation for the access; without a code, says where to get one.
fn link(a: &Value) -> Result<()> {
    let filled = |k: &str| a[k].as_str().is_some_and(|v| !v.trim().is_empty());
    let Some(code) = a["code"].as_str().and_then(code_of) else {
        if filled("refresh_token") {
            return Ok(());
        }
        let url = format!("{AUTH}/authorize?client_id={CLIENT}&response_type=code&redirect_uri=https%3A%2F%2F192.0.2.1%2Fbreezone&scope=api&state=breezone");
        return Err(Error::Invalid(format!("Ondilo: open {url} , agree with the Ondilo account, then copy the address reached (even if the page does not show) in « Code »")));
    };
    let form = format!("grant_type=authorization_code&client_id={CLIENT}&redirect_uri={}&code={code}", REDIRECT.replace(':', "%3A").replace('/', "%2F"));
    let headers = [("Content-Type", "application/x-www-form-urlencoded"), ("Accept", "application/json")];
    let r = host::request("POST", &format!("{AUTH}/token"), &headers, Some(form.as_bytes()), TIMEOUT_MS)?;
    if r.status >= 500 {
        return Err(Error::Unreachable(format!("Ondilo: HTTP {}", r.status)));
    }
    let v = r.json().unwrap_or(Value::Null);
    if !v["access_token"].is_string() || !v["refresh_token"].is_string() {
        return Err(Error::Invalid("Ondilo refuses the code: empty « Code » and connect again, a code serves once and for a few minutes".into()));
    }
    host::account_update(&json!({
        "code": null,
        "client_id": CLIENT,
        "refresh_token": v["refresh_token"],
        "access_token": v["access_token"],
        "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(3600),
    }))
}

fn get(path: &str) -> Result<Value> {
    for again in [false, true] {
        let token = host::access_token().map_err(|e| if format!("{e:?}").contains("refuses the refresh token") { Error::Invalid(REFUSED.into()) } else { e })?;
        let bearer = format!("Bearer {token}");
        let a = host::request("GET", &format!("{API}{path}"), &[("Authorization", &bearer), ("Accept", "application/json")], None, TIMEOUT_MS)?;
        match a.status {
            200..=299 => return a.json(),
            // The access ended before its time: another one.
            401 if !again => host::account_update(&json!({"expires_at": 0}))?,
            401 | 403 => break,
            429 => return Err(Error::Unreachable("Ondilo: too many calls, trying again later".into())),
            s => return Err(Error::Unreachable(format!("Ondilo: HTTP {s}"))),
        }
    }
    Err(Error::Invalid(REFUSED.into()))
}

fn pools() -> Result<Vec<Pool>> {
    let v = get("/pools")?;
    let all = v.as_array().ok_or_else(|| Error::Unreachable("Ondilo: unexpected answer".into()))?;
    let pool = |p: &Value| {
        let id = p["id"].as_i64()?.to_string();
        let name = p["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Piscine").to_string();
        Some(Pool { id, name, measures: vec![], advice: vec![], next_at: 0 })
    };
    Ok(all.iter().filter_map(pool).collect())
}

impl Pool {
    fn refresh(&mut self) -> Result<()> {
        let types = ["temperature", "ph", "orp", "salt", "tds", "battery"].map(|t| format!("types[]={t}")).join("&");
        let v = get(&format!("/pools/{}/lastmeasures?{types}", self.id))?;
        let mut measures: Vec<(String, f64, i64)> = vec![];
        for m in v.as_array().into_iter().flatten().filter(|m| m["is_valid"] != false) {
            let (Some(kind), Some(value), Some(at)) = (m["data_type"].as_str(), m["value"].as_f64(), m["value_time"].as_str().and_then(time)) else { continue };
            match measures.iter_mut().find(|(k, ..)| k == kind) {
                Some(known) if known.2 >= at => {}
                Some(known) => (known.1, known.2) = (value, at),
                None => measures.push((kind.into(), value, at)),
            }
        }
        let newest = |m: &[(String, f64, i64)]| m.iter().map(|m| m.2).max().unwrap_or(0);
        let (now, last) = (host::now(), newest(&measures));
        let fresh = last > newest(&self.measures);
        self.measures = measures;
        self.next_at = if fresh { (last + NEXT_S).max(now + EVERY_S) } else { now + EVERY_S };
        if fresh {
            // What it advises comes with a measure; without it, the measures are still told.
            match get(&format!("/pools/{}/recommendations", self.id)) {
                Ok(v) => self.advice = v.as_array().into_iter().flatten().filter_map(|r| r["title"].as_str().map(|t| t.trim().to_string())).filter(|t| !t.is_empty()).collect(),
                Err(e) => host::log("info", &format!("{e:?}")),
            }
        }
        Ok(())
    }

    fn of(&self, kind: &str) -> Option<f64> {
        let limit = host::now() - STALE_S;
        self.measures.iter().find(|(k, _, at)| k == kind && *at > limit).map(|(_, v, _)| (v * 100.0).round() / 100.0)
    }
}

impl Kept {
    fn refresh(&mut self) -> Result<()> {
        let now = host::now();
        if self.pools.is_empty() || now - self.listed_at > LIST_S {
            match pools() {
                Ok(mut found) => {
                    for p in &mut found {
                        if let Some(at) = self.pools.iter().position(|o| o.id == p.id) {
                            let old = self.pools.swap_remove(at);
                            (p.measures, p.advice, p.next_at) = (old.measures, old.advice, old.next_at);
                        }
                    }
                    self.pools = found;
                    self.listed_at = now;
                }
                Err(e) if self.pools.is_empty() => return Err(e),
                Err(e) => host::log("info", &format!("{e:?}")),
            }
        }
        if self.pools.is_empty() {
            return Err(Error::Invalid("no pool in this Ondilo account".into()));
        }
        for p in self.pools.iter_mut().filter(|p| now >= p.next_at) {
            if let Err(e) = p.refresh() {
                p.next_at = now + EVERY_S;
                if p.measures.is_empty() || matches!(e, Error::Invalid(_)) {
                    p.next_at = now + 300;
                    return Err(e);
                }
                host::log("info", &format!("{e:?}"));
            }
        }
        Ok(())
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        link(&host::account(ACCOUNT)?)?;
        let names: Vec<String> = pools()?.into_iter().map(|p| p.name).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

pub struct Ondilo {
    kept: RefCell<Kept>,
}

impl Driver for Ondilo {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Ondilo { kept: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        let mut devices = vec![];
        for p in &k.pools {
            devices.push(device(p.id.clone(), "sensor", &["environment.sensor@1"], p.name.clone()));
            for (kind, label, _) in MEASURES.iter().filter(|(kind, ..)| p.measures.iter().any(|(k, ..)| k == kind)) {
                devices.push(device(format!("{}/{kind}", p.id), "sensor", &["generic.sensor@1"], format!("{} – {label}", p.name)));
            }
            devices.push(device(format!("{}/advice", p.id), "sensor", &["generic.sensor@1"], format!("{} – conseils", p.name)));
        }
        Ok(Described { model: "Ondilo ICO".into(), firmware: None, identity: k.pools.first().map(|p| format!("ondilo-{}", p.id)), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut k = self.kept.borrow_mut();
        k.refresh()?;
        let mut out = vec![];
        for p in &k.pools {
            let pool: State = [("temperature", p.of("temperature")), ("battery", p.of("battery"))].into_iter().filter_map(|(k, v)| Some((k.to_string(), json!(v?)))).collect();
            if !pool.is_empty() {
                out.push((p.id.clone(), pool));
            }
            for (kind, _, unit) in MEASURES {
                if let Some(v) = p.of(kind) {
                    let mut s = State::from_iter([("value".to_string(), json!(v))]);
                    if !unit.is_empty() {
                        s.insert("unit".into(), json!(unit));
                    }
                    out.push((format!("{}/{kind}", p.id), s));
                }
            }
            let mut s = State::from_iter([("code".to_string(), json!(if p.advice.is_empty() { "no" } else { "yes" }))]);
            if !p.advice.is_empty() {
                s.insert("text".into(), json!(p.advice.join(" · ")));
            }
            out.push((format!("{}/advice", p.id), s));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }
}

module!(driver: Ondilo, service: Account);

#[cfg(test)]
mod tests;
