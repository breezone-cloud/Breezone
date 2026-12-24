//! Signing in to Blink as its Android app does: OAuth 2 with PKCE, through the pages of Blink. Only
//! the access it gives is kept, never the password. The app matters: Blink sends its events to the
//! clients of the Android app only.

use crate::api::{self, field, ACCOUNT, AGENT, OAUTH};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use breezone_module_fcm::{encode, random, uuid};
use breezone_module_sdk::{host, json, serde_json, Error, Result, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const BACK: &str = "https://applinks.blink.com/signin/callback";
const TIMEOUT_MS: u32 = 15_000;
/// Pages from the start of the sign-in to its form.
const HOPS: usize = 5;

pub const SENT: &str = "Blink has sent a code by text message or e-mail: enter it in « Code », then connect again";
pub const WRONG_CODE: &str = "Blink refuses this code: check it, or empty « Code » and connect again to receive another";
pub const BAD_LOGIN: &str = "Blink refuses the e-mail or the password";

fn unexpected(what: &str) -> Error {
    Error::Unreachable(format!("Blink: unexpected answer while signing in ({what})"))
}

pub fn form<'a>(fields: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    fields.into_iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&")
}

pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// The token that goes with the forms of the page: in a JSON script of its own.
pub fn csrf(html: &str) -> Option<String> {
    let script = &html[html.find("oauth-args")?..];
    let v: Value = serde_json::from_str(script[script.find('>')? + 1..].split("</script").next()?.trim()).ok()?;
    field(&v, "csrf-token")
}

/// A field of the query of an address. The code of Blink has nothing to decode but `%xx`.
pub fn query(url: &str, name: &str) -> Option<String> {
    let q = url.split_once('?')?.1.split('#').next()?;
    let raw = q.split('&').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == name)?.1;
    let mut out = vec![];
    let mut rest = raw.as_bytes();
    while let Some((&b, after)) = rest.split_first() {
        let code = after.get(..2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        let (byte, next) = match (b, code) {
            (b'%', Some(c)) => (c, &after[2..]),
            _ => (b, after),
        };
        out.push(byte);
        rest = next;
    }
    String::from_utf8(out).ok().filter(|v| !v.is_empty())
}

/// A sign-in under way: what the code Blink sends goes with.
struct Attempt {
    cookies: BTreeMap<String, String>,
    csrf: String,
    verifier: String,
    state: String,
    hardware: String,
}

impl Attempt {
    fn new() -> Result<Self> {
        Ok(Attempt {
            cookies: BTreeMap::new(),
            csrf: String::new(),
            verifier: URL_SAFE_NO_PAD.encode(random::<64>()?),
            state: URL_SAFE_NO_PAD.encode(random::<32>()?),
            // Blink refuses one that is not a UUID.
            hardware: uuid()?.to_uppercase(),
        })
    }

    fn kept(v: &Value) -> Option<Self> {
        let cookies = v["cookies"].as_object()?.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
        Some(Attempt { cookies, csrf: field(v, "csrf")?, verifier: field(v, "verifier")?, state: field(v, "state")?, hardware: field(v, "hardware")? })
    }

    fn to_json(&self) -> Value {
        json!({"cookies": self.cookies, "csrf": self.csrf, "verifier": self.verifier, "state": self.state, "hardware": self.hardware})
    }

    fn send(&mut self, method: &str, path: &str, body: Option<&str>) -> Result<host::Answer> {
        let cookies = self.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
        let referer = format!("{OAUTH}/oauth/v2/signin");
        let mut headers = vec![("User-Agent", AGENT), ("Accept", "text/html,application/json;q=0.9,*/*;q=0.8")];
        if !cookies.is_empty() {
            headers.push(("Cookie", &cookies));
        }
        if body.is_some() {
            headers.extend([("Content-Type", "application/x-www-form-urlencoded"), ("Origin", OAUTH), ("Referer", &referer)]);
        }
        let a = host::request(method, &format!("{OAUTH}{path}"), &headers, body.map(str::as_bytes), TIMEOUT_MS)?;
        for h in a.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("set-cookie")) {
            let Some((k, v)) = h.value.split(';').next().and_then(|p| p.split_once('=')) else { continue };
            if v.trim().is_empty() {
                self.cookies.remove(k.trim());
            } else {
                self.cookies.insert(k.trim().into(), v.trim().into());
            }
        }
        match a.status {
            426 => Err(Error::Invalid(api::TOO_OLD.into())),
            429 => Err(Error::Unreachable(api::TOO_MANY.into())),
            s if s >= 500 => Err(Error::Unreachable(format!("Blink: HTTP {s}"))),
            _ => Ok(a),
        }
    }

    /// Opens the page of the sign-in, for what its form needs.
    fn open(&mut self) -> Result<()> {
        let asked = challenge(&self.verifier);
        let mut path = format!(
            "/oauth/v2/authorize?{}",
            form([
                ("client_id", api::CLIENT),
                ("redirect_uri", BACK),
                ("response_type", "code"),
                ("scope", "client"),
                ("state", &self.state),
                ("code_challenge", &asked),
                ("code_challenge_method", "S256"),
                ("hardware_id", &self.hardware),
                ("app_brand", "blink"),
                ("app_version", "Version 60.0"),
                ("device_brand", "Breezone"),
                ("device_model", "Breezone"),
                ("device_os_version", "Android 14"),
            ])
        );
        for _ in 0..HOPS {
            let a = self.send("GET", &path, None)?;
            if let Some(to) = location(&a) {
                // The cookies are for this site only.
                path = match to.strip_prefix(OAUTH) {
                    Some(p) if p.starts_with('/') => p.to_string(),
                    None if to.starts_with('/') && !to.starts_with("//") => to,
                    _ => return Err(unexpected("another site")),
                };
                continue;
            }
            if !(200..300).contains(&a.status) {
                return Err(unexpected(&format!("HTTP {}", a.status)));
            }
            if let Some(token) = csrf(&String::from_utf8_lossy(&a.body)) {
                self.csrf = token;
                return Ok(());
            }
            if path == "/oauth/v2/signin" {
                break;
            }
            path = "/oauth/v2/signin".into();
        }
        Err(unexpected("no sign-in form"))
    }

    /// Trades the sign-in, once accepted, for the access kept in the account.
    fn finish(mut self, email: &str) -> Result<()> {
        // Without parameters: Blink finds them again with the cookies.
        let a = self.send("GET", "/oauth/v2/authorize", None)?;
        let to = location(&a).filter(|l| l.starts_with(BACK)).ok_or_else(|| unexpected(&format!("no way back, HTTP {}", a.status)))?;
        if query(&to, "state").is_some_and(|s| s != self.state) {
            return Err(unexpected("another sign-in"));
        }
        let code = query(&to, "code").ok_or_else(|| unexpected("no code"))?;
        let trade = [
            ("grant_type", "authorization_code"),
            ("redirect_uri", BACK),
            ("code", &code),
            ("code_verifier", &self.verifier),
            ("client_id", api::CLIENT),
            ("hardware_id", &self.hardware),
            ("scope", "client"),
            ("app_brand", "blink"),
        ];
        let (status, answer) = api::token(&form(trade))?;
        let (Some(access), Some(refresh)) = (field(&answer, "access_token"), field(&answer, "refresh_token")) else {
            return Err(unexpected(&format!("no access, HTTP {status}")));
        };
        let (tier, id) = api::home(&access)?;
        host::account_update(&json!({
            "password": null, "code": null, "attempt": null, "email_used": email,
            "hardware_id": self.hardware, "tier": tier, "account_id": id,
            "access_token": access, "refresh_token": refresh, "expires_at": api::until(&answer),
        }))
    }
}

fn location(a: &host::Answer) -> Option<String> {
    if !(300..400).contains(&a.status) {
        return None;
    }
    a.headers.iter().find(|h| h.name.eq_ignore_ascii_case("location")).map(|h| h.value.clone()).filter(|l| !l.is_empty())
}

/// Signs in: a first time with the password, Blink then sends a code; a second time with it.
pub fn sign_in(email: &str, password: &str) -> Result<()> {
    let account = host::account(ACCOUNT)?;
    // The code goes with the sign-in that asked for it.
    let kept = Attempt::kept(&account["attempt"]).filter(|_| field(&account, "email_used").as_deref() == Some(email));
    if let (Some(code), Some(mut attempt)) = (field(&account, "code"), kept) {
        let sent = form([("2fa_code", code.as_str()), ("csrf-token", &attempt.csrf), ("remember_me", "false")]);
        let a = attempt.send("POST", "/oauth/v2/2fa/verify", Some(&sent))?;
        if (200..300).contains(&a.status) {
            return attempt.finish(email);
        }
        // The same sign-in takes another try.
        host::account_update(&json!({"code": null, "attempt": attempt.to_json(), "resume": true}))?;
        return Err(Error::Invalid(WRONG_CODE.into()));
    }
    let mut attempt = Attempt::new()?;
    attempt.open()?;
    let typed = form([("username", email), ("password", password), ("csrf-token", &attempt.csrf)]);
    let a = attempt.send("POST", "/oauth/v2/signin", Some(&typed))?;
    match a.status {
        202 | 412 => {
            host::account_update(&json!({"code": null, "attempt": attempt.to_json(), "email_used": email, "resume": true}))?;
            Err(Error::Invalid(SENT.into()))
        }
        200 | 300..=399 => attempt.finish(email),
        400 | 401 | 403 => Err(Error::Invalid(BAD_LOGIN.into())),
        s => Err(unexpected(&format!("HTTP {s}"))),
    }
}
