//! The requests to Comfort Cloud.
//!
//! The service only answers to the current version of the app, and to its signature: when it
//! refuses them, both are asked for again (the version to the App Store, the words of the
//! signature to Panasonic), at most once an hour.

use crate::key;
use breezone_module_sdk::{host, json, Error, Result, Value};
use std::cell::Cell;

const API: &str = "https://accsmart.panasonic.com";
const WORDS: &str = "https://accsmart.panasonic.com/resources/Initialize/V_5_0_0/initialize_android.json";
/// The Comfort Cloud app in the App Store: its versions are those of the Android app.
const STORE: &str = "https://itunes.apple.com/lookup?id=1348640525";
pub const ACCOUNT: &str = "panasonic";
pub const AGENT: &str = "okhttp/4.10.0";
pub const TIMEOUT_MS: u32 = 15_000;
/// Nothing is asked for that long once the service says that it is asked too much.
const REST_S: i64 = 3600;
const RENEW_S: i64 = 3600;

/// Those of the app 5.1.2.
const VERSION: &str = "5.1.2";
const APP_HASH: &str = "d2bf5231251384fb684dacf71344674b";
const INSERT: &str = "cfc";

pub const LINK: &str = "Panasonic: link the account in Settings › Accounts and services";
pub const REFUSED: &str = "Panasonic refuses this account: link it again in Settings › Accounts and services";
pub const TERMS: &str = "Panasonic has new terms of use: accept them in the Comfort Cloud app";
pub const BUSY: &str = "Panasonic receives too many requests: nothing is asked for an hour";

pub fn field(v: &Value, name: &str) -> Option<String> {
    v[name].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// The code of an error, as the service tells it.
fn code(v: &Value) -> Option<i64> {
    v["code"].as_i64().or_else(|| v["code"].as_str()?.parse().ok())
}

pub fn reason(v: &Value) -> String {
    code(v).map(|c| c.to_string()).or_else(|| field(v, "error")).map(|c| format!(", {c}")).unwrap_or_default()
}

/// What the service answers to one request: its answer, or why it refuses this one.
pub type Answer = std::result::Result<Value, String>;

#[derive(Default)]
pub struct Cloud {
    until: Cell<i64>,
    renewed_at: Cell<i64>,
}

impl Cloud {
    /// The version of the app and the words of the signature now, kept in the account.
    fn renew(&self) -> Result<()> {
        self.renewed_at.set(host::now());
        let get =
            |url: &str| host::request("GET", url, &[("User-Agent", "G-RAC")], None, TIMEOUT_MS).ok().filter(|a| a.status == 200).and_then(|a| a.json().ok()).unwrap_or(Value::Null);
        let words = get(WORDS);
        let word = |k: &str| words[k].as_str().and_then(key::open);
        let version = get(STORE)["results"][0]["version"].as_str().filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.')).map(str::to_string);
        let mut found = json!({});
        for (k, v) in [("app_version", version), ("app_hash", word("appNameHash")), ("app_insert", word("keyInsertString"))] {
            if let Some(v) = v {
                found[k] = json!(v);
            }
        }
        host::account_update(&found)
    }

    fn once(method: &str, path: &str, body: Option<&str>) -> Result<host::Answer> {
        let access = host::access_token().map_err(|e| if format!("{e:?}").contains("refuses the refresh token") { Error::Invalid(REFUSED.into()) } else { e })?;
        let account = host::account(ACCOUNT).map_err(|_| Error::Invalid(LINK.into()))?;
        let known = |k: &str, or: &str| field(&account, k).unwrap_or_else(|| or.to_string());
        let now = host::now();
        let sign = key::sign(now, &access, &key::salt(&known("app_hash", APP_HASH)), &known("app_insert", INSERT));
        let (stamp, bearer, version) = (key::stamp(now), format!("Bearer {access}"), known("app_version", VERSION));
        let client = field(&account, "app_client");
        let mut headers = vec![
            ("Accept", "application/json; charset=utf-8"),
            ("Content-Type", "application/json"),
            ("User-Agent", "G-RAC"),
            ("X-App-Name", "Comfort Cloud"),
            ("X-App-Type", "1"),
            ("X-App-Version", &version),
            ("X-App-Timestamp", &stamp),
            ("X-Cfc-Api-Key", &sign),
            ("X-User-Authorization-V2", &bearer),
        ];
        if let Some(c) = &client {
            headers.push(("X-Client-Id", c));
        }
        host::request(method, &format!("{API}{path}"), &headers, body.map(str::as_bytes), TIMEOUT_MS)
    }

    /// A request, made again once what made the service refuse it is renewed. An error is for
    /// every request; what only this one meets is told in the answer.
    pub fn ask(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Answer> {
        if host::now() < self.until.get() {
            return Err(Error::Unreachable(BUSY.into()));
        }
        let body = body.map(Value::to_string);
        let mut access_renewed = false;
        loop {
            let a = Self::once(method, path, body.as_deref())?;
            let v = a.json().unwrap_or(Value::Null);
            let why = code(&v);
            return match (a.status, why) {
                (200..=299, _) if v.is_null() => Ok(Err("unexpected answer".into())),
                (200..=299, _) => Ok(Ok(v)),
                (_, Some(4103)) => Err(Error::Invalid(TERMS.into())),
                (429, _) => {
                    self.until.set(host::now() + REST_S);
                    Err(Error::Unreachable(BUSY.into()))
                }
                (401, w) if w != Some(4106) && !access_renewed => {
                    access_renewed = true;
                    host::account_update(&json!({"expires_at": 0}))?;
                    continue;
                }
                (401, _) if host::now() - self.renewed_at.get() >= RENEW_S => {
                    self.renew()?;
                    continue;
                }
                (401, _) => Err(Error::Unreachable(format!("Panasonic: HTTP 401{}", reason(&v)))),
                (s, _) => Ok(Err(format!("HTTP {s}{}", reason(&v)))),
            };
        }
    }

    pub fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        self.ask(method, path, body)?.map_err(|e| Error::Unreachable(format!("Panasonic: {e}")))
    }

    /// Opens the service to a new access.
    pub fn enter(&self) -> Result<()> {
        let v = self.call("POST", "/auth/v2/login", Some(&json!({"language": 0})))?;
        let client = field(&v, "clientId").ok_or_else(|| Error::Unreachable("Panasonic: unexpected answer while signing in (no client)".into()))?;
        host::account_update(&json!({"app_client": client}))
    }
}
