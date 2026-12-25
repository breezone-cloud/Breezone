//! evcc, on the local network: its REST API (`/api/state`, `/api/loadpoints/…`). Its chargers
//! (« loadpoints ») with their charge mode, and what it measures of the site: solar production,
//! grid and battery. The admin password is needed only when evcc protects its API.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Result, State, Value};
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 6_000;
const MODES: [&str; 4] = ["off", "pv", "minpv", "now"];

pub struct Evcc {
    base: String,
    password: Option<String>,
    cookie: RefCell<Option<String>>,
}

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    (v * f).round() / f
}

/// evcc's mode, `smart` of the versions since 0.300 read as `pv` or `minpv`.
fn mode(lp: &Value) -> &'static str {
    let said = lp["mode"].as_str().unwrap_or_default();
    if said == "smart" {
        return if matches!(lp["alwaysCharge"].as_str(), Some("on" | "once")) { "minpv" } else { "pv" };
    }
    MODES.into_iter().find(|m| *m == said).unwrap_or("off")
}

fn charger(lp: &Value) -> State {
    let mut s = State::new();
    let flag = |k: &str| lp[k].as_bool().unwrap_or(false);
    let number = |keys: &[&str]| keys.iter().find_map(|k| lp[*k].as_f64());
    s.insert(
        "status".into(),
        json!(match (flag("connected"), flag("charging")) {
            (_, true) => "charging",
            (true, _) => "plugged",
            _ => "available",
        }),
    );
    s.insert("vehicle".into(), json!(flag("connected")));
    s.insert("paused".into(), json!(mode(lp) == "off"));
    s.insert("locked".into(), json!(false));
    s.insert("session_energy".into(), json!(round(number(&["sessionEnergy", "chargedEnergy"]).unwrap_or(0.0) / 1000.0, 2)));
    // Seconds; nanoseconds before evcc 0.117.
    let lasted = number(&["chargeDuration"]).unwrap_or(0.0);
    s.insert("session_secs".into(), json!(if lasted > 1e9 { lasted / 1e9 } else { lasted }.max(0.0) as i64));
    if let Some(a) = number(&["maxCurrent"]).filter(|a| *a > 0.0) {
        s.insert("limit".into(), json!(a.round() as i64));
        s.insert("limit_min".into(), json!(number(&["minCurrent"]).unwrap_or(6.0).round() as i64));
        s.insert("limit_max".into(), json!(32));
    }
    if let Some(p) = number(&["phasesActive"]).filter(|p| *p > 0.0) {
        s.insert("phases".into(), json!(p as i64));
    }
    if let Some(e) = number(&["limitEnergy"]).filter(|e| *e > 0.0) {
        s.insert("energy_goal".into(), json!(e));
    }
    s.insert("power".into(), json!(round(number(&["chargePower"]).unwrap_or(0.0), 0)));
    if let Some(e) = number(&["chargeTotalImport"]).filter(|e| *e > 0.0) {
        s.insert("energy_in".into(), json!(round(e, 3)));
    }
    s
}

/// What evcc measures of the site: solar production, grid (positive when imported), battery
/// (charge, power positive when it gives). Older versions tell it apart from their equipment.
struct Site {
    solar: Option<f64>,
    grid: Option<f64>,
    battery: Option<(f64, f64)>,
}

fn site(v: &Value) -> Site {
    let solar = v["pvPower"].as_f64().or_else(|| {
        let all = v["pv"].as_array().filter(|a| !a.is_empty())?;
        Some(all.iter().filter_map(|p| p["power"].as_f64()).sum())
    });
    let has_solar = v["pv"].as_array().is_none_or(|a| !a.is_empty());
    let grid = v["grid"]["power"].as_f64().or_else(|| v["gridPower"].as_f64()).filter(|_| v["gridConfigured"] != false);
    let b = &v["battery"];
    let soc = b["soc"].as_f64().or_else(|| v["batterySoc"].as_f64()).filter(|_| b.as_array().is_none_or(|a| !a.is_empty()));
    let power = b["power"].as_f64().or_else(|| v["batteryPower"].as_f64()).unwrap_or(0.0);
    Site { solar: solar.filter(|_| has_solar), grid, battery: soc.filter(|_| b["devices"].as_array().is_none_or(|d| !d.is_empty())).map(|s| (s, power)) }
}

impl Evcc {
    fn send(&self, method: &str, path: &str, body: Option<&str>) -> Result<host::Answer> {
        let cookie = self.cookie.borrow().clone();
        let mut headers = vec![("Accept", "application/json"), ("Content-Type", "application/json")];
        if let Some(c) = &cookie {
            headers.push(("Cookie", c));
        }
        host::request(method, &format!("{}{path}", self.base), &headers, body.map(str::as_bytes), TIMEOUT_MS)
    }

    fn call(&self, method: &str, path: &str) -> Result<Value> {
        let mut a = self.send(method, path, None)?;
        if let (401, Some(password)) = (a.status, &self.password) {
            self.cookie.replace(None);
            let login = self.send("POST", "/api/auth/login", Some(&json!({"password": password}).to_string()))?;
            let given = login.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("set-cookie")).find_map(|h| h.value.split(';').next().filter(|c| c.starts_with("auth=")));
            if let Some(c) = given.filter(|_| login.status == 200) {
                self.cookie.replace(Some(c.to_string()));
                a = self.send(method, path, None)?;
            }
        }
        match a.status {
            200..=299 => a.json(),
            401 | 403 => Err(Error::Invalid("evcc demande son mot de passe d'administration, ou refuse celui qui est donné".into())),
            400 | 404 | 406 => {
                Err(Error::Invalid(format!("evcc: {}", a.json().ok().and_then(|v| v["error"].as_str().map(str::to_string)).unwrap_or_else(|| format!("HTTP {}", a.status)))))
            }
            s => Err(Error::Unreachable(format!("evcc: HTTP {s}"))),
        }
    }

    fn state(&self) -> Result<Value> {
        let mut v = self.call("GET", "/api/state")?;
        // Wrapped in `result` before evcc 0.200.
        if v["result"].is_object() {
            v = v["result"].take();
        }
        if v["loadpoints"].is_array() {
            Ok(v)
        } else {
            Err(Error::Invalid("cette adresse ne répond pas comme un serveur evcc".into()))
        }
    }
}

fn loadpoints(v: &Value) -> impl Iterator<Item = (usize, &Value)> {
    v["loadpoints"].as_array().into_iter().flatten().enumerate().map(|(i, lp)| (i + 1, lp))
}

/// The devices of a state, with what they read.
fn devices(v: &Value) -> Vec<(DeviceInfo, State)> {
    let state = |v: Value| v.as_object().cloned().unwrap_or_default();
    let mut out = vec![];
    for (n, lp) in loadpoints(v) {
        let title = lp["title"].as_str().map(str::trim).filter(|t| !t.is_empty()).map_or_else(|| format!("evcc {n}"), str::to_string);
        let s = charger(lp);
        let mut traits = vec!["ev.charger@1", "energy.power@1"];
        if s.contains_key("energy_in") {
            traits.push("energy.meter@1");
        }
        out.push((device(format!("lp:{n}"), "ev.charger", &traits, title.clone()), s));
        out.push((device(format!("lp:{n}:mode"), "select", &["generic.select@1"], format!("{title} · Mode")), state(json!({"value": mode(lp), "options": MODES}))));
        if let Some(soc) = lp["limitSoc"].as_f64() {
            // 0 is no limit.
            let value = if soc > 0.0 { soc } else { 100.0 };
            out.push((
                device(format!("lp:{n}:limit"), "other", &["generic.number@1"], format!("{title} · Limit")),
                state(json!({"value": value, "min": 20, "max": 100, "step": 5, "unit": "%"})),
            ));
        }
    }
    let site = site(v);
    if let Some(p) = site.solar {
        out.push((device("solar", "solar.panel", &["energy.power@1"], "evcc solaire"), state(json!({"power": round(p.max(0.0), 0)}))));
    }
    if let Some(p) = site.grid {
        out.push((device("grid", "energy.power", &["energy.power@1"], "evcc réseau"), state(json!({"power": round(p, 0)}))));
    }
    if let Some((soc, gives)) = site.battery {
        let status = if gives > 10.0 {
            "discharging"
        } else if gives < -10.0 {
            "charging"
        } else {
            "idle"
        };
        // Breezone counts a battery's power positive when it charges.
        let s = json!({"soc": soc.round().clamp(0.0, 100.0) as i64, "status": status, "power": round(-gives, 0) + 0.0});
        out.push((device("battery", "energy.battery", &["energy.battery@1", "energy.power@1"], "evcc batterie"), state(s)));
    }
    out
}

impl Driver for Evcc {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let given = config["host"].as_str().map(str::trim).unwrap_or_default().trim_end_matches('/');
        let (scheme, place) = given.split_once("://").unwrap_or(("http", given));
        if !matches!(scheme, "http" | "https") || place.is_empty() || !place.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid evcc address".into()));
        }
        let port = if place.contains(':') || given.contains("://") { "" } else { ":7070" };
        let password = secret.as_ref().and_then(|s| s["password"].as_str()).filter(|p| !p.is_empty()).map(str::to_string);
        Ok(Evcc { base: format!("{scheme}://{place}{port}"), password, cookie: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let v = self.state()?;
        let firmware = v["version"].as_str().and_then(|s| s.split(' ').next()).map(str::to_string);
        Ok(Described { model: "evcc".into(), firmware, identity: None, devices: devices(&v).into_iter().map(|(d, _)| d).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(devices(&self.state()?).into_iter().map(|(d, s)| (d.reference, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let refused = || Error::Unsupported(format!("{reference}: {trait_name}.{action}"));
        let mut parts = reference.split(':');
        let n: u32 = parts.next().filter(|p| *p == "lp").and_then(|_| parts.next()).and_then(|n| n.parse().ok()).ok_or_else(refused)?;
        let base = format!("/api/loadpoints/{n}");
        let limit = params.get("limit").and_then(Value::as_i64).map(|a| format!("{base}/maxcurrent/{}", a.clamp(6, 32)));
        let mut paths = vec![];
        match (parts.next(), trait_name, action) {
            (None, "ev.charger", "set_limit") => paths.push(limit.ok_or_else(|| Error::Invalid("`limit` is required".into()))?),
            (None, "ev.charger", "start") => {
                paths.extend(limit);
                if let Some(e) = params.get("energy").and_then(Value::as_f64).filter(|e| *e > 0.0) {
                    paths.push(format!("{base}/limitenergy/{e}"));
                }
                paths.push(format!("{base}/mode/now"));
            }
            (None, "ev.charger", "stop") => paths.push(format!("{base}/mode/off")),
            (Some("mode"), "generic.select", "set") => {
                let wanted = params.get("value").and_then(Value::as_str).unwrap_or_default();
                if !MODES.contains(&wanted) {
                    return Err(Error::Invalid(format!("{wanted}: no such mode")));
                }
                paths.push(format!("{base}/mode/{wanted}"));
            }
            (Some("limit"), "generic.number", "set") => {
                let soc = params.get("value").and_then(Value::as_f64).unwrap_or(100.0).round().clamp(0.0, 100.0);
                paths.push(format!("{base}/limitsoc/{soc}"));
            }
            _ => return Err(refused()),
        }
        for p in paths {
            self.call("POST", &p)?;
        }
        host::changed();
        Ok(())
    }
}

module!(Evcc);
