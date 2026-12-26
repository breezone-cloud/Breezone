//! The account of My Renault: Gigya signs in, then gives a short access (a JWT) for the cars.
//!
//!   POST accounts.login           {ApiKey, loginID, password}   → sessionInfo.cookieValue, the login token
//!   POST accounts.getAccountInfo  {ApiKey, login_token}         → data.personId
//!   POST accounts.getJWT          {ApiKey, login_token, …}      → id_token, good for 15 minutes
//!
//! An unknown device is asked for a code sent by e-mail (error 403101): `webSdkBootstrap` gives
//! the cookies of a device, remembered about 30 days once the code is typed.

use breezone_module_sdk::{host, json, Error, Result, Value};
use cloud_account::{Maker, REFUSED_S};

pub const RENAULT: Maker = Maker { kind: "renault", name: "Renault" };

const GIGYA: &str = "https://accounts.eu1.gigya.com";
const KEY: &str = "3_VgdkgtIRH3AdHvJm-cjV2ug2EFE0lxt0IJzMC4MFqZjFpn_GYFXVdNZ19L7wZX0N";
const KEY_LU: &str = "3_zt44Wl_wT9mnqn-BHrR19PvXj3wYRPQKLcPbGWawlatFR837KdxSZZStbBTDaqnb";
const TIMEOUT_MS: u32 = 20_000;
const NEEDS_CODE: i64 = 403_101;
const WRONG: i64 = 400_006;

const REQUIRED: &str = "Renault: the e-mail and the password of the account are required";
const REFUSED: &str = "Renault refuses the e-mail or the password";
const SENT: &str = "Renault has sent a code by e-mail: type it in and connect again";
const WRONG_CODE: &str = "Renault refuses this code: check it, or leave it empty to receive another one";
const NO_EMAIL: &str = "Renault asks for a code but knows no e-mail address to send it: sign in once with its app";
const AGAIN: &str = "Renault asks for a new code: connect the account again";

pub fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

fn text(v: &Value, key: &str) -> Option<String> {
    v[key].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

pub fn country(account: &Value) -> String {
    text(account, "country").map_or_else(|| "FR".into(), |c| c.to_uppercase())
}

fn key(account: &Value) -> &'static str {
    if country(account) == "LU" {
        KEY_LU
    } else {
        KEY
    }
}

/// Signed in: what asks for the accesses.
#[derive(Clone, PartialEq, Eq)]
pub struct Session {
    pub token: String,
    pub person: String,
    pub country: String,
    key: &'static str,
}

/// One call to Gigya: the answer, or the code of its error.
fn gigya(method: &str, fields: &[(&str, &str)], cookies: Option<&str>) -> Result<std::result::Result<Value, (i64, Value)>> {
    let form = fields.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect::<Vec<_>>().join("&");
    let mut headers = vec![("Content-Type", "application/x-www-form-urlencoded")];
    headers.extend(cookies.map(|c| ("Cookie", c)));
    let a = host::request("POST", &format!("{GIGYA}/{method}"), &headers, Some(form.as_bytes()), TIMEOUT_MS)?;
    let v = a.json().map_err(|_| Error::Unreachable(format!("Renault: HTTP {}", a.status)))?;
    Ok(match v["errorCode"].as_i64().unwrap_or_default() {
        0 => Ok(v),
        code => Err((code, v)),
    })
}

fn failed(code: i64) -> Error {
    Error::Unreachable(format!("Renault: error {code}"))
}

/// The cookies of a device, new or kept.
fn device(account: &Value) -> Result<String> {
    if let Some(kept) = text(account, "device") {
        return Ok(kept);
    }
    let a = host::request("GET", &format!("{GIGYA}/accounts.webSdkBootstrap?APIKey={}", key(account)), &[], None, TIMEOUT_MS)?;
    let cookies: Vec<&str> = a
        .headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("set-cookie"))
        .filter_map(|h| h.value.split(';').next())
        .filter(|c| c.starts_with("gmid=") || c.starts_with("ucid="))
        .collect();
    if cookies.is_empty() {
        return Err(Error::Unreachable(format!("Renault: HTTP {}", a.status)));
    }
    Ok(cookies.join("; "))
}

/// Has a code sent, and keeps what goes with it for the next try.
fn ask_code(account: &Value, email: &str, reg_token: &str) -> Result<()> {
    let device = device(account)?;
    let step = |method: &str, fields: &[(&str, &str)]| -> Result<Value> {
        let all: Vec<(&str, &str)> = [("APIKey", key(account))].into_iter().chain(fields.iter().copied()).collect();
        gigya(method, &all, Some(&device))?.map_err(|(code, _)| failed(code))
    };
    let ids: Vec<(&str, &str)> = device.split("; ").filter_map(|c| c.split_once('=')).collect();
    let mut first = vec![("regToken", reg_token), ("provider", "gigyaEmail"), ("mode", "verify")];
    first.extend(ids);
    let assertion = text(&step("accounts.tfa.initTFA", &first)?, "gigyaAssertion").unwrap_or_default();
    let emails = step("accounts.tfa.email.getEmails", &[("gigyaAssertion", &assertion)])?;
    let to = emails["emails"].as_array().and_then(|e| e.iter().find_map(|e| text(e, "id"))).ok_or_else(|| Error::Invalid(NO_EMAIL.into()))?;
    let sent = step("accounts.tfa.email.sendVerificationCode", &[("gigyaAssertion", &assertion), ("emailID", &to)])?;
    host::account_update(&json!({
        "device": device,
        "email_used": email,
        "waiting": {"reg": reg_token, "assertion": assertion, "phv": sent["phvToken"]},
        "code": null,
        "resume": true,
    }))?;
    Err(Error::Invalid(SENT.into()))
}

/// The code received: Renault then knows this device.
fn give_code(account: &Value, code: &str) -> Result<()> {
    let (device, w) = (device(account)?, &account["waiting"]);
    let of = |k: &str| w[k].as_str().unwrap_or_default();
    let said =
        gigya("accounts.tfa.email.completeVerification", &[("APIKey", key(account)), ("gigyaAssertion", of("assertion")), ("phvToken", of("phv")), ("code", code)], Some(&device))?;
    let provider = match said {
        Ok(v) => text(&v, "providerAssertion").unwrap_or_default(),
        Err((WRONG, _)) => {
            host::account_update(&json!({"code": null, "resume": true}))?;
            return Err(Error::Invalid(WRONG_CODE.into()));
        }
        Err((code, _)) => return Err(failed(code)),
    };
    let last = [("APIKey", key(account)), ("gigyaAssertion", of("assertion")), ("providerAssertion", &provider), ("regToken", of("reg")), ("tempDevice", "false")];
    gigya("accounts.tfa.finalizeTFA", &last, Some(&device))?.map_err(|(code, _)| failed(code))?;
    host::account_update(&json!({"device": device, "waiting": null, "code": null}))
}

fn login(account: &Value, email: &str, password: &str) -> Result<std::result::Result<Session, (i64, Value)>> {
    let key = key(account);
    let cookies = text(account, "device");
    let token = match gigya("accounts.login", &[("ApiKey", key), ("loginID", email), ("password", password)], cookies.as_deref())? {
        Ok(v) => v["sessionInfo"]["cookieValue"].as_str().unwrap_or_default().to_string(),
        Err(e) => return Ok(Err(e)),
    };
    let info = gigya("accounts.getAccountInfo", &[("ApiKey", key), ("login_token", &token)], None)?.map_err(|(code, _)| failed(code))?;
    let person = info["data"]["personId"].as_str().ok_or_else(|| Error::Invalid(REFUSED.into()))?.to_string();
    host::account_update(&json!({"login_token": token, "person": person, "email_used": email, "waiting": null, "code": null}))?;
    Ok(Ok(Session { token, person, country: country(account), key }))
}

fn credentials(account: &Value) -> Result<(String, String)> {
    text(account, "email").zip(text(account, "password")).ok_or_else(|| Error::Invalid(REQUIRED.into()))
}

/// Signs in with what was typed, a code asked or given on the way.
pub fn sign_in(account: &Value) -> Result<Session> {
    let (email, password) = credentials(account)?;
    // Another account is another device.
    let mut account = account.clone();
    if text(&account, "email_used").is_some_and(|u| u != email) {
        account["device"] = Value::Null;
        account["waiting"] = Value::Null;
    }
    if let Some(code) = text(&account, "code").filter(|_| account["waiting"].is_object()) {
        give_code(&account, &code)?;
    }
    match login(&account, &email, &password)? {
        Ok(s) => Ok(s),
        Err((NEEDS_CODE, v)) => {
            ask_code(&account, &email, v["regToken"].as_str().unwrap_or_default())?;
            Err(Error::Invalid(SENT.into()))
        }
        Err((code, _)) if (403_000..404_000).contains(&code) => Err(Error::Invalid(REFUSED.into())),
        Err((code, _)) => Err(failed(code)),
    }
}

impl Session {
    /// The one kept with the account.
    pub fn kept() -> Result<Session> {
        let a = host::account("renault")?;
        match text(&a, "login_token").zip(text(&a, "person")) {
            Some((token, person)) => Ok(Session { token, person, country: country(&a), key: key(&a) }),
            None => Self::again(),
        }
    }

    /// Signs in again, without anyone to type a code.
    fn again() -> Result<Session> {
        let a = host::account("renault")?;
        RENAULT.held(&a)?;
        let (email, password) = credentials(&a)?;
        login(&a, &email, &password)?.map_err(|(code, _)| match code {
            NEEDS_CODE => RENAULT.hold(Error::Invalid(AGAIN.into()), REFUSED_S),
            403_000..404_000 => RENAULT.hold(Error::Invalid(REFUSED.into()), REFUSED_S),
            code => failed(code),
        })
    }

    /// An access for the cars, by a new session when Renault ended this one.
    pub fn access(&mut self) -> Result<String> {
        for renewed in [false, true] {
            let fields = [("ApiKey", self.key), ("login_token", self.token.as_str()), ("fields", "data.personId,data.gigyaDataCenter"), ("expiration", "900")];
            match gigya("accounts.getJWT", &fields, None)? {
                Ok(v) => return text(&v, "id_token").ok_or_else(|| failed(0)),
                Err((403_005 | 403_013, _)) if !renewed => *self = Self::again()?,
                Err((code, _)) => return Err(failed(code)),
            }
        }
        Err(Error::Invalid(AGAIN.into()))
    }
}
