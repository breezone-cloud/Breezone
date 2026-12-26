//! The sign-in pages of a site, as a browser goes through them: its cookies and redirections.

use breezone_module_sdk::{host, json, Error, Result, Value};
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 30_000;
const HOPS: usize = 15;

struct Cookie {
    /// The host it goes to; with a dot in front, those under it too.
    of: String,
    name: String,
    value: String,
}

pub struct Browser {
    cookies: RefCell<Vec<Cookie>>,
    agent: String,
}

/// A header of an answer.
pub fn header<'a>(a: &'a host::Answer, name: &str) -> Option<&'a str> {
    a.headers.iter().find(|h| h.name.eq_ignore_ascii_case(name)).map(|h| h.value.as_str())
}

/// The host of an address, without its port.
fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or_default().split(':').next().unwrap_or_default()
}

/// Where a redirection leads, from the address that gave it.
fn joined(from: &str, to: &str) -> String {
    let scheme = from.split_once("://").map_or("https", |(s, _)| s);
    if to.contains("://") && !to.starts_with(['/', '?']) {
        return to.to_string();
    }
    if let Some(rest) = to.strip_prefix("//") {
        return format!("{scheme}://{rest}");
    }
    let site = from.split_once("://").map_or(from, |(_, r)| r).split(['/', '?', '#']).next().unwrap_or_default();
    if to.starts_with('/') {
        return format!("{scheme}://{site}{to}");
    }
    let base = from.split(['?', '#']).next().unwrap_or_default();
    match (to.starts_with('?'), base.rfind('/').filter(|i| *i > scheme.len() + 2)) {
        (true, _) => format!("{base}{to}"),
        (false, Some(i)) => format!("{}/{to}", &base[..i]),
        (false, None) => format!("{base}/{to}"),
    }
}

impl Browser {
    pub fn new(agent: &str) -> Self {
        Browser { cookies: RefCell::default(), agent: agent.into() }
    }

    /// Its cookies, to keep; [`Browser::with`] takes them back.
    pub fn kept(&self) -> String {
        Value::from(self.cookies.borrow().iter().map(|c| json!([c.of, c.name, c.value])).collect::<Vec<_>>()).to_string()
    }

    pub fn with(agent: &str, kept: &str) -> Self {
        let all: Vec<[String; 3]> = breezone_module_sdk::serde_json::from_str(kept).unwrap_or_default();
        Browser { cookies: RefCell::new(all.into_iter().map(|[of, name, value]| Cookie { of, name, value }).collect()), agent: agent.into() }
    }

    pub fn set(&self, of: &str, name: &str, value: &str) {
        let mut all = self.cookies.borrow_mut();
        all.retain(|c| c.of != of || c.name != name);
        if !value.is_empty() {
            all.push(Cookie { of: of.into(), name: name.into(), value: value.into() });
        }
    }

    pub fn cookie(&self, name: &str) -> Option<String> {
        self.cookies.borrow().iter().rev().find(|c| c.name == name).map(|c| c.value.clone())
    }

    /// One request; a redirection is given as it is.
    pub fn page(&self, method: &str, url: &str, headers: &[(&str, &str)], body: Option<&str>) -> Result<host::Answer> {
        let site = host_of(url).to_lowercase();
        let goes = |of: &str| of.strip_prefix('.').map_or(of == site, |d| site == d || site.ends_with(of));
        let cookies = self.cookies.borrow().iter().filter(|c| goes(&c.of)).map(|c| format!("{}={}", c.name, c.value)).collect::<Vec<_>>().join("; ");
        let mut all = vec![("User-Agent", self.agent.as_str())];
        if !cookies.is_empty() {
            all.push(("Cookie", &cookies));
        }
        all.extend_from_slice(headers);
        let a = host::request(method, url, &all, body.map(str::as_bytes), TIMEOUT_MS)?;
        for h in a.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("set-cookie")) {
            let mut parts = h.value.split(';');
            let Some((name, value)) = parts.next().and_then(|c| c.split_once('=')) else { continue };
            let (mut of, mut value) = (site.clone(), value.trim());
            for (k, v) in parts.filter_map(|p| p.trim().split_once('=')) {
                let v = v.trim();
                if k.eq_ignore_ascii_case("max-age") && v.parse::<i64>().is_ok_and(|s| s <= 0) {
                    value = "";
                }
                let domain = v.trim_start_matches('.').to_lowercase();
                // A site may only write cookies of its own.
                if k.eq_ignore_ascii_case("domain") && domain.contains('.') && (site == domain || site.ends_with(&format!(".{domain}"))) {
                    of = format!(".{domain}");
                }
            }
            self.set(&of, name.trim(), value);
        }
        if a.status >= 500 || a.status == 429 {
            return Err(Error::Unreachable(format!("{site}: HTTP {}", a.status)));
        }
        Ok(a)
    }

    /// A request and its redirections, up to one `stop` recognises (its address is given, not
    /// opened) or to the page reached.
    pub fn follow(&self, method: &str, url: &str, headers: &[(&str, &str)], body: Option<&str>, stop: impl Fn(&str) -> bool) -> Result<(String, host::Answer)> {
        let mut url = url.to_string();
        let mut a = self.page(method, &url, headers, body)?;
        for _ in 0..HOPS {
            let Some(to) = header(&a, "location").filter(|_| (300..400).contains(&a.status)) else { return Ok((url, a)) };
            url = joined(&url, to);
            if stop(&url) {
                return Ok((url, a));
            }
            a = self.page("GET", &url, &[], None)?;
        }
        Err(Error::Unreachable(format!("{}: too many redirections", host_of(&url))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    fn answer(status: u16, headers: &[(&str, &str)]) -> host::Answer {
        host::Answer { status, headers: headers.iter().map(|(n, v)| breezone_module_sdk::Header { name: (*n).into(), value: (*v).into() }).collect(), body: vec![] }
    }

    #[test]
    fn redirections_and_cookies() {
        assert_eq!(joined("https://a.org/x/y?q=1", "z"), "https://a.org/x/z");
        assert_eq!(joined("https://a.org", "z"), "https://a.org/z");
        assert_eq!(joined("https://a.org/x/y?q=1", "/z?r=https://b.org"), "https://a.org/z?r=https://b.org");
        assert_eq!(joined("https://a.org/x", "app://done?code=1"), "app://done?code=1");
        testing::reset();
        testing::respond("GET", "id.site.org/one", |_, _| {
            answer(
                302,
                &[
                    ("Set-Cookie", "a=1; Path=/; Domain=site.org"),
                    ("set-cookie", "b=2; HttpOnly"),
                    ("set-cookie", "c=3; Domain=other.org"),
                    ("Location", "https://www.site.org/two"),
                ],
            )
        });
        testing::respond("GET", "www.site.org/two", |headers, _| {
            assert!(headers.contains(&("Cookie", "a=1")), "{headers:?}");
            answer(302, &[("Set-Cookie", "a=; Max-Age=0; Domain=site.org"), ("Location", "app://done?code=7")])
        });
        let b = Browser::new("test");
        let (at, _) = b.follow("GET", "https://id.site.org/one", &[], None, |u| u.starts_with("app://")).unwrap();
        assert_eq!(at, "app://done?code=7");
        assert_eq!((b.cookie("a"), b.cookie("b")), (None, Some("2".into())));
        assert_eq!(Browser::with("test", &b.kept()).cookie("b").as_deref(), Some("2"));
    }
}
