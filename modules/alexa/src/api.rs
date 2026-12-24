//! The API of the Alexa app (not documented by Amazon).

use breezone_module_fcm::encode;
use breezone_module_sdk::{host, json, Error, Result, Value};
use std::collections::BTreeMap;

pub const ACCOUNT: &str = "alexa";
pub const APP_VERSION: &str = "2.2.798175.0";
pub const OS_VERSION: &str = "27.3.1";
pub const BUNDLE: &str = "com.amazon.echo";
const MAP_VERSION: &str = "6.20.0";
pub const API: &str = "https://api.amazon.com";
/// The pages of the sign-in and the API of the site answer a browser.
pub const BROWSER: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/152.0.0.0 Safari/537.36 Edg/152.0.0.0";
const APP: &str = "AmazonWebView/Amazon Alexa/2.2.798175.0/iOS/27.3.1/iPhone";
pub const TIMEOUT_MS: u32 = 15_000;
/// A refusal right after new cookies is not one of the cookies: they are not asked again before.
const RENEW_EVERY_S: i64 = 600;

pub const REFUSED: &str = "Amazon refuses this account: link it again in Settings › Accounts and services";
pub const TOO_MANY: &str = "Amazon refuses more requests for now: try again later";

/// Where an account may be (`alexa.amazon.…`, among the permissions of the module), and the
/// language spoken there.
pub const SITES: [(&str, &str); 17] = [
    ("com", "en-US"),
    ("fr", "fr-FR"),
    ("de", "de-DE"),
    ("es", "es-ES"),
    ("it", "it-IT"),
    ("co.uk", "en-GB"),
    ("com.be", "fr-BE"),
    ("nl", "nl-NL"),
    ("pl", "pl-PL"),
    ("se", "sv-SE"),
    ("ie", "en-IE"),
    ("ca", "en-CA"),
    ("com.mx", "es-MX"),
    ("com.br", "pt-BR"),
    ("com.au", "en-AU"),
    ("co.jp", "ja-JP"),
    ("in", "en-IN"),
];

pub type Cookies = BTreeMap<String, String>;

pub fn field(a: &Value, k: &str) -> Option<String> {
    a[k].as_str().map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

pub fn form<'a>(fields: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    fields.into_iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&")
}

pub fn cookie_header(cookies: &Cookies) -> String {
    cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
}

/// The cookies an answer sets, `None` for one it takes back.
pub fn set_cookies(a: &host::Answer) -> impl Iterator<Item = (String, Option<String>)> + '_ {
    a.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("set-cookie")).filter_map(|h| {
        let (k, v) = h.value.split(';').next()?.split_once('=')?;
        let v = v.trim();
        Some((k.trim().to_string(), (!v.is_empty() && v != "\"\"").then(|| v.to_string())))
    })
}

/// `[{Name, Value}]`, as Amazon hands cookies in JSON.
pub fn named(list: &Value) -> impl Iterator<Item = (String, String)> + '_ {
    list.as_array().into_iter().flatten().filter_map(|c| Some((c["Name"].as_str()?.to_string(), c["Value"].as_str()?.replace('"', ""))))
}

/// Trades the kept token for the cookies of a site; `None` when Amazon refuses it.
pub fn cookies(refresh: &str, site: &str) -> Result<Option<Cookies>> {
    let domain = format!("www.amazon.{site}");
    let asked = form([
        ("app_name", "Amazon Alexa"),
        ("app_version", APP_VERSION),
        ("di.sdk.version", MAP_VERSION),
        ("source_token", refresh),
        ("package_name", BUNDLE),
        ("di.hw.version", "iPhone"),
        ("platform", "iOS"),
        ("requested_token_type", "auth_cookies"),
        ("source_token_type", "refresh_token"),
        ("di.os.name", "iOS"),
        ("di.os.version", OS_VERSION),
        ("current_version", MAP_VERSION),
        ("previous_version", MAP_VERSION),
        ("domain", &domain),
    ]);
    let headers = [("Content-Type", "application/x-www-form-urlencoded"), ("Accept", "application/json"), ("User-Agent", BROWSER)];
    let a = host::request("POST", &format!("{API}/auth/token"), &headers, Some(asked.as_bytes()), TIMEOUT_MS)?;
    match a.status {
        200..=299 => {
            let v = a.json().unwrap_or(Value::Null);
            let all: Cookies = v["response"]["tokens"]["cookies"].as_object().into_iter().flat_map(|o| o.values()).flat_map(named).collect();
            if all.is_empty() {
                return Err(Error::Unreachable("Amazon: unexpected answer (no access)".into()));
            }
            Ok(Some(all))
        }
        400 | 401 => Ok(None),
        429 => Err(Error::Unreachable(TOO_MANY.into())),
        s => Err(Error::Unreachable(format!("Amazon: HTTP {s}"))),
    }
}

/// The account as it is linked.
#[derive(Clone)]
pub struct Session {
    pub site: String,
    /// Tells an account from another.
    pub customer: String,
    pub cookies: Cookies,
    pub csrf: Option<String>,
}

impl Session {
    pub fn language(&self) -> &'static str {
        SITES.iter().find(|(s, _)| *s == self.site).map_or("en-US", |(_, l)| l)
    }

    fn from(a: &Value) -> Option<Self> {
        let cookies = a["cookies"].as_object()?.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect();
        Some(Session { site: field(a, "site")?, customer: field(a, "customer")?, cookies, csrf: field(a, "csrf") })
    }

    /// One request of the site of Alexa, whatever it answers.
    pub fn ask(&mut self, method: &str, path: &str, body: Option<&Value>, app: bool) -> Result<host::Answer> {
        let mut cookies = self.cookies.clone();
        if let Some(c) = &self.csrf {
            cookies.insert("csrf".into(), c.clone());
        }
        let cookies = cookie_header(&cookies);
        let body = body.map(Value::to_string);
        let mut headers = vec![("Cookie", cookies.as_str()), ("User-Agent", if app { APP } else { BROWSER }), ("Accept", "application/json"), ("Accept-Language", self.language())];
        let csrf = self.csrf.clone();
        if let Some(c) = &csrf {
            headers.push(("csrf", c));
        }
        if body.is_some() {
            headers.push(("Content-Type", "application/json; charset=utf-8"));
        }
        let a = host::request(method, &format!("https://alexa.amazon.{}{path}", self.site), &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
        if let Some((_, Some(c))) = set_cookies(&a).find(|(k, _)| k == "csrf") {
            self.csrf = Some(c);
        }
        Ok(a)
    }
}

/// Without a valid access, the site refuses, or sends to its sign-in page.
fn signed_out(a: &host::Answer) -> bool {
    matches!(a.status, 300..=399 | 401 | 403) || (a.status == 200 && a.body.trim_ascii_start().starts_with(b"<"))
}

pub fn session() -> Result<Session> {
    let a = host::account(ACCOUNT).map_err(|_| Error::Invalid("Amazon: link the account in Settings › Accounts and services".into()))?;
    field(&a, "refresh_token").and_then(|_| Session::from(&a)).ok_or_else(|| Error::Invalid(REFUSED.into()))
}

/// New cookies for the account; an error when Amazon refuses them.
fn renew(mut s: Session) -> Result<Session> {
    let refused = || Error::Invalid(REFUSED.into());
    let a = host::account(ACCOUNT)?;
    let now = host::now();
    if a["renewed_at"].as_i64().is_some_and(|t| (0..RENEW_EVERY_S).contains(&(now - t))) {
        return Err(refused());
    }
    let refresh = field(&a, "refresh_token").ok_or_else(refused)?;
    let Some(cookies) = cookies(&refresh, &s.site)? else {
        // Not asked again and again with what Amazon refuses.
        host::account_update(&json!({"refresh_token": null, "cookies": null, "csrf": null}))?;
        return Err(refused());
    };
    s.cookies = cookies;
    s.csrf = None;
    host::account_update(&json!({"cookies": s.cookies, "csrf": null, "renewed_at": now}))?;
    Ok(s)
}

fn send(method: &str, path: &str, body: Option<&Value>, app: bool) -> Result<Value> {
    let mut s = session()?;
    let mut csrf = s.csrf.clone();
    let once = |s: &mut Session| {
        // An order goes with the token any reading gives.
        if method != "GET" && s.csrf.is_none() {
            s.ask("GET", "/api/users/me", None, false)?;
        }
        s.ask(method, path, body, app)
    };
    let mut a = once(&mut s)?;
    if signed_out(&a) {
        s = renew(s)?;
        csrf = None;
        a = once(&mut s)?;
    }
    if s.csrf != csrf {
        host::account_update(&json!({"csrf": s.csrf}))?;
    }
    match a.status {
        _ if signed_out(&a) => Err(Error::Invalid(REFUSED.into())),
        200..=299 => Ok(a.json().unwrap_or(Value::Null)),
        429 => Err(Error::Unreachable(TOO_MANY.into())),
        s => Err(Error::Unreachable(format!("Amazon: HTTP {s}"))),
    }
}

pub fn call(method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    send(method, path, body, false)
}

/// The devices (« endpoints ») a GraphQL query gives.
pub fn endpoints(name: &str, query: &str, variables: Value) -> Result<Vec<Value>> {
    let asked = json!({"operationName": name, "query": query, "variables": variables});
    let mut v = send("POST", "/nexus/v1/graphql", Some(&asked), true)?;
    if v.is_array() {
        v = v[0].take();
    }
    match v["data"]["listEndpoints"]["endpoints"].take() {
        Value::Array(list) => Ok(list),
        _ => Err(Error::Unreachable("Amazon: unexpected answer (devices)".into())),
    }
}
