//! The account and the calls: an application of the user on Viessmann's developer portal, one
//! authorisation in the browser (PKCE, no secret), then an access renewed with its refresh token.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use breezone_module_sdk::{host, json, Error, Result, Value};
use sha2::{Digest, Sha256};

const IAM: &str = "https://iam.viessmann-climatesolutions.com/idp/v3";
pub const API: &str = "https://api.viessmann-climatesolutions.com/iot/v2";
/// Reserved for documentation: nobody can have it, so the code is sent to no one.
const REDIRECT: &str = "https://192.0.2.1/breezone";
pub const ACCOUNT: &str = "viessmann";
const TIMEOUT_MS: u32 = 25_000;
const REFUSED: &str = "Viessmann refuses this account: connect it again in Settings › Accounts and services";
pub const SPENT: &str = "Viessmann: the requests of the day are used up, trying again later";

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The code of an authorisation: itself, or taken from the address the browser was sent to.
fn code_of(text: &str) -> Option<String> {
    let t = text.trim();
    let code = match t.split_once("code=") {
        Some((_, rest)) => rest.split(['&', '#']).next().unwrap_or_default(),
        None => t,
    };
    (!code.is_empty() && !code.contains(char::is_whitespace) && !code.contains("://")).then(|| code.replace("%3D", "=").replace("%2F", "/").replace("%2B", "+"))
}

fn text(a: &Value, key: &str) -> Option<String> {
    a[key].as_str().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

/// Asks for tokens, and keeps them with the account.
fn tokens(form: &[(&str, &str)]) -> Result<std::result::Result<String, String>> {
    let body = form.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect::<Vec<_>>().join("&");
    let headers = [("Content-Type", "application/x-www-form-urlencoded"), ("Accept", "application/json")];
    let a = host::request("POST", &format!("{IAM}/token"), &headers, Some(body.as_bytes()), TIMEOUT_MS)?;
    if a.status >= 500 {
        return Err(Error::Unreachable(format!("Viessmann: HTTP {}", a.status)));
    }
    let v = a.json().unwrap_or(Value::Null);
    let Some(access) = text(&v, "access_token") else {
        return Ok(Err(text(&v, "error_description").or(text(&v, "error")).unwrap_or_else(|| format!("HTTP {}", a.status))));
    };
    let mut kept = json!({"access_token": access, "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(3600), "code": null, "verifier": null});
    if let Some(refresh) = text(&v, "refresh_token") {
        kept["refresh_token"] = json!(refresh);
    }
    host::account_update(&kept)?;
    Ok(Ok(access))
}

/// Trades the code of an authorisation for the access; without a code, says where to get one.
/// Nothing to do once linked.
pub fn link(a: &Value) -> Result<()> {
    let id = text(a, "client_id").ok_or_else(|| Error::Invalid("Viessmann: the client id of the application is required".into()))?;
    let verifier = text(a, "verifier");
    let code = text(a, "code").as_deref().and_then(code_of);
    if let (Some(code), Some(verifier)) = (&code, &verifier) {
        let form = [("grant_type", "authorization_code"), ("client_id", id.as_str()), ("redirect_uri", REDIRECT), ("code_verifier", verifier), ("code", code)];
        return match tokens(&form)? {
            Ok(_) => Ok(()),
            Err(said) => Err(Error::Invalid(format!("Viessmann refuses the code ({said}): empty « Code » and connect again, a code serves once and for a few seconds"))),
        };
    }
    if code.is_none() && text(a, "refresh_token").is_some() {
        return Ok(());
    }
    // The same one while the user is away with the link.
    let verifier = match verifier {
        Some(v) => v,
        None => {
            let mut random = [0u8; 48];
            getrandom::fill(&mut random).map_err(|e| Error::Unreachable(e.to_string()))?;
            URL_SAFE_NO_PAD.encode(random)
        }
    };
    host::account_update(&json!({"verifier": verifier, "resume": true}))?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let url = format!(
        "{IAM}/authorize?response_type=code&client_id={}&redirect_uri={}&scope={}&code_challenge={challenge}&code_challenge_method=S256",
        encode(&id),
        encode(REDIRECT),
        encode("IoT User offline_access"),
    );
    Err(Error::Invalid(format!("Viessmann: open {url} , agree with the ViCare account, then copy the address reached (even if the page does not show) in « Code »")))
}

fn access(renew: bool) -> Result<String> {
    let a = host::account(ACCOUNT).map_err(|_| Error::Invalid("Viessmann: connect the account in Settings › Accounts and services".into()))?;
    if let Some(token) = text(&a, "access_token").filter(|_| !renew && a["expires_at"].as_i64().unwrap_or(0) > host::now() + 60) {
        return Ok(token);
    }
    let (Some(id), Some(refresh)) = (text(&a, "client_id"), text(&a, "refresh_token")) else {
        return Err(Error::Invalid(REFUSED.into()));
    };
    tokens(&[("grant_type", "refresh_token"), ("client_id", &id), ("refresh_token", &refresh)])?.map_err(|said| {
        host::log("warn", &format!("the refresh token is refused: {said}"));
        Error::Invalid(REFUSED.into())
    })
}

/// A call that Viessmann refuses for now: until when.
pub struct Spent(pub i64);

pub fn call(method: &str, path: &str, body: Option<&Value>) -> Result<std::result::Result<Value, Spent>> {
    let body = body.map(Value::to_string);
    for renew in [false, true] {
        let bearer = format!("Bearer {}", access(renew)?);
        let headers = [("Authorization", bearer.as_str()), ("Accept", "application/json"), ("Content-Type", "application/json")];
        let a = host::request(method, &format!("{API}{path}"), &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
        let v = a.json().unwrap_or(Value::Null);
        // Some errors come with an HTTP 200, and their own status inside.
        let status = v["statusCode"].as_i64().unwrap_or(i64::from(a.status));
        if status == 401 || v["error"] == "EXPIRED TOKEN" {
            continue;
        }
        let kind = v["errorType"].as_str().unwrap_or_default();
        return match (status, kind) {
            (429, _) | (_, "RATE_LIMIT_EXCEEDED") => {
                let until = v["extendedPayload"]["limitReset"].as_i64().map_or_else(|| host::now() + 3600, |ms| ms / 1000);
                Ok(Err(Spent(until)))
            }
            (_, "DEVICE_COMMUNICATION_ERROR") => Err(Error::Unreachable("the Viessmann gateway is not connected".into())),
            (_, "PACKAGE_NOT_PAID_FOR") => Err(Error::Unsupported("Viessmann asks for a paid plan for this".into())),
            (500.., _) => Err(Error::Unreachable(format!("Viessmann: HTTP {status}"))),
            (400.., _) => Err(Error::Invalid(format!("Viessmann: {}", v["message"].as_str().map_or_else(|| format!("HTTP {status}"), str::to_string)))),
            _ if v["data"]["success"] == false => Err(Error::Invalid(format!("Viessmann: {}", v["data"]["reason"].as_str().unwrap_or("refused")))),
            _ => Ok(Ok(v)),
        };
    }
    Err(Error::Invalid(REFUSED.into()))
}
