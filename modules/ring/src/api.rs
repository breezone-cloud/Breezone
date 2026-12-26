//! The API of the Ring app (not documented by Ring) and its sign-in.

pub use breezone_module_fcm::{encode, uuid};
use breezone_module_sdk::{host, json, Error, Result, Value};

pub const ACCOUNT: &str = "ring";
pub const API: &str = "https://api.ring.com";
pub const SNAPSHOTS: &str = "https://app-snaps.ring.com";
/// The hubs and the live video are asked there, whatever the country.
const APP_API: &str = "https://prd-api-us.prd.rings.solutions/api/v1";
const OAUTH: &str = "https://oauth.ring.com/oauth/token";
pub const AGENT: &str = "android:com.ringapp";
const API_VERSION: &str = "11";
const TIMEOUT_MS: u32 = 15_000;

pub const SENT: &str = "Ring has sent a code by text message or e-mail: enter it in « Code », then connect again";
pub const AUTHENTICATOR: &str = "Ring asks for the code of your authenticator app: enter it in « Code », then connect again";
pub const WRONG_CODE: &str = "Ring refuses this code: empty « Code » and connect again to receive another";
pub const BAD_LOGIN: &str = "Ring refuses the e-mail or the password";
pub const REFUSED: &str = "Ring refuses this account: link it again in Settings › Accounts and services";
pub const TOO_MANY: &str = "Ring refuses more attempts for now: try again later";

fn field(a: &Value, k: &str) -> Option<String> {
    a[k].as_str().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

fn token(grant: Value, hardware: &str, code: &str) -> Result<(u16, Value)> {
    let mut asked = json!({"client_id": "ring_official_android", "scope": "client"});
    if let (Some(asked), Value::Object(grant)) = (asked.as_object_mut(), grant) {
        asked.extend(grant);
    }
    let headers =
        [("Content-Type", "application/json"), ("Accept", "application/json"), ("User-Agent", AGENT), ("hardware_id", hardware), ("2fa-support", "true"), ("2fa-code", code)];
    let a = host::request("POST", OAUTH, &headers, Some(asked.to_string().as_bytes()), TIMEOUT_MS)?;
    match a.status {
        429 => Err(Error::Unreachable(TOO_MANY.into())),
        s if s >= 500 => Err(Error::Unreachable(format!("Ring: HTTP {s}"))),
        s => Ok((s, a.json().unwrap_or(Value::Null))),
    }
}

/// The accesses Ring gave, kept in the account.
fn keep(answer: &Value) -> Result<String> {
    let (Some(access), Some(refresh)) = (field(answer, "access_token"), field(answer, "refresh_token")) else {
        return Err(Error::Unreachable("Ring: unexpected answer".into()));
    };
    let until = host::now() + answer["expires_in"].as_i64().unwrap_or(3600) - 60;
    host::account_update(&json!({"access_token": access, "refresh_token": refresh, "expires_at": until}))?;
    Ok(access)
}

/// Signs in with the password: Ring always asks for a code then, sent at the first attempt.
pub fn sign_in(account: &Value, email: &str, password: &str) -> Result<()> {
    // The code answers the device that asked for it; another account is another device.
    let kept = field(account, "hardware_id").filter(|_| field(account, "email_used").as_deref() == Some(email));
    let hardware = kept.map_or_else(uuid, Ok)?;
    let code = field(account, "code").unwrap_or_default();
    let (status, answer) = token(json!({"grant_type": "password", "username": email, "password": password}), &hardware, &code)?;
    let refused = match status {
        200..=299 => {
            host::account_update(&json!({"hardware_id": hardware, "email_used": email}))?;
            keep(&answer)?;
            return host::account_update(&json!({"password": null, "code": null}));
        }
        412 if code.is_empty() && answer["tsv_state"] == "totp" => AUTHENTICATOR,
        412 if code.is_empty() => SENT,
        400 | 412 if !code.is_empty() => WRONG_CODE,
        400 | 401 | 403 => return Err(Error::Invalid(BAD_LOGIN.into())),
        s => return Err(Error::Unreachable(format!("Ring: HTTP {s}"))),
    };
    host::account_update(&json!({"hardware_id": hardware, "email_used": email, "code": null, "resume": true}))?;
    Err(Error::Invalid(refused.into()))
}

/// The access of the account, renewed when it ends (or when `spent` was refused).
fn access(spent: Option<&str>) -> Result<(String, String)> {
    let a = host::account(ACCOUNT).map_err(|_| Error::Invalid("Ring: link the account in Settings › Accounts and services".into()))?;
    let hardware = field(&a, "hardware_id").ok_or_else(|| Error::Invalid(REFUSED.into()))?;
    if let Some(t) = field(&a, "access_token").filter(|t| Some(t.as_str()) != spent && a["expires_at"].as_i64().unwrap_or(0) > host::now()) {
        return Ok((t, hardware));
    }
    let refresh = field(&a, "refresh_token").ok_or_else(|| Error::Invalid(REFUSED.into()))?;
    let (status, answer) = token(json!({"grant_type": "refresh_token", "refresh_token": refresh}), &hardware, "")?;
    if (200..300).contains(&status) {
        return Ok((keep(&answer)?, hardware));
    }
    if answer["error"] != "invalid_grant" && status != 401 {
        return Err(Error::Unreachable(format!("Ring: HTTP {status}")));
    }
    // Each serves once: another call may have renewed it meanwhile.
    let now = host::account(ACCOUNT)?;
    if field(&now, "refresh_token").is_some_and(|r| r != refresh) {
        if let Some(t) = field(&now, "access_token") {
            return Ok((t, hardware));
        }
    }
    // Not asked again and again with what Ring refuses.
    host::account_update(&json!({"refresh_token": null, "access_token": null}))?;
    Err(Error::Invalid(REFUSED.into()))
}

pub fn hardware_id() -> Result<String> {
    Ok(access(None)?.1)
}

/// A request of the API; an answer it refuses for another reason than the account is given as is.
pub fn send(method: &str, url: &str, body: Option<&Value>, timeout_ms: u32) -> Result<host::Answer> {
    // A PUT without a body is refused.
    let body = body.map(Value::to_string).or_else(|| (method == "PUT").then(|| "null".to_string()));
    let once = |access: &str, hardware: &str| {
        let bearer = format!("Bearer {access}");
        let mut headers = vec![("Authorization", bearer.as_str()), ("User-Agent", AGENT), ("hardware_id", hardware)];
        if body.is_some() {
            headers.push(("Content-Type", "application/json"));
        }
        host::request(method, url, &headers, body.as_deref().map(str::as_bytes), timeout_ms)
    };
    let (token, hardware) = access(None)?;
    let mut a = once(&token, &hardware)?;
    if a.status == 401 {
        let (token, hardware) = access(Some(&token))?;
        a = once(&token, &hardware)?;
    }
    match a.status {
        401 => Err(Error::Invalid(REFUSED.into())),
        429 => Err(Error::Unreachable("Ring: too many requests, try again later".into())),
        s if s >= 500 => Err(Error::Unreachable(format!("Ring: HTTP {s}"))),
        _ => Ok(a),
    }
}

pub fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let a = send(method, &format!("{API}{path}"), body, TIMEOUT_MS)?;
    match a.status {
        200..=299 => Ok(a.json().unwrap_or(Value::Null)),
        s => Err(Error::Unreachable(format!("Ring: HTTP {s}"))),
    }
}

/// What opens a WebSocket of Ring.
pub fn ticket(path: &str, method: &str) -> Result<Value> {
    let a = send(method, &format!("{APP_API}/{path}"), None, TIMEOUT_MS)?;
    match a.status {
        200..=299 => a.json(),
        s => Err(Error::Unreachable(format!("Ring: HTTP {s}"))),
    }
}

/// Makes Breezone known to Ring as a device of the account: the API answers only then.
pub fn session() -> Result<()> {
    let device = json!({"hardware_id": hardware_id()?, "metadata": {"api_version": API_VERSION, "device_model": "Breezone"}, "os": "android"});
    call("POST", "/clients_api/session", Some(&json!({"device": device}))).map(|_| ())
}

/// Where Ring sends the events of the account.
pub fn notify(token: &str) -> Result<()> {
    let metadata = json!({"api_version": API_VERSION, "device_model": "Breezone", "pn_dict_version": "2.0.0", "pn_service": "fcm"});
    call("PATCH", "/clients_api/device", Some(&json!({"device": {"metadata": metadata, "os": "android", "push_notification_token": token}}))).map(|_| ())
}
