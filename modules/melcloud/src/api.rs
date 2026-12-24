//! The requests to MELCloud.

use breezone_module_sdk::{host, json, Error, Result, Value};
use std::cell::{Cell, RefCell};

const API: &str = "https://app.melcloud.com/Mitsubishi.Wifi.Client";
pub const ACCOUNT: &str = "melcloud";
const APP_VERSION: &str = "1.19.1.1";
const AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:73.0) Gecko/20100101 Firefox/73.0";
const TIMEOUT_MS: u32 = 15_000;
/// Nothing is asked for that long once the service says that it is asked too much.
const REST_S: i64 = 3600;

pub const WRONG: &str = "MELCloud refuses the e-mail or the password";
pub const LINK: &str = "MELCloud: link the account in Settings › Accounts and services";
pub const BUSY: &str = "MELCloud receives too many requests: nothing is asked for an hour";

/// What is known of the service, from one request to the next.
#[derive(Default)]
pub struct Cloud {
    until: Cell<i64>,
    /// The e-mail and password it refused: not tried again, it would lock the account.
    refused: RefCell<Option<(String, String)>>,
}

impl Cloud {
    fn send(&self, method: &str, path: &str, key: Option<&str>, body: Option<&Value>) -> Result<host::Answer> {
        if host::now() < self.until.get() {
            return Err(Error::Unreachable(BUSY.into()));
        }
        let mut headers = vec![
            ("Accept", "application/json, text/javascript, */*; q=0.01"),
            ("Content-Type", "application/json"),
            ("X-Requested-With", "XMLHttpRequest"),
            ("Cookie", "policyaccepted=true"),
            ("User-Agent", AGENT),
        ];
        if let Some(k) = key {
            headers.push(("X-MitsContextKey", k));
        }
        let body = body.map(Value::to_string);
        let a = host::request(method, &format!("{API}/{path}"), &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
        match a.status {
            200..=299 | 401 => Ok(a),
            429 => {
                self.until.set(host::now() + REST_S);
                Err(Error::Unreachable(BUSY.into()))
            }
            s => Err(Error::Unreachable(format!("MELCloud: HTTP {s}"))),
        }
    }

    /// Signs in and keeps the session in the account.
    pub fn sign_in(&self, account: &Value) -> Result<String> {
        let field = |k: &str| account[k].as_str().filter(|v| !v.trim().is_empty()).map(str::to_string);
        let (Some(email), Some(password)) = (field("email").map(|e| e.trim().to_string()), field("password")) else {
            return Err(Error::Invalid("MELCloud: the e-mail and the password of the account are required".into()));
        };
        let with = (email, password);
        if self.refused.borrow().as_ref() == Some(&with) {
            return Err(Error::Invalid(WRONG.into()));
        }
        let body = json!({"Email": with.0, "Password": with.1, "Language": 0, "AppVersion": APP_VERSION, "Persist": true, "CaptchaResponse": null});
        let a = self.send("POST", "Login/ClientLogin", None, Some(&body))?;
        let v = a.json().unwrap_or(Value::Null);
        if let Some(key) = v["LoginData"]["ContextKey"].as_str().filter(|k| !k.is_empty()) {
            host::account_update(&json!({"context_key": key}))?;
            return Ok(key.to_string());
        }
        match v["ErrorId"].as_i64() {
            Some(1) => {
                *self.refused.borrow_mut() = Some(with);
                Err(Error::Invalid(WRONG.into()))
            }
            Some(n) => Err(Error::Unreachable(format!("MELCloud does not open a session (error {n}): try again later"))),
            None => Err(Error::Unreachable("MELCloud: unexpected answer".into())),
        }
    }

    /// A request with the session, opened again once if it ended.
    pub fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let account = host::account(ACCOUNT).map_err(|_| Error::Invalid(LINK.into()))?;
        let known = account["context_key"].as_str().map(str::to_string);
        let fresh = known.is_none();
        let key = known.map_or_else(|| self.sign_in(&account), Ok)?;
        let mut a = self.send(method, path, Some(&key), body)?;
        if a.status == 401 && !fresh {
            a = self.send(method, path, Some(&self.sign_in(&account)?), body)?;
        }
        if a.status == 401 {
            return Err(Error::Unreachable("MELCloud ends the session at once: try again later".into()));
        }
        a.json().map_err(|_| Error::Unreachable("MELCloud: unexpected answer".into()))
    }
}
