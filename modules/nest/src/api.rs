//! The requests to Google's Smart Device Management API, and linking the account.

use breezone_module_sdk::{host, json, Error, Result, Value};

const API: &str = "https://smartdevicemanagement.googleapis.com/v1/enterprises";
const TOKEN: &str = "https://www.googleapis.com/oauth2/v4/token";
const SCOPE: &str = "https://www.googleapis.com/auth/sdm.service";
/// Where the authorisation goes back: the address Google documents, its URL gives the code.
const REDIRECT: &str = "https://www.google.com";
pub const ACCOUNT: &str = "nest";
const TIMEOUT_MS: u32 = 20_000;

pub const NOT_LINKED: &str = "Google Nest: connect the account in Settings › Accounts and services";
pub const REFUSED: &str =
    "Google refuses this account: connect it again in Settings › Accounts and services (if it happens every week, publish the application in Google Cloud, « Audience » page)";
pub const BUSY: &str = "Google Nest receives too many requests: try again in a minute";
const NO_PROJECT: &str = "Google Nest: this project is not known: copy the project id of console.nest.google.com/device-access, not the one of Google Cloud";
const DENIED: &str = "Google Nest: the access to the thermostat was not granted: connect the account again and tick the home and its thermostats";
const ECO_OFF: &str = "Google Nest: this thermostat does not change its Eco mode while it is off";

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The code of an authorisation: itself, or taken from the address the browser was sent to.
pub fn code_of(text: &str) -> Option<String> {
    let t = text.trim();
    let code = match t.split_once("code=") {
        Some((_, rest)) => rest.split(['&', '#']).next().unwrap_or_default(),
        None => t,
    };
    (!code.is_empty() && !code.contains(char::is_whitespace) && !code.contains("://")).then(|| code.replace("%2F", "/").replace("%2f", "/"))
}

fn field<'a>(account: &'a Value, name: &str) -> Option<&'a str> {
    account[name].as_str().map(str::trim).filter(|v| !v.is_empty())
}

/// The Device Access project of an account, alone even if copied with what is around it.
pub fn project(account: &Value) -> Option<&str> {
    let p = field(account, "project_id")?.trim_start_matches("enterprises/").trim_matches('/');
    (!p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')).then_some(p)
}

/// Trades the code of an authorisation for the access kept with the account; without a code, says
/// where to get one. Nothing to do once linked.
pub fn link(a: &Value) -> Result<()> {
    let (Some(id), Some(secret)) = (field(a, "client_id"), field(a, "client_secret")) else {
        return Err(Error::Invalid("Google Nest: the client id and the client secret of the application are required".into()));
    };
    let project = project(a).ok_or_else(|| Error::Invalid(NO_PROJECT.into()))?;
    let Some(code) = field(a, "code").and_then(code_of) else {
        if field(a, "refresh_token").is_some() {
            return Ok(());
        }
        let url = format!(
            "https://nestservices.google.com/partnerconnections/{project}/auth?redirect_uri={}&access_type=offline&prompt=consent&client_id={}&response_type=code&scope={}",
            encode(REDIRECT),
            encode(id),
            encode(SCOPE)
        );
        return Err(Error::Invalid(format!("Google Nest: open {url} , agree with the Google account of the thermostats, then copy the address reached in « Code »")));
    };
    let fields = [("grant_type", "authorization_code"), ("client_id", id), ("client_secret", secret), ("code", &code), ("redirect_uri", REDIRECT)];
    let form = fields.map(|(k, v)| format!("{k}={}", encode(v))).join("&");
    let headers = [("Content-Type", "application/x-www-form-urlencoded"), ("Accept", "application/json")];
    let r = host::request("POST", TOKEN, &headers, Some(form.as_bytes()), TIMEOUT_MS)?;
    let v = r.json().unwrap_or(Value::Null);
    if r.status >= 500 {
        return Err(Error::Unreachable(format!("Google Nest: HTTP {}", r.status)));
    }
    if !v["access_token"].is_string() || !v["refresh_token"].is_string() {
        let said = v["error_description"].as_str().or(v["error"].as_str()).map_or_else(|| format!("HTTP {}", r.status), str::to_string);
        return Err(Error::Invalid(format!("Google refuses the code ({said}): empty « Code » and connect again, a code serves once and for a few minutes")));
    }
    host::account_update(&json!({
        "code": null,
        "refresh_token": v["refresh_token"],
        "access_token": v["access_token"],
        "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(3600),
    }))
}

fn once(method: &str, url: &str, body: Option<&str>) -> Result<host::Answer> {
    let token = host::access_token().map_err(|e| if format!("{e:?}").contains("refuses the refresh token") { Error::Invalid(REFUSED.into()) } else { e })?;
    let bearer = format!("Bearer {token}");
    let headers = [("Authorization", bearer.as_str()), ("Accept", "application/json"), ("Content-Type", "application/json")];
    host::request(method, url, &headers, body.map(str::as_bytes), TIMEOUT_MS)
}

fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    let url = format!("{API}/{path}");
    let body = body.map(Value::to_string);
    let mut a = once(method, &url, body.as_deref())?;
    if a.status == 401 {
        // The access ended before its time: another one.
        host::account_update(&json!({"expires_at": 0}))?;
        a = once(method, &url, body.as_deref())?;
    }
    let v = a.json().unwrap_or(Value::Null);
    let said = v["error"]["message"].as_str().unwrap_or_default();
    match a.status {
        200..=299 => Ok(v),
        401 => Err(Error::Invalid(REFUSED.into())),
        403 => Err(Error::Invalid(DENIED.into())),
        404 if said.starts_with("Enterprise") => Err(Error::Invalid(NO_PROJECT.into())),
        429 => Err(Error::Unreachable(BUSY.into())),
        400 if said.starts_with("Command not allowed in current thermostat mode") => Err(Error::Invalid(ECO_OFF.into())),
        s @ 400..=499 => Err(Error::Invalid(format!("Google Nest: {}", if said.is_empty() { format!("HTTP {s}") } else { said.to_string() }))),
        s => Err(Error::Unreachable(format!("Google Nest: HTTP {s}"))),
    }
}

pub fn devices(project: &str) -> Result<Vec<Value>> {
    Ok(call("GET", &format!("{project}/devices"), None)?["devices"].as_array().cloned().unwrap_or_default())
}

/// One order to a thermostat: `ThermostatMode.SetMode`…
pub fn execute(project: &str, id: &str, command: &str, params: &Value) -> Result<()> {
    call("POST", &format!("{project}/devices/{id}:executeCommand"), Some(&json!({"command": format!("sdm.devices.commands.{command}"), "params": params}))).map(|_| ())
}
