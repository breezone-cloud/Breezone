//! Signing in to MELCloud Home as its app does: OAuth 2 with PKCE, whose login page is a form of
//! Amazon Cognito. Only the access it gives is kept, never the password.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use breezone_module_sdk::{host, json, Error, Result, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const AUTH: &str = "https://auth.melcloudhome.com";
const LOGIN_HOST: &str = "live-melcloudhome.auth.eu-west-1.amazoncognito.com";
const CLIENT: &str = "homemobile";
const BACK: &str = "melcloudhome://";
const SCOPE: &str = "openid profile email offline_access IdentityServerApi";
const TIMEOUT_MS: u32 = 10_000;
/// Pages from one end of the sign-in to the other.
const HOPS: usize = 15;

pub const WRONG: &str = "MELCloud Home refuses the e-mail or the password";

fn unexpected(what: &str) -> Error {
    Error::Unreachable(format!("MELCloud Home: unexpected answer while signing in ({what})"))
}

fn random<const N: usize>() -> Result<String> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| Error::Unreachable(format!("no random bytes: {e}")))?;
    Ok(URL_SAFE_NO_PAD.encode(b))
}

pub fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn decode(s: &str) -> String {
    let mut out = vec![];
    let mut rest = s.as_bytes();
    while let Some((&b, after)) = rest.split_first() {
        let code = after.get(..2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b, code) {
            (b'%', Some(c)) => {
                out.push(c);
                rest = &after[2..];
            }
            _ => {
                out.push(if b == b'+' { b' ' } else { b });
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn form<'a>(fields: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    fields.into_iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&")
}

/// A field of the query of an address.
pub fn query(url: &str, name: &str) -> Option<String> {
    let q = url.split_once('?')?.1.split('#').next()?;
    q.split('&').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == name).map(|(_, v)| decode(v)).filter(|v| !v.is_empty())
}

fn origin(url: &str) -> &str {
    let start = url.find("://").map_or(0, |i| i + 3);
    url[start..].find(['/', '?', '#']).map_or(url, |i| &url[..start + i])
}

fn host_of(url: &str) -> &str {
    let o = origin(url);
    o.split_once("://").map_or(o, |(_, h)| h)
}

/// Where a link of a page leads.
pub fn join(base: &str, link: &str) -> String {
    let path = link.split(['?', '#']).next().unwrap_or_default();
    if path.contains("://") {
        link.to_string()
    } else if link.starts_with("//") {
        format!("https:{link}")
    } else if link.starts_with('/') {
        format!("{}{link}", origin(base))
    } else {
        let page = base.split(['?', '#']).next().unwrap_or(base);
        if page.len() == origin(base).len() {
            return format!("{page}/{link}");
        }
        let dir = if path.is_empty() { page } else { page.rfind('/').filter(|i| *i >= origin(base).len()).map_or(page, |i| &page[..=i]) };
        format!("{dir}{link}")
    }
}

fn unescape(s: &str) -> String {
    s.replace("&#x2F;", "/").replace("&#x3D;", "=").replace("&quot;", "\"").replace("&#39;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    ['"', '\''].iter().find_map(|q| {
        let from = tag.find(&format!(" {name}={q}"))? + name.len() + 3;
        tag[from..].split(*q).next().map(unescape)
    })
}

fn tags<'a>(html: &'a str, name: &'a str) -> impl Iterator<Item = &'a str> {
    html.split('<').filter(move |t| t.strip_prefix(name).is_some_and(|r| r.starts_with(char::is_whitespace))).map(|t| t.split('>').next().unwrap_or(t))
}

/// The form of the login page: where it is sent, and the hidden fields that go with it.
pub fn login_form(html: &str) -> Option<(String, Vec<(String, String)>)> {
    // The page has the form twice (for wide and narrow screens): the first is enough.
    let at = html.match_indices("<form").map(|(i, _)| i).find(|i| html[*i..].split("</form").next().is_some_and(|f| f.contains("password")))?;
    let form = html[at..].split("</form").next()?;
    let action = tags(form, "form").next().and_then(|t| attribute(t, "action")).unwrap_or_default();
    let fields =
        tags(form, "input").filter_map(|t| Some((attribute(t, "name")?, attribute(t, "value").unwrap_or_default()))).filter(|(k, _)| k != "username" && k != "password").collect();
    Some((action, fields))
}

/// Where the pages of a sign-in end.
enum End {
    Code(String),
    Page { url: String, html: String },
}

/// The cookies of each site, for the time of a sign-in.
#[derive(Default)]
struct Browser(BTreeMap<String, BTreeMap<String, String>>);

impl Browser {
    fn send(&mut self, method: &str, url: &str, body: Option<&str>) -> Result<host::Answer> {
        let site = host_of(url).to_string();
        let cookies = self.0.get(&site).map(|c| c.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")).unwrap_or_default();
        let mut headers = vec![("User-Agent", crate::AGENT), ("Accept", "text/html,application/json;q=0.9,*/*;q=0.8")];
        if !cookies.is_empty() {
            headers.push(("Cookie", &cookies));
        }
        let from = origin(url).to_string();
        if body.is_some() {
            headers.extend([("Content-Type", "application/x-www-form-urlencoded"), ("Origin", &from), ("Referer", url)]);
        }
        let a = host::request(method, url, &headers, body.map(str::as_bytes), TIMEOUT_MS)?;
        for h in a.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("set-cookie")) {
            let Some((k, v)) = h.value.split(';').next().and_then(|p| p.split_once('=')) else { continue };
            let jar = self.0.entry(site.clone()).or_default();
            if v.trim().is_empty() {
                jar.remove(k.trim());
            } else {
                jar.insert(k.trim().into(), v.trim().into());
            }
        }
        if a.status == 429 || a.status >= 500 {
            return Err(Error::Unreachable(format!("MELCloud Home: HTTP {}", a.status)));
        }
        Ok(a)
    }

    /// Follows the pages from `url`: to the code of the app, or to a page that leads nowhere else.
    fn follow(&mut self, url: String) -> Result<End> {
        let mut url = url;
        for _ in 0..HOPS {
            if url.starts_with(BACK) {
                return query(&url, "code").map(End::Code).ok_or_else(|| unexpected("no code"));
            }
            let a = self.send("GET", &url, None)?;
            let next = location(&a).or_else(|| query(&url, "RedirectUri"));
            url = match next {
                Some(to) => join(&url, &to),
                None => {
                    let html = String::from_utf8_lossy(&a.body).into_owned();
                    // Some pages go on by themselves, with a script or a link.
                    match html.find("/connect/authorize/callback?").filter(|_| host_of(&url) != LOGIN_HOST) {
                        Some(at) => join(&url, &unescape(html[at..].split(['"', '\'', ' ', '<']).next().unwrap_or_default())),
                        None => return Ok(End::Page { url, html }),
                    }
                }
            };
        }
        Err(unexpected("too many pages"))
    }
}

fn location(a: &host::Answer) -> Option<String> {
    if !(300..400).contains(&a.status) {
        return None;
    }
    a.headers.iter().find(|h| h.name.eq_ignore_ascii_case("location")).map(|h| h.value.clone()).filter(|l| !l.is_empty())
}

/// Signs in and keeps the access in the account, instead of the password.
pub fn sign_in(email: &str, password: &str) -> Result<()> {
    let verifier = random::<32>()?;
    let mut browser = Browser::default();
    let state = random::<16>()?;
    let challenge = challenge(&verifier);
    let ask = form([
        ("client_id", CLIENT),
        ("redirect_uri", BACK),
        ("response_type", "code"),
        ("scope", SCOPE),
        ("state", &state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ]);
    let a = browser.send("POST", &format!("{AUTH}/connect/par"), Some(&ask))?;
    let asked = a.json().unwrap_or(Value::Null);
    let request = asked["request_uri"].as_str().ok_or_else(|| unexpected(&format!("HTTP {}", a.status)))?;

    let start = format!("{AUTH}/connect/authorize?{}", form([("client_id", CLIENT), ("request_uri", request)]));
    let code = match browser.follow(start)? {
        End::Code(c) => c,
        End::Page { url, html } => {
            let (action, hidden) = login_form(&html).ok_or_else(|| unexpected("no login form"))?;
            let to = join(&url, &action);
            let mut fields: Vec<(&str, &str)> = hidden.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            fields.extend([("username", email), ("password", password)]);
            let a = browser.send("POST", &to, Some(&form(fields)))?;
            // The login page is shown again.
            let next = location(&a).ok_or_else(|| Error::Invalid(WRONG.into()))?;
            match browser.follow(join(&to, &next))? {
                End::Code(c) => c,
                End::Page { url, .. } if host_of(&url) == LOGIN_HOST => return Err(Error::Invalid(WRONG.into())),
                End::Page { url, .. } => return Err(unexpected(url.split('?').next().unwrap_or_default())),
            }
        }
    };

    let trade = form([("grant_type", "authorization_code"), ("client_id", CLIENT), ("code", &code), ("redirect_uri", BACK), ("code_verifier", &verifier)]);
    let a = browser.send("POST", &format!("{AUTH}/connect/token"), Some(&trade))?;
    let v = a.json().unwrap_or(Value::Null);
    if !v["access_token"].is_string() || !v["refresh_token"].is_string() {
        return Err(unexpected(&format!("no access, HTTP {}", a.status)));
    }
    host::account_update(&json!({
        "password": null,
        "client_id": CLIENT,
        "refresh_token": v["refresh_token"],
        "access_token": v["access_token"],
        "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(3600),
    }))
}
