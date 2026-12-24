//! Signing in to a Panasonic ID as the Comfort Cloud app does: OAuth 2 with PKCE, through the
//! pages of Panasonic. Only the access it gives is kept, never the password.

use crate::api::{field, reason, Cloud, ACCOUNT, AGENT, TIMEOUT_MS};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use breezone_module_fcm::{encode, random};
use breezone_module_sdk::{host, json, serde_json, Error, Result, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const AUTH: &str = "https://authglb.digital.panasonic.com";
/// The Comfort Cloud app for Android.
const CLIENT: &str = "Xmy6xIYIitMxngjB2rHvlm6HSDNnaMJx";
const AUTH0: &str = "eyJuYW1lIjoiQXV0aDAuQW5kcm9pZCIsImVudiI6eyJhbmRyb2lkIjoiMzAifSwidmVyc2lvbiI6IjIuOS4zIn0=";
const TENANT: &str = "pdpauthglb-a1";
const BACK: &str = "panasonic-iot-cfc://authglb.digital.panasonic.com/android/com.panasonic.ACCsmart/callback";
const SCOPE: &str = "openid offline_access comfortcloud.control a2w.control";
/// Pages from one form to the next.
const HOPS: usize = 8;
/// How many times it is asked whether a code was accepted, and how often.
const TRIES: usize = 5;
const TRY_MS: u32 = 1000;

pub const WRONG: &str = "Panasonic refuses the e-mail or the password";
pub const LOCKED: &str = "Panasonic has locked this account after too many tries: reset its password in the Comfort Cloud app, or try again later";
pub const ASKED: &str = "Panasonic asks for the code of the two-step verification: enter it in « Code », then connect again";
pub const WRONG_CODE: &str = "Panasonic refuses this code: enter a new one in « Code », then connect again";
pub const OTHER: &str = "Panasonic asks for something else before signing in: open the Comfort Cloud app, sign in there, then connect again";

type Fields = BTreeMap<String, String>;

fn unexpected(what: &str) -> Error {
    Error::Unreachable(format!("Panasonic: unexpected answer while signing in ({what})"))
}

fn form<'a>(fields: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    fields.into_iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&")
}

fn decode(s: &str) -> String {
    let mut out = vec![];
    let mut rest = s.as_bytes();
    while let Some((&b, after)) = rest.split_first() {
        let code = after.get(..2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        let (byte, next) = match (b, code) {
            (b'%', Some(c)) => (c, &after[2..]),
            _ => (b, after),
        };
        out.push(byte);
        rest = next;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A field of the query of an address.
pub fn query(url: &str, name: &str) -> Option<String> {
    let q = url.split_once('?')?.1.split('#').next()?;
    q.split('&').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == name).map(|(_, v)| decode(v)).filter(|v| !v.is_empty())
}

fn unescape(s: &str) -> String {
    s.replace("&#x2F;", "/")
        .replace("&#x3D;", "=")
        .replace("&quot;", "\"")
        .replace("&#34;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    ['"', '\''].iter().find_map(|q| {
        let from = tag.find(&format!(" {name}={q}"))? + name.len() + 3;
        tag[from..].split(*q).next().map(unescape)
    })
}

/// The hidden fields of the page that follows the password.
pub fn hidden(html: &str) -> Fields {
    let inputs = html.split('<').filter(|t| t.starts_with("input"));
    inputs.filter(|t| attribute(t, "type").as_deref() == Some("hidden")).filter_map(|t| Some((attribute(t, "name")?, attribute(t, "value").unwrap_or_default()))).collect()
}

/// A string of the script of a page: `key: "…"`.
fn string(html: &str, key: &str) -> Option<String> {
    html.match_indices(key).find_map(|(i, _)| {
        let rest = html[i + key.len()..].trim_start_matches(['"', '\'']).trim_start().strip_prefix(':')?.trim_start();
        serde_json::Deserializer::from_str(rest).into_iter::<String>().next()?.ok().filter(|s| !s.is_empty())
    })
}

/// Where the pages of a sign-in end.
enum End {
    /// The code to trade for an access.
    Done(String),
    Page(String),
}

/// A sign-in under way: what the code of the two-step verification goes with.
#[derive(Default)]
struct Attempt {
    cookies: Fields,
    verifier: String,
    /// Who checks the code, the token of the check, and the page told once it is accepted.
    checker: String,
    ticket: String,
    then: String,
}

impl Attempt {
    fn new() -> Result<Self> {
        Ok(Attempt { verifier: URL_SAFE_NO_PAD.encode(random::<32>()?), ..Default::default() })
    }

    fn kept(v: &Value) -> Option<Self> {
        let cookies = v["cookies"].as_object()?.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
        Some(Attempt { cookies, verifier: field(v, "verifier")?, checker: field(v, "checker")?, ticket: field(v, "ticket")?, then: field(v, "then")? })
    }

    /// Kept until the code comes.
    fn wait(&self, email: &str) -> Result<()> {
        let kept = json!({"cookies": self.cookies, "verifier": self.verifier, "checker": self.checker, "ticket": self.ticket, "then": self.then});
        host::account_update(&json!({"code": null, "attempt": kept, "email_used": email, "resume": true}))
    }

    fn send(&mut self, method: &str, url: &str, kind: &str, body: Option<&str>) -> Result<host::Answer> {
        // The cookies and what is typed go nowhere else.
        if !url.strip_prefix(AUTH).is_some_and(|p| p.starts_with('/')) {
            return Err(unexpected("another site"));
        }
        let cookies = self.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
        let mut headers = vec![("User-Agent", AGENT), ("Auth0-Client", AUTH0)];
        if !cookies.is_empty() {
            headers.push(("Cookie", &cookies));
        }
        if body.is_some() {
            headers.push(("Content-Type", kind));
        }
        let a = host::request(method, url, &headers, body.map(str::as_bytes), TIMEOUT_MS)?;
        for h in a.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("set-cookie")) {
            let Some((k, v)) = h.value.split(';').next().and_then(|p| p.split_once('=')) else { continue };
            if v.trim().is_empty() {
                self.cookies.remove(k.trim());
            } else {
                self.cookies.insert(k.trim().into(), v.trim().into());
            }
        }
        Ok(a)
    }

    /// Follows the pages after an answer: to the code of the app, or to a page that leads nowhere.
    fn follow(&mut self, answer: host::Answer) -> Result<End> {
        let mut a = answer;
        for _ in 0..HOPS {
            match a.status {
                300..=399 => {
                    let to = a.headers.iter().find(|h| h.name.eq_ignore_ascii_case("location")).map(|h| h.value.clone()).ok_or_else(|| unexpected("no way on"))?;
                    if to.starts_with("panasonic-iot-cfc:") {
                        return query(&to, "code").map(End::Done).ok_or_else(|| unexpected(&query(&to, "error").unwrap_or_else(|| "no code".into())));
                    }
                    let to = if to.contains("://") && !to.starts_with('/') { to } else { format!("{AUTH}/{}", to.trim_start_matches('/')) };
                    a = self.send("GET", &to, "", None)?;
                }
                200 => return Ok(End::Page(String::from_utf8_lossy(&a.body).into_owned())),
                s => return Err(unexpected(&format!("HTTP {s}"))),
            }
        }
        Err(unexpected("too many pages"))
    }

    /// The e-mail and the password.
    fn enter(&mut self, email: &str, password: &str) -> Result<End> {
        let (state, audience) = (URL_SAFE_NO_PAD.encode(random::<15>()?), format!("https://digital.panasonic.com/{CLIENT}/api/v1/"));
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier.as_bytes()));
        let ask = form([
            ("scope", SCOPE),
            ("audience", &audience),
            ("protocol", "oauth2"),
            ("response_type", "code"),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("auth0Client", AUTH0),
            ("client_id", CLIENT),
            ("redirect_uri", BACK),
            ("state", &state),
        ]);
        let a = self.send("GET", &format!("{AUTH}/authorize?{ask}"), "", None)?;
        let state = a.headers.iter().find(|h| h.name.eq_ignore_ascii_case("location")).and_then(|h| query(&h.value, "state"));
        let state = state.ok_or_else(|| unexpected(&format!("no sign-in page, HTTP {}", a.status)))?;
        self.follow(a)?;
        let typed = json!({
            "client_id": CLIENT, "redirect_uri": BACK, "tenant": TENANT, "response_type": "code", "scope": SCOPE, "audience": audience,
            "_csrf": self.cookies.get("_csrf"), "state": state, "_intstate": "deprecated", "lang": "en", "connection": "PanasonicID-Authentication",
            "username": email, "password": password,
        });
        let a = self.send("POST", &format!("{AUTH}/usernamepassword/login"), "application/json", Some(&typed.to_string()))?;
        let html = String::from_utf8_lossy(&a.body).into_owned();
        if a.status != 200 {
            let v = a.json().unwrap_or(Value::Null);
            let code = v["code"].as_str().or(v["error"].as_str()).unwrap_or_default().to_string();
            return Err(match (a.status, code.as_str()) {
                (_, "too_many_attempts" | "too_many_logins" | "password_leaked") => Error::Invalid(LOCKED.into()),
                (_, "invalid_user_password" | "wrong_email_or_password" | "access_denied") | (401, "") => Error::Invalid(WRONG.into()),
                (s, _) => unexpected(format!("HTTP {s} {code}").trim_end()),
            });
        }
        if html.contains("__g_config") {
            return Ok(End::Page(html));
        }
        let fields = hidden(&html);
        if !fields.contains_key("wresult") {
            return Ok(End::Page(html));
        }
        let body = form(fields.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        let a = self.send("POST", &format!("{AUTH}/login/callback"), "application/x-www-form-urlencoded", Some(&body))?;
        self.follow(a)
    }

    /// A request to who checks the codes, only if it is Panasonic's.
    fn check(&self, path: &str, token: &str, body: &Value) -> Result<host::Answer> {
        let own = self.checker.starts_with(&format!("{AUTH}/")) || self.checker == AUTH;
        let its = self.checker.strip_prefix(&format!("https://{TENANT}.")).and_then(|r| r.split('/').next()).is_some_and(|h| h.ends_with(".auth0.com"));
        if !own && !its {
            return Err(unexpected("another site"));
        }
        let bearer = format!("Bearer {token}");
        let headers = [("Authorization", bearer.as_str()), ("Accept", "application/json"), ("Content-Type", "application/json"), ("User-Agent", AGENT)];
        host::request("POST", &format!("{}/api/{path}", self.checker.trim_end_matches('/')), &headers, Some(body.to_string().as_bytes()), TIMEOUT_MS)
    }

    /// Whether the page asks for the code of the two-step verification: that check then starts.
    fn waits(&mut self, html: &str) -> Result<bool> {
        let at = |k: &str| string(html, k);
        let (Some(asked), Some(checker), Some(then)) = (at("requestToken"), at("serviceUrl"), at("postActionURL")) else { return Ok(false) };
        self.checker = checker;
        self.then = then;
        let a = self.check("start-flow", &asked, &json!({"state_transport": "polling"}))?;
        let v = a.json().unwrap_or(Value::Null);
        self.ticket = field(&v, "transactionToken").or_else(|| field(&v, "transaction_token")).ok_or_else(|| unexpected(&format!("no check, HTTP {}", a.status)))?;
        // By text message rather than with an app: it is sent on demand.
        let by = v["deviceAccount"].as_object().or(v["device_account"].as_object());
        let methods = by.and_then(|d| d.get("methods").or(d.get("available_methods")).or(d.get("availableMethods"))).map(Value::to_string).unwrap_or_default();
        if methods.contains("\"sms\"") && !methods.contains("\"otp\"") {
            self.check("send-sms", &self.ticket, &json!({}))?;
        }
        Ok(true)
    }

    /// Gives the code; `None` when the check has ended, another is then needed.
    fn verify(&mut self, email: &str, code: &str) -> Result<Option<End>> {
        let a = self.check("verify-otp", &self.ticket, &json!({"type": "manual_input", "code": code}))?;
        match a.status {
            200..=299 => {}
            400 | 403 => {
                self.wait(email)?;
                return Err(Error::Invalid(WRONG_CODE.into()));
            }
            401 | 404 => return Ok(None),
            s => return Err(unexpected(&format!("HTTP {s}"))),
        }
        for turn in 0..TRIES {
            if turn > 0 {
                host::wait(TRY_MS);
            }
            let v = self.check("transaction-state", &self.ticket, &json!({}))?.json().unwrap_or(Value::Null);
            match v["state"].as_str() {
                Some("accepted") => {
                    let signature = field(&v, "token").ok_or_else(|| unexpected("no signature"))?;
                    let to = if self.then.starts_with('/') { format!("{AUTH}{}", self.then) } else { self.then.clone() };
                    let body = form([("accepted", "true"), ("signature", signature.as_str())]);
                    let a = self.send("POST", &to, "application/x-www-form-urlencoded", Some(&body))?;
                    return self.follow(a).map(Some);
                }
                Some("rejected") => {
                    self.wait(email)?;
                    return Err(Error::Invalid(WRONG_CODE.into()));
                }
                _ => {}
            }
        }
        Err(unexpected("the code is not confirmed"))
    }

    /// Trades the code of the app for the access kept.
    fn finish(&mut self, code: &str, email: &str) -> Result<()> {
        let trade = json!({"scope": "openid", "client_id": CLIENT, "grant_type": "authorization_code", "code": code, "redirect_uri": BACK, "code_verifier": self.verifier});
        let a = self.send("POST", &format!("{AUTH}/oauth/token"), "application/json", Some(&trade.to_string()))?;
        let v = a.json().unwrap_or(Value::Null);
        let (Some(access), Some(refresh)) = (field(&v, "access_token"), field(&v, "refresh_token")) else {
            return Err(unexpected(&format!("no access, HTTP {}{}", a.status, reason(&v))));
        };
        host::account_update(&json!({
            "password": null, "code": null, "attempt": null, "email_used": email, "linked_at": host::now(),
            "client_id": CLIENT, "refresh_token": refresh, "access_token": access, "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(3600),
            "app_client": null,
        }))?;
        // The number the service gives to this app, told with each request.
        Cloud::default().enter()
    }
}

/// Signs in. The code of an authenticator app may come at once; that of a text message comes with
/// a second connection, which goes on with the first.
pub fn sign_in(email: &str, password: &str) -> Result<()> {
    let account = host::account(ACCOUNT)?;
    let mut code = field(&account, "code").map(|c| c.replace(' ', "")).filter(|c| !c.is_empty());
    if let Some(typed) = &code {
        // The code goes with the sign-in that asked for it.
        if let Some(mut a) = Attempt::kept(&account["attempt"]).filter(|_| field(&account, "email_used").as_deref() == Some(email)) {
            match a.verify(email, typed)? {
                Some(End::Done(done)) => return a.finish(&done, email),
                Some(End::Page(_)) => return Err(Error::Invalid(OTHER.into())),
                None => {}
            }
        }
    }
    let mut a = Attempt::new()?;
    let mut end = a.enter(email, password)?;
    loop {
        let html = match end {
            End::Done(done) => return a.finish(&done, email),
            End::Page(html) => html,
        };
        if !a.waits(&html)? {
            return Err(Error::Invalid(OTHER.into()));
        }
        let verified = code.take().map(|c| a.verify(email, &c)).transpose()?.flatten();
        let Some(next) = verified else {
            a.wait(email)?;
            return Err(Error::Invalid(ASKED.into()));
        };
        end = next;
    }
}
