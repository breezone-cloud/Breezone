//! Signing in to Amazon as the Alexa app for iPhone does: OAuth 2 with PKCE, through the pages of
//! Amazon, then the registration of a device named Breezone on the account. Only the token it gives
//! is kept, never the password.

use crate::api::{self, field, form, set_cookies, Cookies, Session, ACCOUNT, API, BROWSER, SITES, TIMEOUT_MS};
use crate::page::{captcha, refuses, Form, Tag};
use base64::{engine::general_purpose, engine::Engine};
use breezone_module_fcm::{random, uuid};
use breezone_module_sdk::{host, json, Error, Result, Value};
use sha2::{Digest, Sha256};

const SITE: &str = "https://www.amazon.com";
const BACK: &str = "https://www.amazon.com/ap/maplanding";
/// The Alexa app for iPhone.
const DEVICE_TYPE: &str = "A2IVLV5VM2W81";
/// Pages from one form to the next.
const HOPS: usize = 6;

pub const ASKED: &str = "Amazon asks for the code of the two-step verification: enter it in « Code », then connect again";
pub const WRONG_CODE: &str = "Amazon refuses this code: enter a new one in « Code », then connect again";
pub const BAD_LOGIN: &str = "Amazon refuses the e-mail or the password";
pub const CAPTCHA: &str =
    "Amazon asks to copy the characters of a picture, which Breezone cannot do: sign in once at amazon.com from the same Internet connection, then try again later";
pub const OTHER: &str = "Amazon asks for another verification: turn on the two-step verification of the Amazon account, with an authenticator app, then connect again";

fn unexpected(what: &str) -> Error {
    Error::Unreachable(format!("Amazon: unexpected answer while signing in ({what})"))
}

/// A field of the query of an address.
fn query(url: &str, name: &str) -> Option<String> {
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

/// The path of an address of the site: the cookies and what is typed go nowhere else.
fn here(url: &str) -> Result<String> {
    match url.strip_prefix(SITE) {
        Some(p) if p.starts_with('/') => Ok(p.to_string()),
        None if url.starts_with('/') && !url.starts_with("//") => Ok(url.to_string()),
        _ => Err(unexpected("another site")),
    }
}

enum Step {
    /// The code to register with.
    Done(String),
    Page {
        path: String,
        html: String,
    },
}

/// A sign-in under way: what the code of the two-step verification goes with.
struct Attempt {
    cookies: Cookies,
    verifier: String,
    serial: String,
    /// The form that waits for the code.
    path: String,
    hidden: Tag,
}

impl Attempt {
    fn new() -> Result<Self> {
        let plain = general_purpose::STANDARD_NO_PAD;
        let app = json!({
            "device_user_dictionary": [],
            "device_registration_data": {"software_version": "1"},
            "app_identifier": {"app_version": "2.2.798175", "bundle_id": api::BUNDLE},
        });
        // Those of the app: without them Amazon asks to read a picture.
        let cookies = [("frc", plain.encode(random::<313>()?)), ("map-md", plain.encode(app.to_string()))];
        Ok(Attempt {
            cookies: cookies.map(|(k, v)| (k.to_string(), v)).into(),
            verifier: general_purpose::URL_SAFE_NO_PAD.encode(random::<32>()?),
            serial: uuid()?.replace('-', "").to_uppercase(),
            path: String::new(),
            hidden: Tag::new(),
        })
    }

    fn kept(v: &Value) -> Option<Self> {
        let map = |k: &str| Some(v[k].as_object()?.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect());
        Some(Attempt { cookies: map("cookies")?, verifier: field(v, "verifier")?, serial: field(v, "serial")?, path: field(v, "path")?, hidden: map("hidden")? })
    }

    /// Kept until the code comes.
    fn wait(&self, email: &str) -> Result<()> {
        let kept = json!({"cookies": self.cookies, "verifier": self.verifier, "serial": self.serial, "path": self.path, "hidden": self.hidden});
        host::account_update(&json!({"code": null, "attempt": kept, "email_used": email, "resume": true}))
    }

    fn client(&self) -> String {
        format!("{}#{DEVICE_TYPE}", self.serial).bytes().map(|b| format!("{b:02x}")).collect()
    }

    fn send(&mut self, method: &str, path: &str, body: Option<&str>) -> Result<host::Answer> {
        let cookies = api::cookie_header(&self.cookies);
        let mut headers = vec![("User-Agent", BROWSER), ("Accept", "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8"), ("Accept-Language", "en-US"), ("Cookie", &cookies)];
        if body.is_some() {
            headers.extend([("Content-Type", "application/x-www-form-urlencoded"), ("Origin", SITE)]);
        }
        let a = host::request(method, &format!("{SITE}{path}"), &headers, body.map(str::as_bytes), TIMEOUT_MS)?;
        for (k, v) in set_cookies(&a) {
            match v {
                Some(v) => self.cookies.insert(k, v),
                None => self.cookies.remove(&k),
            };
        }
        Ok(a)
    }

    /// Follows a request up to a page, or to the end of the sign-in.
    fn go(&mut self, method: &str, path: &str, body: Option<&str>) -> Result<Step> {
        let mut path = path.to_string();
        let mut a = self.send(method, &path, body)?;
        for _ in 0..HOPS {
            match a.status {
                300..=399 => {
                    let to = a.headers.iter().find(|h| h.name.eq_ignore_ascii_case("location")).map(|h| h.value.clone()).ok_or_else(|| unexpected("no way on"))?;
                    if to.starts_with(BACK) || to.starts_with("/ap/maplanding") {
                        return query(&to, "openid.oa2.authorization_code").map(Step::Done).ok_or_else(|| unexpected("no code"));
                    }
                    path = here(&to)?;
                    a = self.send("GET", &path, None)?;
                }
                // The sign-in page comes with a 404 as well.
                200 | 404 => return Ok(Step::Page { path, html: String::from_utf8_lossy(&a.body).into_owned() }),
                429 => return Err(Error::Unreachable(api::TOO_MANY.into())),
                s => return Err(unexpected(&format!("HTTP {s}"))),
            }
        }
        Err(unexpected("too many pages"))
    }

    fn open(&mut self, language: &str) -> Result<Step> {
        let client = format!("device:{}", self.client());
        let challenge = general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier.as_bytes()));
        let asked = form([
            ("openid.return_to", BACK),
            ("openid.oa2.code_challenge_method", "S256"),
            ("openid.assoc_handle", "amzn_dp_project_dee_ios"),
            ("openid.identity", "http://specs.openid.net/auth/2.0/identifier_select"),
            ("pageId", "amzn_dp_project_dee_ios"),
            ("accountStatusPolicy", "P1"),
            ("openid.claimed_id", "http://specs.openid.net/auth/2.0/identifier_select"),
            ("openid.mode", "checkid_setup"),
            ("openid.ns.oa2", "http://www.amazon.com/ap/ext/oauth/2"),
            ("openid.oa2.client_id", &client),
            ("language", language),
            ("openid.ns.pape", "http://specs.openid.net/extensions/pape/1.0"),
            ("openid.oa2.code_challenge", &challenge),
            ("openid.oa2.scope", "device_auth_access"),
            ("openid.ns", "http://specs.openid.net/auth/2.0"),
            ("openid.pape.max_auth_age", "0"),
            ("openid.oa2.response_type", "code"),
        ]);
        self.go("GET", &format!("/ap/signin?{asked}"), None)
    }

    /// Sends a form of a page, its hidden inputs with what is typed.
    fn submit(&mut self, path: &str, hidden: Tag, typed: &[(&str, &str)]) -> Result<Step> {
        let mut fields = hidden;
        fields.extend(typed.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let body = form(fields.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        self.go("POST", path, Some(&body))
    }

    /// The e-mail then the password, each on its page.
    fn enter(&mut self, email: &str, password: &str) -> Result<Step> {
        let mut step = self.open("en-US")?;
        if matches!(&step, Step::Page { html, .. } if captcha(html)) {
            // An account of Japan meets one in English only.
            step = self.open("ja_JP")?;
        }
        for (name, value) in [("email", email), ("password", password)] {
            let Step::Page { path, html } = &step else { return Ok(step) };
            let Some(page) = Form::of(html).filter(|f| f.asks(name)) else { break };
            let to = target(&page, path)?;
            step = self.submit(&to, page.hidden(), &[(name, value)])?;
            if matches!(&step, Step::Page { html, .. } if refuses(html) && !captcha(html)) {
                return Err(Error::Invalid(BAD_LOGIN.into()));
            }
        }
        Ok(step)
    }

    /// The page that waits for the code, if this is one.
    fn waits(&mut self, path: &str, html: &str) -> Result<bool> {
        let Some(page) = Form::of(html).filter(|f| f.asks("otpCode")) else { return Ok(false) };
        self.path = target(&page, path)?;
        self.hidden = page.hidden();
        Ok(true)
    }

    fn verify(&mut self, code: &str) -> Result<Step> {
        let (path, hidden) = (self.path.clone(), self.hidden.clone());
        self.submit(&path, hidden, &[("otpCode", code), ("mfaSubmit", "Submit"), ("rememberDevice", "false")])
    }

    /// Registers Breezone on the account, for the token kept.
    fn register(self, code: &str, email: &str) -> Result<()> {
        let asked = json!({
            "requested_extensions": ["device_info", "customer_info"],
            "cookies": {"website_cookies": [], "domain": ".amazon.com"},
            "registration_data": {
                "domain": "Device",
                "app_version": api::APP_VERSION,
                "device_type": DEVICE_TYPE,
                "device_name": "%FIRST_NAME%'s%DUPE_STRATEGY_1ST%Breezone",
                "os_version": api::OS_VERSION,
                "device_serial": self.serial,
                "device_model": "iPhone",
                "app_name": "Breezone",
                "software_version": "1",
            },
            "auth_data": {
                "use_global_authentication": "true",
                "client_id": self.client(),
                "authorization_code": code,
                "code_verifier": self.verifier,
                "code_algorithm": "SHA-256",
                "client_domain": "DeviceLegacy",
            },
            "user_context_map": {"frc": self.cookies.get("frc")},
            "requested_token_type": ["bearer", "mac_dms", "website_cookies", "store_authentication_cookie"],
        });
        let headers = [("Content-Type", "application/json; charset=utf-8"), ("Accept", "application/json"), ("User-Agent", BROWSER)];
        let a = host::request("POST", &format!("{API}/auth/register"), &headers, Some(asked.to_string().as_bytes()), TIMEOUT_MS)?;
        let v = a.json().unwrap_or(Value::Null);
        let success = &v["response"]["success"];
        let tokens = &success["tokens"];
        let refresh = field(&tokens["bearer"], "refresh_token").ok_or_else(|| unexpected(&format!("not registered, HTTP {}", a.status)))?;
        let mut cookies: Cookies = api::named(&tokens["website_cookies"]).collect();
        if let Some(c) = field(&tokens["store_authentication_cookie"], "cookie") {
            cookies.insert("session-token".into(), c.replace('"', ""));
        }
        let mut s = Session { site: "com".into(), customer: String::new(), cookies, csrf: None };
        let site = if success["extensions"]["customer_info"]["home_region"] == "FE" {
            "co.jp".to_string()
        } else {
            let v = s.ask("GET", "/api/welcome", None, false)?.json().unwrap_or(Value::Null);
            let told = field(&v, "alexaHostName").and_then(|h| Some(h.split_once(".amazon.")?.1.to_lowercase()));
            told.filter(|t| SITES.iter().any(|(s, _)| s == t)).unwrap_or(s.site.clone())
        };
        if site != s.site {
            s.cookies = api::cookies(&refresh, &site)?.ok_or_else(|| unexpected("no access"))?;
            s.csrf = None;
            s.site = site;
        }
        let me = s.ask("GET", "/api/users/me", None, false)?;
        s.customer = me.json().ok().and_then(|v| field(&v, "id")).ok_or_else(|| unexpected(&format!("no customer, HTTP {}", me.status)))?;
        host::account_update(&json!({
            "password": null, "code": null, "attempt": null, "email_used": email, "renewed_at": null,
            "refresh_token": refresh, "serial": self.serial,
            "site": s.site, "customer": s.customer, "cookies": s.cookies, "csrf": s.csrf,
        }))
    }
}

fn target(form: &Form, page: &str) -> Result<String> {
    if form.action.is_empty() {
        Ok(page.to_string())
    } else {
        here(&form.action)
    }
}

/// Signs in. The code of an authenticator app may come at once; that of a text message comes with
/// a second connection, which goes on with the first.
pub fn sign_in(email: &str, password: &str) -> Result<()> {
    let account = host::account(ACCOUNT)?;
    let mut code = field(&account, "code").map(|c| c.replace(' ', ""));
    let tried = code.is_some();
    // The code goes with the sign-in that asked for it.
    let kept = Attempt::kept(&account["attempt"]).filter(|_| code.is_some() && field(&account, "email_used").as_deref() == Some(email));
    let resumed = match kept {
        Some(mut a) => {
            let step = a.verify(code.as_deref().unwrap_or_default())?;
            // Amazon asks who signs in again: that sign-in has ended, the code goes with a new one.
            let ended = matches!(&step, Step::Page { html, .. } if Form::of(html).is_some_and(|f| !f.asks("otpCode") && (f.asks("email") || f.asks("password"))));
            (!ended).then(|| {
                code = None;
                (a, step)
            })
        }
        None => None,
    };
    let (mut attempt, mut step) = match resumed {
        Some(r) => r,
        None => {
            let mut a = Attempt::new()?;
            let step = a.enter(email, password)?;
            (a, step)
        }
    };
    loop {
        let (path, html) = match step {
            Step::Done(done) => return attempt.register(&done, email),
            Step::Page { path, html } => (path, html),
        };
        if !attempt.waits(&path, &html)? {
            // The next try does not go on with this one.
            host::account_update(&json!({"attempt": null, "resume": true}))?;
            return Err(Error::Invalid(if captcha(&html) { CAPTCHA } else { OTHER }.into()));
        }
        let Some(typed) = code.take() else {
            attempt.wait(email)?;
            return Err(Error::Invalid(if tried { WRONG_CODE } else { ASKED }.into()));
        };
        step = attempt.verify(&typed)?;
    }
}
