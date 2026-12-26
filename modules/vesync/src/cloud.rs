//! The cloud of VeSync, as its app speaks to it: every answer is HTTP 200 with a `code`.
//!
//!   POST /globalPlatform/api/accountAuth/v1/authByPWDOrOTM            e-mail, MD5 of the password → authorizeCode
//!   POST /user/api/accountManage/v1/loginByAuthorizeCode4Vesync       authorizeCode → token, accountID;
//!        -11260022: the account lives on the other server, asked again there with its `bizToken`
//!   POST /cloud/v1/deviceManaged/devices                              every device
//!   POST /cloud/v2/deviceManaged/bypassV2   {payload: {method, source, data}} → {result: {code, result}}
//!   POST /cloud/v1/deviceManaged/{deviceDetail|deviceStatus}          the first plugs
//!
//! The session is kept with the account: a restart does not sign in again.

use breezone_module_sdk::{host, json, Error, Result, Value};
use md5::{Digest, Md5};
use std::cell::RefCell;

const APP: &str = "5.6.60";
const APP_ID: &str = "eldodkfj";
const TIMEOUT_MS: u32 = 12_000;
const OTHER_REGION: i64 = -11_260_022;
/// A password refused is not tried again before this: VeSync would lock the account.
const REFUSED_S: i64 = 3_600;
/// The password kept once checked: what the sign-in sends, never what was typed.
const HASHED: &str = "md5:";

fn md5(s: &str) -> String {
    Md5::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hashed(password: &str) -> String {
    if password.starts_with(HASHED) {
        password.into()
    } else {
        format!("{HASHED}{}", md5(password))
    }
}

fn base(region: &str) -> &'static str {
    if region == "us" {
        "https://smartapi.vesync.com"
    } else {
        "https://smartapi.vesync.eu"
    }
}

fn region_of(country: &str) -> &'static str {
    if matches!(country, "US" | "CA" | "MX" | "JP") {
        "us"
    } else {
        "eu"
    }
}

/// What a code of VeSync means for us; the last three digits are a detail.
#[derive(Debug, PartialEq)]
enum Why {
    Password,
    Session,
    Busy,
    Offline,
    Other,
}

fn why(code: i64) -> Why {
    match (code, code / 1000 * 1000) {
        (_, -11_201_000 | -11_202_000 | -11_200_000) => Why::Password,
        (_, -11_001_000) => Why::Session,
        (_, -11_003_000 | -16_906_000) => Why::Busy,
        (11 | 4_041_004, _) | (_, -11_300_000 | -11_302_000) => Why::Offline,
        _ => Why::Other,
    }
}

fn told(code: i64, v: &Value) -> Error {
    match why(code) {
        Why::Password => Error::Invalid("VeSync: e-mail or password refused".into()),
        Why::Session => Error::Unreachable("VeSync: the session was refused twice".into()),
        Why::Busy => Error::Unreachable("VeSync: too many requests, trying again later".into()),
        Why::Offline => Error::Unreachable("VeSync: the device is not connected".into()),
        Why::Other => Error::Unreachable(format!("VeSync: {} (code {code})", v["msg"].as_str().unwrap_or("refused"))),
    }
}

/// Whether an error is of one device only, the others may be read.
pub fn of_one_device(e: &Error) -> bool {
    matches!(e, Error::Unreachable(m) if m.contains("not connected") || m.contains("(code "))
}

fn post(region: &str, path: &str, body: &Value) -> Result<(i64, Value)> {
    let headers = [("Content-Type", "application/json; charset=UTF-8"), ("User-Agent", "okhttp/3.12.1")];
    let a = host::request("POST", &format!("{}{path}", base(region)), &headers, Some(body.to_string().as_bytes()), TIMEOUT_MS)?;
    let v = a.json().ok().filter(|_| a.status == 200).ok_or_else(|| Error::Unreachable(format!("VeSync: HTTP {}", a.status)))?;
    let code = v["code"].as_i64().or_else(|| v["code"].as_str()?.parse().ok()).ok_or_else(|| Error::Unreachable("VeSync: unexpected answer".into()))?;
    Ok((code, v))
}

#[derive(Debug, Clone, PartialEq)]
struct Session {
    token: String,
    account: String,
    country: String,
    region: String,
}

/// A device of the account.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    pub cid: String,
    pub uuid: String,
    pub module: String,
    pub kind: String,
    pub name: String,
}

#[derive(Default)]
pub struct Cloud {
    /// The password refused, and when.
    refused: RefCell<Option<(String, i64)>>,
}

impl Cloud {
    fn sign_in(&self) -> Result<Session> {
        let a = host::account("vesync")?;
        let text = |k: &str| a[k].as_str().map(str::trim).filter(|t| !t.is_empty());
        let (Some(email), Some(password)) = (text("email"), text("password")) else {
            return Err(Error::Invalid("VeSync: the e-mail and the password of the account are required".into()));
        };
        if self.refused.borrow().as_ref().is_some_and(|(p, at)| p == password && host::now() < at + REFUSED_S) {
            return Err(Error::Invalid("VeSync: e-mail or password refused".into()));
        }
        let hash = hashed(password);
        let mut country = text("country").unwrap_or("FR").to_uppercase();
        let mut region = region_of(&country).to_string();
        let common = |country: &str, step: u32| {
            json!({
                "acceptLanguage": "en", "accountID": "", "clientInfo": "Breezone", "clientType": "vesyncApp", "clientVersion": format!("VeSync {APP}"), "debugMode": false,
                "osInfo": "Android", "terminalId": format!("2{}", md5(&format!("breezone {email}"))), "timeZone": "Europe/Paris", "token": "", "userCountryCode": country,
                "traceId": format!("APP{}-{step:05}", host::now())
            })
        };
        let with = |mut v: Value, more: Value| {
            if let (Some(v), Some(more)) = (v.as_object_mut(), more.as_object()) {
                v.extend(more.clone());
            }
            v
        };
        let asked = with(
            common(&country, 1),
            json!({"email": email, "method": "authByPWDOrOTM", "password": hash.trim_start_matches(HASHED), "authProtocolType": "generic", "appID": APP_ID, "sourceAppID": APP_ID}),
        );
        let (code, v) = post(&region, "/globalPlatform/api/accountAuth/v1/authByPWDOrOTM", &asked)?;
        if code != 0 {
            if why(code) == Why::Password {
                self.refused.replace(Some((password.into(), host::now())));
            }
            return Err(told(code, &v));
        }
        let mut asked = json!({"method": "loginByAuthorizeCode4Vesync", "authorizeCode": v["result"]["authorizeCode"], "emailSubscriptions": false});
        for step in 2..4 {
            let (code, v) = post(&region, "/user/api/accountManage/v1/loginByAuthorizeCode4Vesync", &with(common(&country, step), asked.clone()))?;
            let r = &v["result"];
            if code == OTHER_REGION && step == 2 {
                country = r["countryCode"].as_str().unwrap_or(&country).to_string();
                region = r["currentRegion"].as_str().map(str::to_lowercase).filter(|r| r == "us" || r == "eu").unwrap_or_else(|| region_of(&country).into());
                asked = with(asked, json!({"bizToken": r["bizToken"], "regionChange": "lastRegion"}));
                continue;
            }
            if code != 0 {
                return Err(told(code, &v));
            }
            let (Some(token), Some(account)) = (r["token"].as_str(), r["accountID"].as_str()) else {
                return Err(Error::Unreachable("VeSync: unexpected answer".into()));
            };
            let s = Session { token: token.into(), account: account.into(), country: r["countryCode"].as_str().unwrap_or(&country).into(), region };
            host::account_update(&json!({"session": {"token": s.token, "account": s.account, "country": s.country, "region": s.region, "of": md5(&format!("{email} {hash}"))}}))?;
            return Ok(s);
        }
        Err(Error::Unreachable("VeSync: the region of the account is not found".into()))
    }

    /// The session kept, if it is of the account as it is now.
    fn kept() -> Option<Session> {
        let a = host::account("vesync").ok()?;
        let text = |k: &str| a["session"][k].as_str().map(str::to_string);
        let of = md5(&format!("{} {}", a["email"].as_str()?.trim(), hashed(a["password"].as_str()?.trim())));
        (a["session"]["of"] == of).then_some(Session { token: text("token")?, account: text("account")?, country: text("country")?, region: text("region")? })
    }

    fn call(&self, path: &str, mut body: Value) -> Result<Value> {
        for attempt in 0..2 {
            let kept = Self::kept().filter(|_| attempt == 0);
            let s = match kept {
                Some(s) => s,
                None => self.sign_in()?,
            };
            if let Some(b) = body.as_object_mut() {
                let common = json!({
                    "acceptLanguage": "en", "accountID": s.account, "appVersion": APP, "phoneBrand": "Breezone", "phoneOS": "Android", "timeZone": "Europe/Paris", "token": s.token,
                    "traceId": host::now().to_string(), "userCountryCode": s.country, "debugMode": false
                });
                b.extend(common.as_object().cloned().unwrap_or_default());
            }
            let (code, v) = post(&s.region, path, &body)?;
            if code == 0 {
                return Ok(v["result"].clone());
            }
            if why(code) != Why::Session || attempt == 1 {
                return Err(told(code, &v));
            }
        }
        Err(Error::Unreachable("VeSync: the session was refused twice".into()))
    }

    pub fn devices(&self) -> Result<Vec<Listed>> {
        let mut out = vec![];
        for page in 1..=5 {
            let v = self.call("/cloud/v1/deviceManaged/devices", json!({"method": "devices", "pageNo": page, "pageSize": 100}))?;
            let list = v["list"].as_array().cloned().unwrap_or_default();
            out.extend(list.iter().filter_map(|d| {
                let text = |k: &str| d[k].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
                let kind = text("deviceType")?;
                Some(Listed {
                    cid: text("cid").or(text("uuid")).or(text("macID"))?,
                    uuid: text("uuid").unwrap_or_default(),
                    module: text("configModule").unwrap_or_default(),
                    name: text("deviceName").unwrap_or_else(|| kind.clone()),
                    kind,
                })
            }));
            if list.len() < 100 {
                break;
            }
        }
        Ok(out)
    }

    fn of(d: &Listed, more: Value) -> Value {
        let mut v = json!({"cid": d.cid, "configModule": d.module, "configModel": d.module, "deviceId": d.cid});
        if let (Some(v), Some(more)) = (v.as_object_mut(), more.as_object()) {
            v.extend(more.clone());
        }
        v
    }

    pub fn bypass(&self, d: &Listed, method: &str, data: Value) -> Result<Value> {
        let v = self.call("/cloud/v2/deviceManaged/bypassV2", Self::of(d, json!({"method": "bypassV2", "payload": {"method": method, "source": "APP", "data": data}})))?;
        match v["code"].as_i64().unwrap_or(0) {
            0 => Ok(v["result"].clone()),
            code => Err(told(code, &v)),
        }
    }

    pub fn first_plugs(&self, d: &Listed, method: &str, more: Value) -> Result<Value> {
        let mut body = Self::of(d, more);
        body["uuid"] = json!(d.uuid);
        body["method"] = json!(method);
        self.call(&format!("/cloud/v1/deviceManaged/{method}"), body)
    }
}
