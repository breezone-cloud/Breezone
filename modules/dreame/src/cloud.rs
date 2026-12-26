//! The cloud of the Dreamehome app (`https://<region>.iot.dreame.tech:13267`).
//!
//!   POST /dreame-auth/oauth/token                          the account (password, or refresh token) → tokens
//!   POST /dreame-user-iot/iotuserbind/device/listV2        every device
//!   POST /dreame-iot-com-<node>/device/sendCommand         a request to one robot: `get_properties`,
//!        `set_properties`, `action`; `<node>` is the first label of its `bindDomain`
//!
//! The password goes as `md5(password + salt)`, as the app does, and only this is kept. So is the
//! session: a restart does not sign in again.

use breezone_module_sdk::{host, json, serde_json, Error, Result, Value};
use md5::{Digest, Md5};
use std::cell::{Cell, RefCell};

const REGIONS: [&str; 6] = ["eu", "us", "cn", "ru", "sg", "kr"];
const SALT: &str = "RAylYC%fmSKp7%Tq";
/// The public client of the app.
const CLIENT: &str = "Basic ZHJlYW1lX2FwcHYxOkFQXmR2QHpAU1FZVnhOODg=";
const AGENT: &str = "Dreame_Smarthome/2.1.9 (iPhone; iOS 18.4.1; Scale/3.00)";
/// Asked by the Chinese servers only.
const CHINA: &str = "1c80b3787b2266776bcdc481f37d8fa42ba10a30af81a6df-1";
const TENANT: &str = "000000";
const TIMEOUT_MS: u32 = 15_000;
/// A password refused is not tried again before this.
const REFUSED_S: i64 = 3_600;
/// The password kept once checked: what the app sends, never what was typed.
const HASHED: &str = "md5:";

fn md5(s: &str) -> String {
    Md5::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hashed(password: &str) -> String {
    if password.starts_with(HASHED) {
        password.into()
    } else {
        format!("{HASHED}{}", md5(&format!("{password}{SALT}")))
    }
}

/// The servers of a country; a region of the app itself is taken as it is.
pub fn region_of(country: &str) -> &'static str {
    let c = country.trim().to_lowercase();
    match c.as_str() {
        "ca" | "mx" | "br" | "ar" | "cl" | "co" => "us",
        "by" | "kz" => "ru",
        "au" | "nz" | "jp" | "tw" | "hk" | "th" | "vn" | "my" | "id" | "ph" | "in" => "sg",
        _ => REGIONS.into_iter().find(|r| *r == c).unwrap_or("eu"),
    }
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn refused() -> Error {
    Error::Invalid("Dreame refuse l'e-mail ou le mot de passe".into())
}

/// Whether an error is of one robot only, the others may be read.
pub fn of_one_robot(e: &Error) -> bool {
    matches!(e, Error::Unreachable(m) if m.starts_with("robot : "))
}

/// The account as it is typed.
struct Login {
    email: String,
    password: String,
    region: &'static str,
}

impl Login {
    fn read(a: &Value) -> Result<Login> {
        let text = |k: &str| a[k].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
        let (Some(email), Some(password)) = (text("email"), text("password")) else {
            return Err(Error::Invalid("l'e-mail et le mot de passe du compte Dreame sont requis".into()));
        };
        Ok(Login { email, password: hashed(&password), region: region_of(&text("country").unwrap_or_else(|| "FR".into())) })
    }

    /// What a session is of: another account, password or region ends it.
    fn mark(&self) -> String {
        md5(&format!("{} {} {}", self.email, self.password, self.region))
    }
}

/// A robot of the account.
#[derive(Debug, Clone, PartialEq)]
pub struct Robot {
    pub did: String,
    pub name: String,
    pub model: String,
    pub firmware: String,
    node: String,
}

#[derive(Default)]
pub struct Cloud {
    /// The account whose password was refused, and when.
    refused: RefCell<Option<(String, i64)>>,
    asked: Cell<i64>,
}

impl Cloud {
    fn headers(region: &str, tenant: &str) -> Vec<(String, String)> {
        let mut h = vec![("Accept", "*/*"), ("User-Agent", AGENT), ("Authorization", CLIENT), ("Tenant-Id", tenant)];
        if region == "cn" {
            h.push(("Dreame-Rlc", CHINA));
        }
        h.into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    fn post(region: &str, path: &str, headers: &[(String, String)], body: Option<&str>) -> Result<(u16, Value)> {
        let h: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let a = host::request("POST", &format!("https://{region}.iot.dreame.tech:13267{path}"), &h, body.map(str::as_bytes), TIMEOUT_MS)?;
        Ok((a.status, serde_json::from_slice(&a.body).unwrap_or(Value::Null)))
    }

    /// Asks for a session: `None` when a refresh token is no longer taken.
    fn grant(l: &Login, tenant: &str, grant: &[(&str, &str)]) -> Result<Option<Value>> {
        let mut h = Self::headers(l.region, tenant);
        h.push(("Content-Type".into(), "application/x-www-form-urlencoded".into()));
        let form = [("platform", "IOS"), ("scope", "all")].iter().chain(grant).map(|(k, v)| format!("{k}={}", url_encode(v))).collect::<Vec<_>>().join("&");
        let (status, v) = Self::post(l.region, "/dreame-auth/oauth/token", &h, Some(&form))?;
        if let (200, Some(access)) = (status, v["access_token"].as_str()) {
            let lifetime = v["expires_in"].as_i64().filter(|s| *s > 0).unwrap_or(3_600);
            let session = json!({
                "access": access,
                "until": host::now() + (lifetime - 120).max(lifetime / 2),
                "refresh": v["refresh_token"],
                "tenant": v["tenant_id"].as_str().unwrap_or(tenant),
                "of": l.mark(),
            });
            host::account_update(&json!({"session": session}))?;
            return Ok(Some(session));
        }
        match status {
            400..=403 => Ok(None),
            s => Err(Error::Unreachable(format!("Dreame : HTTP {s} à la connexion"))),
        }
    }

    /// A session: the one kept, renewed, or a new one.
    fn session(&self, l: &Login, a: &Value, renew: bool) -> Result<Value> {
        let kept = Some(&a["session"]).filter(|s| s["of"] == l.mark());
        if let Some(s) = kept {
            if !renew && s["until"].as_i64().is_some_and(|t| host::now() < t) {
                return Ok(s.clone());
            }
            if let Some(refresh) = s["refresh"].as_str() {
                if let Some(s) = Self::grant(l, s["tenant"].as_str().unwrap_or(TENANT), &[("grant_type", "refresh_token"), ("refresh_token", refresh)])? {
                    return Ok(s);
                }
            }
        }
        if self.refused.borrow().as_ref().is_some_and(|(of, at)| *of == l.mark() && host::now() < at + REFUSED_S) {
            return Err(refused());
        }
        let password = l.password.trim_start_matches(HASHED);
        match Self::grant(l, TENANT, &[("grant_type", "password"), ("username", &l.email), ("password", password), ("type", "account")])? {
            Some(s) => Ok(s),
            None => {
                self.refused.replace(Some((l.mark(), host::now())));
                Err(refused())
            }
        }
    }

    fn call(&self, path: &str, body: Option<&Value>) -> Result<Value> {
        for renew in [false, true] {
            let a = host::account("dreame")?;
            let l = Login::read(&a)?;
            let s = self.session(&l, &a, renew)?;
            let mut h = Self::headers(l.region, s["tenant"].as_str().unwrap_or(TENANT));
            h.push(("Content-Type".into(), "application/json".into()));
            h.push(("Dreame-Auth".into(), s["access"].as_str().unwrap_or_default().into()));
            let (status, v) = Self::post(l.region, path, &h, body.map(Value::to_string).as_deref())?;
            if status == 401 {
                continue;
            }
            if status != 200 || v.is_null() {
                return Err(Error::Unreachable(format!("Dreame : HTTP {status}")));
            }
            return Ok(v);
        }
        Err(Error::Unreachable("Dreame : session refusée deux fois".into()))
    }

    /// The robot vacuums of the account, and the names of its other devices.
    pub fn robots(&self) -> Result<(Vec<Robot>, Vec<String>)> {
        let v = self.call("/dreame-user-iot/iotuserbind/device/listV2", None)?;
        let records = v["data"]["page"]["records"].as_array().ok_or_else(|| Error::Unreachable(format!("Dreame : liste des appareils refusée (code {})", v["code"])))?;
        let (mut robots, mut others) = (vec![], vec![]);
        for r in records {
            let Some(did) = r["did"].as_str().map(str::to_string).or_else(|| r["did"].as_i64().map(|n| n.to_string())) else { continue };
            let text = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
            let model = text(&r["model"]).unwrap_or_default();
            let name = text(&r["customName"]).or_else(|| text(&r["deviceInfo"]["displayName"])).unwrap_or_else(|| model.clone());
            if model.contains(".vacuum.") {
                let node: String = r["bindDomain"].as_str().unwrap_or_default().chars().take_while(char::is_ascii_alphanumeric).collect();
                robots.push(Robot { did, name, model, firmware: text(&r["ver"]).unwrap_or_default(), node });
            } else {
                others.push(name);
            }
        }
        Ok((robots, others))
    }

    /// A request to a robot, and its result.
    pub fn send(&self, r: &Robot, method: &str, params: &Value) -> Result<Value> {
        let path = if r.node.is_empty() { "/dreame-iot-com/device/sendCommand".into() } else { format!("/dreame-iot-com-{}/device/sendCommand", r.node) };
        // Accepted without an answer: the app asks once more, so do we.
        for _ in 0..2 {
            self.asked.set(self.asked.get() % 100_000 + 1);
            let id = self.asked.get();
            let v = self.call(&path, Some(&json!({"did": r.did, "id": id, "data": {"did": r.did, "id": id, "method": method, "params": params}})))?;
            if !v["data"]["result"].is_null() {
                return Ok(v["data"]["result"].clone());
            }
            if v["success"] != true {
                return Err(Error::Unreachable(format!("robot : {} ne répond pas à Dreame (code {})", r.name, v["code"])));
            }
        }
        Err(Error::Unreachable(format!("robot : {} ne répond pas", r.name)))
    }
}
