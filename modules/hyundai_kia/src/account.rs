//! The account of Bluelink or Kia Connect.
//!
//!   GET  {login}/auth/api/v2/user/oauth2/authorize   → cookies
//!   GET  {login}/auth/api/v1/accounts/certs          → the RSA key of the password
//!   POST {login}/auth/account/signin                 → 302 with a code
//!   POST {cci}/auth/v1/token?code=…                  → the tokens of the account
//!   POST {cci}/auth/v2/token-refresh                 → the same, renewed without the password
//!   POST {cci}/auth/v1/token-exchange?serviceType=CCS → the access to the cars, good for a day
//!   POST {api}/api/v1/spa/notifications/register     → the id of this « phone »

use crate::brand::{self, Brand};
use base64::prelude::{Engine, BASE64_STANDARD, BASE64_URL_SAFE_NO_PAD};
use breezone_module_sdk::{host, json, Error, Result, Value};
use cloud_account::{Maker, REFUSED_S};
use hmac::{Hmac, KeyInit, Mac};
use rand_core::{CryptoRng, RngCore};
use std::collections::BTreeMap;

pub const TIMEOUT_MS: u32 = 25_000;
pub const AGENT: &str = "okhttp/3.12.0";
const BROWSER: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36_CCS_APP_AOS";
/// The access is renewed this long before its end.
const MARGIN_S: i64 = 600;
/// The tokens of the account, as the cloud names them.
const TOKENS: [&str; 7] = ["accessToken", "refreshToken", "exchangeableAccessToken", "exchangeableRefreshToken", "nonCcsToken", "nonCcsRefreshToken", "idToken"];

const REQUIRED: &str = "Hyundai / Kia: the e-mail and the password of the account are required";
pub const HYUNDAI_KIA: Maker = Maker { kind: "hyundai_kia", name: "Hyundai / Kia" };
const REFUSED: &str = "Hyundai / Kia refuses the e-mail or the password";
const TERMS: &str = "Hyundai / Kia has new terms to accept: open its app once, then connect again";
const BLOCKED: &str = "Hyundai / Kia blocks the sign-ins for now: try again later";
const APP: &str = "Hyundai / Kia refuses this version of the module: update it";

/// The randomness of the host.
pub struct Rng;

impl RngCore for Rng {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0u8; 4];
        self.fill_bytes(&mut b);
        u32::from_le_bytes(b)
    }

    fn next_u64(&mut self) -> u64 {
        let mut b = [0u8; 8];
        self.fill_bytes(&mut b);
        u64::from_le_bytes(b)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        let _ = self.try_fill_bytes(dest);
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> std::result::Result<(), rand_core::Error> {
        getrandom::fill(dest).map_err(|_| rand_core::Error::from(core::num::NonZeroU32::MIN))
    }
}

impl CryptoRng for Rng {}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn random(length: usize) -> String {
    let mut b = vec![0u8; length];
    Rng.fill_bytes(&mut b);
    hex(&b)
}

fn uuid() -> String {
    let h = random(16);
    format!("{}-{}-4{}-a{}-{}", &h[..8], &h[8..12], &h[13..16], &h[17..20], &h[20..])
}

fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

fn text(v: &Value, key: &str) -> Option<String> {
    v[key].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

/// The `Stamp` of a call: the app and the time, mixed with the key of the app.
pub fn stamp(brand: &Brand, now: i64) -> String {
    let key = BASE64_STANDARD.decode(brand.cfb).unwrap_or_default();
    let mixed: Vec<u8> = format!("{}:{now}", brand.app).bytes().zip(key).map(|(a, b)| a ^ b).collect();
    BASE64_STANDARD.encode(mixed)
}

/// The signature of the calls of the sign-in.
pub fn fingerprint(identity: &str, key: &str, os: &str, at_ms: &str, body: &str) -> String {
    let body: String = body.chars().filter(|c| !matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')).collect();
    // An HMAC takes a key of any length.
    let Ok(mut mac) = Hmac::<sha2::Sha256>::new_from_slice(format!("{identity}{key}").as_bytes()) else { return String::new() };
    mac.update(format!("{identity}{os}{at_ms}{body}").as_bytes());
    hex(&mac.finalize().into_bytes())
}

/// One call of the sign-in, signed.
fn signed(brand: &Brand, device: &str, path: &str, tokens: Option<&Value>, body: Option<&str>) -> Result<Value> {
    const VERSION: &str = "1.4.0";
    const OS: &str = "14";
    let at = (host::now() * 1000).to_string();
    let name = format!("{}EU", brand.name);
    let sign = fingerprint(&format!("{}{name}{VERSION}android", brand.package), brand.sign, OS, &at, body.unwrap_or_default());
    let request = format!("{}_{}_AOS", random(12).to_uppercase(), device.replace('-', ""));
    let mut headers: Vec<(&str, String)> = vec![
        ("client-id", brand.package.into()),
        ("client-name", name),
        ("client-version", VERSION.into()),
        ("client-os-code", "android".into()),
        ("client-os-version", OS.into()),
        ("client-device-id", device.into()),
        ("client-device-model", "SM-S918B".into()),
        ("client-notification-provider-type", "FCM".into()),
        ("locale", "EN".into()),
        ("timezone", "+01:00".into()),
        ("App-Request-Id", request),
        ("X-Brand", brand.name.into()),
        ("X-Region", "eu".into()),
        ("User-Agent", "okhttp/4.12.0".into()),
        ("Accept", "*/*".into()),
        ("Accept-Language", "en".into()),
        ("X-Timestamp", at),
        ("X-Fingerprint", sign),
    ];
    if body.is_some() {
        headers.push(("Content-Type", "application/json".into()));
    }
    if let Some(t) = tokens {
        let of = |k: &str| t[k].as_str().unwrap_or_default().to_string();
        headers.push(("authorization", format!("Bearer {}", of("accessToken").trim_start_matches("Bearer "))));
        headers.push(("Authentication", of("nonCcsToken")));
        if !of("exchangeableAccessToken").is_empty() {
            headers.push(("exchangeable-token", of("exchangeableAccessToken")));
            headers.push(("non-ccs-token", of("nonCcsToken")));
        }
    }
    let headers: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let a = host::request("POST", &format!("{}/auth/{path}", brand.cci), &headers, body.map(str::as_bytes), TIMEOUT_MS)?;
    let v = a.json().unwrap_or(Value::Null);
    match a.status {
        200 => Ok(v),
        // The signature itself is refused: the app has changed.
        _ if v["code"].as_i64().is_some_and(|c| (9035..=9037).contains(&c)) => Err(Error::Invalid(APP.into())),
        400 | 401 | 403 => Err(Error::Invalid(REFUSED.into())),
        s => Err(Error::Unreachable(format!("Hyundai / Kia: HTTP {s}"))),
    }
}

/// The access to the cars, with what renews it.
#[derive(Clone)]
pub struct Session {
    pub brand: &'static Brand,
    pub device: String,
    pub access: String,
    until: i64,
    tokens: Value,
}

/// The id of this « phone » for the cloud of the cars.
pub fn register(brand: &Brand) -> Result<String> {
    let stamp = stamp(brand, host::now());
    let headers = [
        ("ccsp-service-id", brand.service),
        ("ccsp-application-id", brand.app),
        ("Stamp", stamp.as_str()),
        ("User-Agent", AGENT),
        ("Content-Type", "application/json;charset=UTF-8"),
    ];
    let body = json!({"pushRegId": random(32), "pushType": brand.push, "uuid": uuid()}).to_string();
    let a = host::request("POST", &format!("{}/api/v1/spa/notifications/register", brand.api), &headers, Some(body.as_bytes()), TIMEOUT_MS)?;
    let v = a.json().unwrap_or(Value::Null);
    v["resMsg"]["deviceId"].as_str().map(str::to_string).ok_or_else(|| Error::Unreachable(format!("Hyundai / Kia: HTTP {}", a.status)))
}

/// The code the sign-in page gives for this e-mail and this password.
fn code(brand: &Brand, email: &str, password: &str) -> Result<String> {
    let mut jar: BTreeMap<String, String> = BTreeMap::new();
    let mut page = |method: &str, url: &str, body: Option<&str>| -> Result<host::Answer> {
        let cookies = jar.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
        let mut headers = vec![("User-Agent", BROWSER)];
        if !cookies.is_empty() {
            headers.push(("Cookie", cookies.as_str()));
        }
        if body.is_some() {
            headers.push(("Content-Type", "application/x-www-form-urlencoded"));
        }
        let a = host::request(method, url, &headers, body.map(str::as_bytes), TIMEOUT_MS)?;
        let set = a.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("set-cookie"));
        jar.extend(set.filter_map(|h| h.value.split(';').next()?.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.to_string())));
        Ok(a)
    };
    let location = |a: &host::Answer| a.headers.iter().find(|h| h.name.eq_ignore_ascii_case("location")).map(|h| h.value.clone());
    // The form, by its redirections: only its own site is followed.
    let mut url =
        format!("{}/auth/api/v2/user/oauth2/authorize?response_type=code&client_id={}&redirect_uri={}&lang=en&state=ccsp&country=de", brand.login, brand.client, brand.redirect);
    for _ in 0..6 {
        let a = page("GET", &url, None)?;
        if url.contains("/error?status=400") || String::from_utf8_lossy(&a.body).to_lowercase().contains("abusing") {
            return Err(Error::Unreachable(BLOCKED.into()));
        }
        let Some(to) = location(&a).filter(|_| (300..400).contains(&a.status)) else { break };
        url = if to.starts_with('/') { format!("{}{to}", brand.login) } else { to };
        if !url.starts_with(&format!("{}/", brand.login)) {
            break;
        }
    }
    let key = page("GET", &format!("{}/auth/api/v1/accounts/certs", brand.login), None)?.json().unwrap_or(Value::Null)["retValue"].clone();
    let part = |k: &str| BASE64_URL_SAFE_NO_PAD.decode(key[k].as_str().unwrap_or_default().trim_end_matches('=')).unwrap_or_default();
    let public = rsa::RsaPublicKey::new(rsa::BigUint::from_bytes_be(&part("n")), rsa::BigUint::from_bytes_be(&part("e")))
        .map_err(|_| Error::Unreachable("Hyundai / Kia: no key to sign in".into()))?;
    let sealed = public.encrypt(&mut Rng, rsa::Pkcs1v15Encrypt, password.as_bytes()).map_err(|_| Error::Invalid(REFUSED.into()))?;
    let form = [
        ("client_id", brand.client),
        ("encryptedPassword", "true"),
        ("password", &hex(&sealed)),
        ("redirect_uri", brand.redirect),
        ("scope", ""),
        ("nonce", ""),
        ("state", "ccsp"),
        ("username", email),
        ("connector_session_key", ""),
        ("kid", key["kid"].as_str().unwrap_or_default()),
        ("_csrf", ""),
    ]
    .iter()
    .map(|(k, v)| format!("{k}={}", encode(v)))
    .collect::<Vec<_>>()
    .join("&");
    let a = page("POST", &format!("{}/auth/account/signin", brand.login), Some(&form))?;
    let to = location(&a).unwrap_or_default();
    let query = to.split_once('?').map_or("", |(_, q)| q);
    match query.split('&').find_map(|p| p.strip_prefix("code=")) {
        Some(code) if !code.is_empty() => Ok(code.to_string()),
        _ if to.contains("/web/v1/user/authorization") => Err(Error::Invalid(TERMS.into())),
        _ if a.status >= 500 => Err(Error::Unreachable(format!("Hyundai / Kia: HTTP {}", a.status))),
        _ => Err(Error::Invalid(REFUSED.into())),
    }
}

/// The tokens of the account traded for the access to the cars.
fn exchange(brand: &'static Brand, device: String, tokens: Value) -> Result<Session> {
    let v = signed(brand, &device, "v1/token-exchange?serviceType=CCS", Some(&tokens), None)?;
    let access = v["accessToken"].as_str().or(v["ccsAccessToken"].as_str()).ok_or_else(|| Error::Unreachable("Hyundai / Kia: no access to the cars".into()))?;
    let lasts = v["expiresTime"].as_i64().or_else(|| v["expiresTime"].as_str()?.parse().ok()).filter(|s| *s > 0).unwrap_or(3600);
    let session = Session { brand, device, access: format!("Bearer {access}"), until: host::now() + lasts, tokens };
    session.keep()?;
    Ok(session)
}

/// Signs in with the e-mail and the password.
pub fn sign_in(account: &Value) -> Result<Session> {
    let (email, password) = text(account, "email").zip(text(account, "password")).ok_or_else(|| Error::Invalid(REQUIRED.into()))?;
    let brand = brand::of(account["brand"].as_str().unwrap_or_default());
    let device = register(brand)?;
    let code = code(brand, &email, &password)?;
    let v = signed(brand, &device, &format!("v1/token?code={code}"), None, None)?;
    exchange(brand, device, v)
}

/// Signs in without the user: what was refused is not tried again before a while.
fn again(account: &Value) -> Result<Session> {
    HYUNDAI_KIA.held(account)?;
    sign_in(account).map_err(|e| match e {
        // Not the account: an update of the module ends it.
        Error::Invalid(m) if m == APP => Error::Invalid(m),
        Error::Invalid(_) => HYUNDAI_KIA.hold(e, REFUSED_S),
        e => e,
    })
}

impl Session {
    fn keep(&self) -> Result<()> {
        let kept: breezone_module_sdk::serde_json::Map<String, Value> = TOKENS.iter().map(|k| ((*k).to_string(), self.tokens[*k].clone())).collect();
        host::account_update(&json!({"session": {"brand": self.brand.id, "device": self.device, "access": self.access, "until": self.until, "tokens": kept}}))
    }

    /// The one kept with the account, or a new one.
    pub fn kept() -> Result<Session> {
        let a = host::account("hyundai_kia")?;
        let s = &a["session"];
        match (s["access"].as_str(), s["device"].as_str()) {
            (Some(access), Some(device)) => Ok(Session {
                brand: brand::of(s["brand"].as_str().unwrap_or_default()),
                device: device.into(),
                access: access.into(),
                until: s["until"].as_i64().unwrap_or_default(),
                tokens: s["tokens"].clone(),
            }),
            _ => again(&a),
        }
    }

    pub fn ended(&self) -> bool {
        host::now() > self.until - MARGIN_S
    }

    /// Another access, with the password only when the tokens are refused.
    pub fn renew(&mut self) -> Result<()> {
        let old: breezone_module_sdk::serde_json::Map<String, Value> =
            TOKENS.iter().map(|k| ((*k).to_string(), json!(self.tokens[*k].as_str().unwrap_or_default().trim_start_matches("Bearer ")))).collect();
        let body = Value::Object(old.clone()).to_string();
        let renewed = signed(self.brand, &self.device, "v2/token-refresh", None, Some(&body)).and_then(|v| {
            let tokens: breezone_module_sdk::serde_json::Map<String, Value> =
                old.into_iter().map(|(k, o)| (k.clone(), Some(&v[&k]).filter(|n| n.is_string()).cloned().unwrap_or(o))).collect();
            exchange(self.brand, self.device.clone(), Value::Object(tokens))
        });
        *self = match renewed {
            Err(Error::Invalid(m)) if m != APP => again(&host::account("hyundai_kia")?)?,
            other => other?,
        };
        Ok(())
    }

    /// The cloud forgot this « phone »: another id.
    pub fn register(&mut self) -> Result<()> {
        self.device = register(self.brand)?;
        self.keep()
    }
}
