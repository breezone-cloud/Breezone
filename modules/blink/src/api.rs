//! The API of the Blink app (not documented by Blink).

use breezone_module_sdk::{host, json, Error, Result, Value};

pub const ACCOUNT: &str = "blink";
pub const OAUTH: &str = "https://api.oauth.blink.com";
/// The Android app: the only one whose events come through the push service of Google.
pub const CLIENT: &str = "android";
pub const AGENT: &str = "Blink/60.0 (Breezone)";
const APP_VERSION: &str = "60.0 (29834864)";
const TIMEOUT_MS: u32 = 15_000;
const TOKEN_LASTS_S: i64 = 3600;

pub const REFUSED: &str = "Blink refuses this account: link it again in Settings › Accounts and services";
pub const TOO_MANY: &str = "Blink refuses more requests for now: try again later";
pub const TOO_OLD: &str = "Blink no longer accepts this version of the module: update it";
pub const BUSY: &str = "Blink is busy with another order: try again in a moment";

pub fn field(a: &Value, k: &str) -> Option<String> {
    a[k].as_str().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

fn site(tier: &str) -> String {
    format!("https://rest-{tier}.immedia-semi.com")
}

pub fn until(answer: &Value) -> i64 {
    host::now() + answer["expires_in"].as_i64().unwrap_or(TOKEN_LASTS_S) - 60
}

/// What Blink answers when it is asked an access.
pub fn token(form: &str) -> Result<(u16, Value)> {
    let headers = [("Content-Type", "application/x-www-form-urlencoded"), ("Accept", "application/json"), ("User-Agent", AGENT)];
    let a = host::request("POST", &format!("{OAUTH}/oauth/token"), &headers, Some(form.as_bytes()), TIMEOUT_MS)?;
    match a.status {
        426 => Err(Error::Invalid(TOO_OLD.into())),
        429 => Err(Error::Unreachable(TOO_MANY.into())),
        s if s >= 500 => Err(Error::Unreachable(format!("Blink: HTTP {s}"))),
        s => Ok((s, a.json().unwrap_or(Value::Null))),
    }
}

/// Where the account is: its server (`e002`, `prod`…) and its number.
pub fn home(access: &str) -> Result<(String, i64)> {
    let bearer = format!("Bearer {access}");
    let a = host::request("GET", &format!("{}/api/v1/users/tier_info", site("prod")), &[("Authorization", &bearer), ("User-Agent", AGENT)], None, TIMEOUT_MS)?;
    let v = a.json().unwrap_or(Value::Null);
    let tier = field(&v, "tier").filter(|t| t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    match (tier, v["account_id"].as_i64()) {
        (Some(tier), Some(id)) => Ok((tier, id)),
        _ => Err(Error::Unreachable(format!("Blink: where the account is stays unknown (HTTP {})", a.status))),
    }
}

/// The account as it is linked: who asks, where, with which access.
#[derive(Clone)]
pub struct Session {
    access: String,
    tier: String,
    pub account: i64,
    /// Tells a linked account from another, or from the same linked again.
    pub hardware: String,
}

impl Session {
    fn from(a: &Value) -> Option<(Self, i64)> {
        let s = Session { access: field(a, "access_token")?, tier: field(a, "tier")?, account: a["account_id"].as_i64()?, hardware: field(a, "hardware_id")? };
        Some((s, a["expires_at"].as_i64().unwrap_or(0)))
    }
}

/// The access of the account, renewed when it ends (or when `spent` was refused).
pub fn session(spent: Option<&str>) -> Result<Session> {
    let refused = || Error::Invalid(REFUSED.into());
    let a = host::account(ACCOUNT).map_err(|_| Error::Invalid("Blink: link the account in Settings › Accounts and services".into()))?;
    let (kept, ends) = Session::from(&a).ok_or_else(refused)?;
    if Some(kept.access.as_str()) != spent && ends > host::now() {
        return Ok(kept);
    }
    let refresh = field(&a, "refresh_token").ok_or_else(refused)?;
    let asked = [("grant_type", "refresh_token"), ("refresh_token", refresh.as_str()), ("client_id", CLIENT), ("scope", "client"), ("hardware_id", &kept.hardware)];
    let (status, answer) = token(&crate::signin::form(asked))?;
    if let Some(access) = field(&answer, "access_token").filter(|_| (200..300).contains(&status)) {
        let next = field(&answer, "refresh_token").unwrap_or(refresh);
        host::account_update(&json!({"access_token": access, "refresh_token": next, "expires_at": until(&answer)}))?;
        return Ok(Session { access, ..kept });
    }
    if !matches!(status, 400 | 401 | 403) {
        return Err(Error::Unreachable(format!("Blink: HTTP {status}")));
    }
    // Each serves once: another call may have renewed it meanwhile.
    let now = host::account(ACCOUNT)?;
    if field(&now, "refresh_token").is_some_and(|r| r != refresh) {
        if let Some((s, _)) = Session::from(&now) {
            return Ok(s);
        }
    }
    // Not asked again and again with what Blink refuses.
    host::account_update(&json!({"refresh_token": null, "access_token": null}))?;
    Err(refused())
}

fn send(method: &str, path: &str, body: Option<&Value>, timeout_ms: u32) -> Result<host::Answer> {
    let body = body.map(Value::to_string).or_else(|| (method != "GET").then(String::new));
    let once = |s: &Session| {
        let bearer = format!("Bearer {}", s.access);
        let mut headers = vec![("Authorization", bearer.as_str()), ("User-Agent", AGENT)];
        if body.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        let path = path.replace("{account}", &s.account.to_string());
        host::request(method, &format!("{}{path}", site(&s.tier)), &headers, body.as_deref().map(str::as_bytes), timeout_ms)
    };
    let s = session(None)?;
    let mut a = once(&s)?;
    if a.status == 401 {
        a = once(&session(Some(&s.access))?)?;
    }
    match a.status {
        200..=299 => Ok(a),
        401 => Err(Error::Invalid(REFUSED.into())),
        409 => Err(Error::Unreachable(BUSY.into())),
        426 => Err(Error::Invalid(TOO_OLD.into())),
        429 => Err(Error::Unreachable(TOO_MANY.into())),
        s => Err(Error::Unreachable(format!("Blink: HTTP {s}"))),
    }
}

/// A request of the API; `{account}` in its path is the number of the account.
pub fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let v = send(method, path, body, TIMEOUT_MS)?.json().unwrap_or(Value::Null);
    // An order refused with a 200: a system takes one at a time.
    if v["code"].as_i64() == Some(307) || v["message"].as_str().is_some_and(|m| m.to_lowercase().contains("busy")) {
        return Err(Error::Unreachable(BUSY.into()));
    }
    Ok(v)
}

pub fn picture(path: &str) -> Result<Vec<u8>> {
    let a = send("GET", path, None, TIMEOUT_MS)?;
    if a.body.starts_with(&[0xff, 0xd8]) {
        Ok(a.body)
    } else {
        Err(Error::Unreachable("Blink: no picture".into()))
    }
}

/// Asks Blink to send the events of the account to our address.
pub fn notify(token: &str) -> Result<()> {
    let me = call("GET", "/api/v2/users/info", None)?;
    let id = me["client_id"].as_i64().or_else(|| me["client_id"].as_str()?.parse().ok()).filter(|id| *id > 0);
    let id = id.ok_or_else(|| Error::Unreachable("Blink: our number stays unknown".into()))?;
    let asked = json!({"app_version": APP_VERSION, "os_version": "14", "client_name": "Breezone", "notification_key": token});
    call("POST", &format!("/clients/{id}/update"), Some(&asked)).map(|_| ())
}
