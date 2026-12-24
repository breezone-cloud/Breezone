//! The Dyson account (the one of the MyDyson app), only for what the machines do not give on the
//! local network: the key that opens them, their exact type and the names given in the app. As
//! `libdyson-neon` (Home Assistant):
//!
//!   GET  /v1/provisioningservice/application/Android/version  (the server answers nothing before)
//!   POST /v3/userregistration/email/userstatus   {email}      → {accountStatus}
//!   POST /v3/userregistration/email/auth         {email}      → {challengeId}, and a code by e-mail
//!   POST /v3/userregistration/email/verify       {email, password, challengeId, otpCode} → {token}
//!   GET  /v2/provisioningservice/manifest                     → the machines
//!
//! The `dyson` module reads the keys and drives the machines locally.

use aes::Aes256;
use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{host, json, module, serde_json, Error, Map, Result, Service, Value};
use cbc::cipher::block_padding::Pkcs7;
use cbc::cipher::{BlockModeDecrypt, KeyIvInit};

const API: &str = "https://appapi.cp.dyson.com";
const TIMEOUT_MS: u32 = 15_000;
/// Fans, purifiers, heaters and humidifiers; the vacuums speak otherwise.
const KNOWN: [&str; 9] = ["438", "455", "469", "475", "520", "527", "358", "664", "455A"];
/// The types that exist in several versions, each with its own topics.
const VERSIONED: [&str; 3] = ["438", "527", "358"];

pub const SENT: &str = "Dyson has sent a code by e-mail: enter it in « Code », then connect again";
pub const REFUSED: &str = "Dyson refuses the password or the code: empty « Code » and connect again to receive another";
pub const UNKNOWN: &str = "Dyson knows no active account with this e-mail in this country";
pub const TOO_MANY: &str = "Dyson sends no more codes for now: try again later";

fn call(method: &str, path: &str, token: Option<&str>, body: Option<&Value>) -> Result<(u16, Value)> {
    let bearer = token.map(|t| format!("Bearer {t}"));
    // The server answers only to its application.
    let mut headers = vec![("User-Agent", "android client"), ("Content-Type", "application/json")];
    if let Some(b) = &bearer {
        headers.push(("Authorization", b));
    }
    let body = body.map(|b| b.to_string().into_bytes());
    let answer = host::request(method, &format!("{API}{path}"), &headers, body.as_deref(), TIMEOUT_MS)?;
    if answer.status >= 500 {
        return Err(Error::Unreachable(format!("Dyson: HTTP {}", answer.status)));
    }
    Ok((answer.status, answer.json().unwrap_or(Value::Null)))
}

/// Asks for a code by e-mail: the challenge it answers.
fn send_code(email: &str, country: &str) -> Result<String> {
    let (_, status) = call("POST", &format!("/v3/userregistration/email/userstatus?country={country}"), None, Some(&json!({"email": email})))?;
    if status["accountStatus"] != "ACTIVE" {
        return Err(Error::Invalid(UNKNOWN.into()));
    }
    let (code, answer) = call("POST", &format!("/v3/userregistration/email/auth?country={country}&culture=en-US"), None, Some(&json!({"email": email})))?;
    if code == 429 {
        return Err(Error::Invalid(TOO_MANY.into()));
    }
    answer["challengeId"].as_str().map(str::to_string).ok_or_else(|| Error::Unreachable(format!("Dyson sends no code (HTTP {code})")))
}

fn sign_in(email: &str, password: &str, challenge: &str, code: &str) -> Result<String> {
    let asked = json!({"email": email, "password": password, "challengeId": challenge, "otpCode": code});
    let (_, answer) = call("POST", "/v3/userregistration/email/verify", None, Some(&asked))?;
    answer["token"].as_str().map(str::to_string).ok_or_else(|| Error::Invalid(REFUSED.into()))
}

/// The key of a machine, out of what the account gives.
fn key_of(sealed: &str) -> Option<String> {
    let mut data = STANDARD.decode(sealed).ok()?;
    let key: [u8; 32] = std::array::from_fn(|i| i as u8 + 1);
    let open = cbc::Decryptor::<Aes256>::new_from_slices(&key, &[0; 16]).ok()?.decrypt_padded::<Pkcs7>(&mut data).ok()?;
    serde_json::from_slice::<Value>(open).ok()?["apPasswordHash"].as_str().map(str::to_string)
}

/// The type a machine puts in its topics: `438K`, not `438`. The account says it, or the name of
/// the firmware does (`438KPF.01…`).
fn type_of(m: &Value) -> String {
    let text = |k: &str| m[k].as_str().unwrap_or_default().trim();
    let product = [text("type"), text("ProductType")].into_iter().find(|t| KNOWN.iter().any(|k| t.starts_with(k))).unwrap_or_else(|| text("ProductType"));
    if !VERSIONED.contains(&product) {
        return if product == "455A" { "455".into() } else { product.to_string() };
    }
    let version = match text("variant") {
        "" if text("Version").starts_with("ECG2") && product == "358" => "E".to_string(),
        "" => text("Version").strip_prefix(product).and_then(|v| v.chars().next()).map(String::from).unwrap_or_default(),
        v => v.to_uppercase(),
    };
    if matches!(version.as_str(), "E" | "K" | "M") {
        format!("{product}{version}")
    } else {
        product.to_string()
    }
}

/// The machines the `dyson` module drives, by serial number, and the names of the others.
fn machines(list: &Value) -> (Map<String, Value>, Vec<String>) {
    let (mut ours, mut others) = (Map::new(), vec![]);
    for m in list.as_array().into_iter().flatten() {
        let Some(serial) = m["Serial"].as_str() else { continue };
        let name = m["Name"].as_str().filter(|n| !n.is_empty()).unwrap_or(serial).to_string();
        let kind = type_of(m);
        match m["LocalCredentials"].as_str().and_then(key_of) {
            Some(key) if KNOWN.iter().any(|k| kind.starts_with(k)) => {
                ours.insert(serial.to_string(), json!({"name": name, "type": kind, "key": key}));
            }
            _ => others.push(name),
        }
    }
    (ours, others)
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account("dyson_cloud")?;
        let text = |k: &str| a[k].as_str().map(str::trim).filter(|t| !t.is_empty());
        let email = text("email").ok_or_else(|| Error::Invalid("the e-mail of the Dyson account is required".into()))?;
        let country = text("country").map(str::to_uppercase).filter(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase())).unwrap_or_else(|| "FR".into());
        let same = text("email_used") == Some(email);
        call("GET", "/v1/provisioningservice/application/Android/version", None, None)?;

        let ask = || -> Result<()> {
            let challenge = send_code(email, &country)?;
            // The password goes with the code: it is kept until then only.
            host::account_update(&json!({"code": null, "token": null, "challenge": challenge, "email_used": email, "resume": true}))?;
            Err(Error::Invalid(SENT.into()))
        };
        let token = match (text("code"), text("challenge"), text("token")) {
            (Some(code), Some(challenge), _) if same => {
                let password = a["password"].as_str().filter(|p| !p.is_empty()).ok_or_else(|| Error::Invalid("the password of the Dyson account is required".into()))?;
                sign_in(email, password, challenge, code)?
            }
            (None, _, Some(token)) if same => token.to_string(),
            _ => return ask(),
        };
        let (status, list) = call("GET", "/v2/provisioningservice/manifest", Some(&token), None)?;
        if matches!(status, 401 | 403) {
            return ask();
        }
        if !list.is_array() {
            return Err(Error::Unreachable(format!("Dyson does not give the machines (HTTP {status})")));
        }
        let (ours, others) = machines(&list);
        let names: Vec<Value> = ours.values().map(|m| m["name"].clone()).collect();
        host::account_update(&json!({
            "password": null,
            "code": null,
            "challenge": null,
            "token": token,
            "email_used": email,
            "devices": ours,
            "shown": {"devices": names, "not_handled": others},
        }))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(service: Account);

#[cfg(test)]
mod tests;
