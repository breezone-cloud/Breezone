//! Synology NAS, on the local network: the Web API of DSM, as `py-synologydsm-api` (Home
//! Assistant) reads it. Nothing is changed on the NAS: neither restarted nor shut down from here.
//!
//!   SYNO.API.Info                 where each API is, and its versions (no account needed)
//!   SYNO.API.Auth                 a session, closed when the source is
//!   SYNO.DSM.Info                 its model, its temperature
//!   SYNO.Core.System.Utilization  processor, memory, network
//!   SYNO.Storage.CGI.Storage      volumes and disks

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use std::cell::RefCell;
use std::fmt::Write as _;

const TIMEOUT_MS: u32 = 10_000;
/// A refused account is left alone this long: DSM blocks an address after a few failures.
const REFUSED_S: i64 = 1_800;
/// The storage is read this rarely (as Home Assistant): each reading wakes the disks up.
const STORAGE_S: i64 = 900;

const AUTH: &str = "SYNO.API.Auth";
const INFO: &str = "SYNO.DSM.Info";
const LOAD: &str = "SYNO.Core.System.Utilization";
const STORAGE: &str = "SYNO.Storage.CGI.Storage";

/// Its reference, its name, its state.
type Measure = (String, String, State);

pub struct Synology {
    bases: Vec<String>,
    base: RefCell<Option<String>>,
    user: String,
    password: String,
    apis: RefCell<Value>,
    session: RefCell<Option<String>>,
    refused: RefCell<Option<(i64, String)>>,
    /// The storage, and when it was read.
    storage: RefCell<Option<(i64, Value)>>,
}

fn encode(s: &str) -> String {
    s.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// The state of a volume or of a disk, in words.
fn health(status: &str) -> String {
    match status {
        "normal" => "Normal",
        "attention" => "À surveiller",
        "warning" => "Avertissement",
        "degrade" | "degraded" => "Dégradé",
        "crashed" => "En panne",
        "background" | "syncing" | "data_scrubbing" | "scrubbing" => "Vérification en cours",
        "repairing" | "rebuilding" => "Réparation en cours",
        "not_use" | "initialized" => "Non utilisé",
        "sys_partition_failed" => "Partition système en panne",
        "failing" => "Bientôt en panne",
        s => return s.to_string(),
    }
    .into()
}

fn sensor(value: f64, unit: &str) -> State {
    let mut s = State::new();
    s.insert("value".into(), json!((value * 10.0).round() / 10.0));
    s.insert("unit".into(), json!(unit));
    s
}

fn words(text: String) -> State {
    let mut s = State::new();
    s.insert("text".into(), json!(text));
    s
}

fn degrees(t: f64) -> State {
    let mut s = State::new();
    s.insert("temperature".into(), json!(t));
    s
}

/// Each measure of the NAS.
fn measures(info: &Value, load: &Value, storage: &Value) -> Vec<Measure> {
    let mut out: Vec<Measure> = vec![];
    let cpu = &load["cpu"];
    if cpu["user_load"].is_number() {
        let total: f64 = ["user_load", "system_load", "other_load"].iter().filter_map(|k| number(&cpu[*k])).sum();
        out.push(("cpu".into(), "processeur".into(), sensor(total.min(100.0), "%")));
    }
    if let Some(v) = number(&load["memory"]["real_usage"]) {
        out.push(("memory".into(), "mémoire".into(), sensor(v, "%")));
    }
    let total = load["network"].as_array().into_iter().flatten().find(|n| n["device"] == "total");
    for (key, field, name) in [("network_down", "rx", "réseau reçu"), ("network_up", "tx", "réseau envoyé")] {
        // The NAS counts in bytes.
        if let Some(v) = total.and_then(|n| number(&n[field])) {
            out.push((key.into(), name.into(), sensor(v * 8.0 / 1e6, "Mbit/s")));
        }
    }
    if let Some(t) = number(&info["temperature"]).filter(|t| *t > 0.0) {
        out.push(("temperature".into(), "température".into(), degrees(t)));
    }
    for v in storage["volumes"].as_array().into_iter().flatten() {
        let Some(id) = v["id"].as_str() else { continue };
        let name = id.replace("volume_", "volume ");
        if let (Some(total), Some(used)) = (number(&v["size"]["total"]).filter(|t| *t > 0.0), number(&v["size"]["used"])) {
            out.push((format!("{id}/used"), format!("{name} occupé"), sensor(used * 100.0 / total, "%")));
        }
        if let Some(st) = v["status"].as_str() {
            out.push((format!("{id}/status"), format!("{name}, état"), words(health(st))));
        }
    }
    for d in storage["disks"].as_array().into_iter().flatten() {
        let Some(id) = d["id"].as_str() else { continue };
        let name = d["longName"].as_str().or_else(|| d["name"].as_str()).unwrap_or(id).to_string();
        if let Some(t) = number(&d["temp"]).filter(|t| *t > 0.0) {
            out.push((format!("{id}/temperature"), format!("{name}, température"), degrees(t)));
        }
        if let Some(st) = d["status"].as_str() {
            out.push((format!("{id}/status"), format!("{name}, état"), words(health(st))));
        }
    }
    out
}

impl Synology {
    fn fetch(&self, base: &str, method: &str, path: &str, body: Option<&str>) -> Result<Value> {
        let headers = [("Content-Type", "application/x-www-form-urlencoded")];
        let a = host::request_insecure(method, &format!("{base}/webapi/{path}"), if body.is_some() { &headers } else { &[] }, body.map(str::as_bytes), TIMEOUT_MS)?;
        match a.status {
            200 => a.json().map_err(|_| Error::Unsupported(format!("{base}: not a Synology NAS"))),
            s => Err(Error::Unreachable(format!("Synology: HTTP {s}"))),
        }
    }

    fn base(&self) -> Result<String> {
        if let Some(b) = self.base.borrow().clone() {
            return Ok(b);
        }
        let ask = format!("query.cgi?api=SYNO.API.Info&version=1&method=query&query={}", [AUTH, INFO, LOAD, STORAGE].join(","));
        let mut last = Error::Unreachable("Synology: no address".into());
        for b in &self.bases {
            match self.fetch(b, "GET", &ask, None) {
                Ok(v) if v["data"][AUTH].is_object() => {
                    *self.apis.borrow_mut() = v["data"].clone();
                    *self.base.borrow_mut() = Some(b.clone());
                    return Ok(b.clone());
                }
                Ok(_) => last = Error::Unsupported(format!("{b}: not a Synology NAS")),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    /// The path and the version of an API, no newer than `most`.
    fn api(&self, name: &str, most: i64) -> Result<(String, i64)> {
        let apis = self.apis.borrow();
        let a = &apis[name];
        let path = a["path"].as_str().ok_or_else(|| Error::Unsupported(format!("Synology: no {name}")))?;
        Ok((path.to_string(), a["maxVersion"].as_i64().unwrap_or(1).min(most)))
    }

    fn login(&self) -> Result<String> {
        if let Some((_, why)) = self.refused.borrow().as_ref().filter(|(at, _)| host::now() - at < REFUSED_S) {
            return Err(Error::Invalid(why.clone()));
        }
        let base = self.base()?;
        let (path, version) = self.api(AUTH, 7)?;
        // The account in the body only: the address of a request ends in the logs of the NAS.
        let route = format!("api={AUTH}&version={version}&method=login");
        let body = format!("{route}&session=Breezone&format=sid&account={}&passwd={}", encode(&self.user), encode(&self.password));
        let v = self.fetch(&base, "POST", &format!("{path}?{route}"), Some(&body))?;
        if let Some(sid) = v["data"]["sid"].as_str() {
            *self.session.borrow_mut() = Some(sid.to_string());
            return Ok(sid.to_string());
        }
        let code = v["error"]["code"].as_i64().unwrap_or(0);
        let why = match code {
            400 => "Synology : utilisateur ou mot de passe refusé",
            401 => "Synology : ce compte est désactivé",
            402 => "Synology : ce compte n'a pas le droit de se connecter",
            403 | 404 | 406 => "Synology : ce compte demande un code à usage unique ; créez pour Breezone un compte sans double authentification",
            407 => "Synology : le NAS bloque l'adresse de Breezone après trop d'essais (Panneau de configuration › Sécurité)",
            408..=410 => "Synology : le mot de passe de ce compte a expiré, changez-le dans DSM",
            411 => "Synology : ce compte est verrouillé après trop d'essais",
            _ => return Err(Error::Unreachable(format!("Synology: sign-in refused ({code})"))),
        };
        *self.refused.borrow_mut() = Some((host::now(), why.into()));
        Err(Error::Invalid(why.into()))
    }

    fn call(&self, name: &str, most: i64, method: &str) -> Result<Value> {
        let base = self.base()?;
        // The storage reads its method there.
        let action = if name == STORAGE { format!("&action={method}") } else { String::new() };
        for again in [false, true] {
            let kept = self.session.borrow().clone();
            let sid = match kept {
                Some(s) => s,
                None => self.login()?,
            };
            let (path, version) = self.api(name, most)?;
            let v = self.fetch(&base, "GET", &format!("{path}?api={name}&version={version}&method={method}{action}&_sid={}", encode(&sid)), None)?;
            if v["success"] == true {
                return Ok(v["data"].clone());
            }
            match v["error"]["code"].as_i64().unwrap_or(0) {
                // The session ended (time, restart, another address): once more with a new one.
                106 | 107 | 119 if !again => *self.session.borrow_mut() = None,
                105 => return Err(Error::Invalid("Synology : ce compte doit être administrateur du NAS".into())),
                c => return Err(Error::Unreachable(format!("Synology: {name} refused ({c})"))),
            }
        }
        Err(Error::Unreachable("Synology: the session does not hold".into()))
    }

    /// The volumes and the disks, as read last when it is recent or when only this fails (DSM is
    /// busy with its disks).
    fn storage(&self) -> Result<Value> {
        let kept = self.storage.borrow().clone();
        if let Some((_, v)) = kept.as_ref().filter(|(at, _)| host::now() - at < STORAGE_S) {
            return Ok(v.clone());
        }
        match self.call(STORAGE, 1, "load_info") {
            Ok(v) => {
                *self.storage.borrow_mut() = Some((host::now(), v.clone()));
                Ok(v)
            }
            Err(e @ Error::Invalid(_)) => Err(e),
            Err(_) => Ok(kept.map(|(_, v)| v).unwrap_or_default()),
        }
    }

    fn all(&self) -> Result<(Value, Vec<Measure>)> {
        let info = self.call(INFO, 2, "getinfo")?;
        let load = self.call(LOAD, 1, "get")?;
        let m = measures(&info, &load, &self.storage()?);
        Ok((info, m))
    }
}

impl Driver for Synology {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let address = config["host"].as_str().map(|h| h.trim().trim_end_matches('/')).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("the address is required".into()))?;
        let user = config["username"].as_str().map(str::trim).filter(|u| !u.is_empty()).ok_or_else(|| Error::Invalid("Synology : l'utilisateur est requis".into()))?;
        let password = secret
            .and_then(|s| s["password"].as_str().map(str::to_string))
            .filter(|p| !p.is_empty())
            .ok_or_else(|| Error::Invalid("Synology : le mot de passe est requis".into()))?;
        // HTTPS first: the password is in the first request.
        let bases = if address.starts_with("http://") || address.starts_with("https://") {
            vec![address.to_string()]
        } else if address.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok()) {
            vec![format!("https://{address}"), format!("http://{address}")]
        } else {
            vec![format!("https://{address}:5001"), format!("http://{address}:5000")]
        };
        Ok(Synology {
            bases,
            base: RefCell::default(),
            user: user.to_string(),
            password,
            apis: RefCell::default(),
            session: RefCell::default(),
            refused: RefCell::default(),
            storage: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let (info, all) = self.all()?;
        let model = info["model"].as_str().unwrap_or("NAS").to_string();
        let devices: Vec<DeviceInfo> = all
            .into_iter()
            .map(|(r, name, s)| {
                let t = if s.contains_key("temperature") { "environment.sensor@1" } else { "generic.sensor@1" };
                device(r, "sensor", &[t], format!("{model} – {name}"))
            })
            .collect();
        Ok(Described {
            model: format!("Synology {model}"),
            firmware: info["version_string"].as_str().map(str::to_string),
            identity: info["serial"].as_str().map(|s| format!("synology-{s}")),
            devices,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.all()?.1.into_iter().map(|(r, _, s)| (r, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn close(&self) {
        let (Some(base), Some(sid)) = (self.base.borrow().clone(), self.session.borrow_mut().take()) else { return };
        if let Ok((path, version)) = self.api(AUTH, 7) {
            let _ = self.fetch(&base, "GET", &format!("{path}?api={AUTH}&version={version}&method=logout&session=Breezone&_sid={}", encode(&sid)), None);
        }
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let a = host::request("GET", &format!("http://{host_}:5000/webapi/query.cgi?api=SYNO.API.Info&version=1&method=query&query={AUTH}"), &[], None, 3_000).ok()?;
        let v = a.json().ok()?;
        v["data"][AUTH].is_object().then(|| Found { model: "Synology".into(), note: Some("compte administrateur du NAS, sans double authentification".into()), ..Found::default() })
    }

    fn diagnostic(&self) -> Result<Value> {
        let (info, all) = self.all()?;
        Ok(json!({"model": info["model"], "version": info["version_string"], "measures": all.iter().map(|(r, ..)| r).collect::<Vec<_>>()}))
    }
}

module!(Synology);
