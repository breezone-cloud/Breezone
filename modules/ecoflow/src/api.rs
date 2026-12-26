//! The official API of EcoFlow: each request is signed with the secret key of the user.

use breezone_module_sdk::{host, json, Error, Result, Value};
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

pub const ACCOUNT: &str = "ecoflow";
const TIMEOUT_MS: u32 = 20_000;
const REFUSED: &str = "EcoFlow refuses these keys: check them, and the region of the account";

pub struct Keys {
    pub base: String,
    access: String,
    secret: String,
}

/// What a request carries, one `name=value` for each value, by name: how EcoFlow signs it.
fn flat(at: &str, v: &Value, out: &mut Vec<(String, String)>) {
    match v {
        Value::Object(o) => {
            for (k, v) in o {
                flat(&if at.is_empty() { k.clone() } else { format!("{at}.{k}") }, v, out);
            }
        }
        Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| flat(&format!("{at}[{i}]"), v, out)),
        Value::String(s) => out.push((at.into(), s.clone())),
        v => out.push((at.into(), v.to_string())),
    }
}

fn joined(v: &Value) -> String {
    let mut all = vec![];
    flat("", v, &mut all);
    all.sort();
    all.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&")
}

pub fn sign(keys: &Keys, nonce: &str, at: &str, params: &Value) -> Result<String> {
    let said = joined(params);
    let and = if said.is_empty() { "" } else { "&" };
    let said = format!("{said}{and}accessKey={}&nonce={nonce}&timestamp={at}", keys.access);
    let mut mac = Hmac::<Sha256>::new_from_slice(keys.secret.as_bytes()).map_err(|_| Error::Invalid(REFUSED.into()))?;
    mac.update(said.as_bytes());
    Ok(mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect())
}

impl Keys {
    pub fn new(base: &str, access: &str, secret: &str) -> Keys {
        Keys { base: base.into(), access: access.into(), secret: secret.into() }
    }

    pub fn kept() -> Result<Keys> {
        let a = host::account(ACCOUNT).map_err(|_| Error::Invalid("EcoFlow: connect the account in Settings › Accounts and services".into()))?;
        let text = |k: &str| a[k].as_str().map(str::trim).filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_graphic()));
        let (Some(access), Some(secret)) = (text("access_key"), text("secret_key")) else {
            return Err(Error::Invalid("EcoFlow: the access key and the secret key are required".into()));
        };
        let base = if text("region") == Some("us") { "https://api-a.ecoflow.com" } else { "https://api-e.ecoflow.com" };
        Ok(Keys::new(base, access, secret))
    }

    fn call(&self, method: &str, path: &str, params: &Value) -> Result<Value> {
        let mut random = [0u8; 4];
        getrandom::fill(&mut random).map_err(|e| Error::Unreachable(e.to_string()))?;
        let nonce = (100_000 + u32::from_le_bytes(random) % 900_000).to_string();
        let at = (host::now() * 1000).to_string();
        let sign = sign(self, &nonce, &at, params)?;
        let headers = [("accessKey", self.access.as_str()), ("nonce", &nonce), ("timestamp", &at), ("sign", &sign), ("Content-Type", "application/json;charset=UTF-8")];
        let get = method == "GET";
        let query = if get && params.as_object().is_some_and(|p| !p.is_empty()) { format!("?{}", joined(params)) } else { String::new() };
        let body = (!get).then(|| params.to_string());
        let a = host::request(method, &format!("{}/iot-open/sign{path}{query}", self.base), &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
        let v = a.json().map_err(|_| Error::Unreachable(format!("EcoFlow: HTTP {}", a.status)))?;
        let code = v["code"].as_str().map_or_else(|| v["code"].to_string(), str::to_string);
        match code.as_str() {
            "0" => Ok(v["data"].clone()),
            // The access key, then the signature.
            "8513" | "8521" => Err(Error::Invalid(REFUSED.into())),
            _ => Err(Error::Unreachable(format!("EcoFlow: {} ({code})", v["message"].as_str().unwrap_or("refused")))),
        }
    }

    /// Serial number, name, online.
    pub fn devices(&self) -> Result<Vec<(String, String, bool)>> {
        let v = self.call("GET", "/device/list", &json!({}))?;
        let read = |d: &Value| {
            let sn = d["sn"].as_str().filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))?;
            let name = d["deviceName"].as_str().or(d["productName"].as_str()).map(str::trim).filter(|n| !n.is_empty()).unwrap_or("EcoFlow");
            Some((sn.to_string(), name.to_string(), d["online"] == 1))
        };
        Ok(v.as_array().into_iter().flatten().filter_map(read).collect())
    }

    pub fn quota(&self, sn: &str) -> Result<Value> {
        self.call("GET", "/device/quota/all", &json!({"sn": sn}))
    }

    pub fn set(&self, sn: &str, command: &Value) -> Result<()> {
        let mut body = command.clone();
        body["sn"] = json!(sn);
        self.call("PUT", "/device/quota", &body).map(|_| ())
    }
}
