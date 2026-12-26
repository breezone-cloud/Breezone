//! The Digest authentication (MD5) of the CGI interface: the camera gives a challenge with its 401.

use breezone_module_sdk::host::Answer;
use md5::{Digest as _, Md5};
use std::collections::HashMap;
use std::fmt::Write as _;

fn md5_hex(s: &str) -> String {
    Md5::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// The fields of the `WWW-Authenticate: Digest …` of an answer: the one in MD5, the only one spoken
/// here, when several are offered (recent cameras put SHA-256 first).
pub fn challenge(answer: &Answer) -> Option<HashMap<String, String>> {
    answer
        .headers
        .iter()
        .filter(|h| h.name.eq_ignore_ascii_case("www-authenticate"))
        .map(|h| h.value.trim())
        .filter(|v| v.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("digest ")))
        .map(|v| fields(&v[7..]))
        .find(|c| c.get("algorithm").is_none_or(|a| a.eq_ignore_ascii_case("md5")))
}

fn fields(mut rest: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    while let Some((key, after)) = rest.split_once('=') {
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"').unwrap_or((quoted, "")),
            None => after.split_once(',').unwrap_or((after, "")),
        };
        out.insert(key.trim_matches([',', ' ']).to_lowercase(), value.trim().to_string());
        rest = next;
    }
    out
}

/// The `Authorization` of a `GET` of `uri`.
pub fn authorization(user: &str, password: &str, uri: &str, challenge: &HashMap<String, String>, cnonce: &str) -> String {
    let get = |k: &str| challenge.get(k).map(String::as_str).unwrap_or_default();
    let (realm, nonce) = (get("realm"), get("nonce"));
    let ha1 = md5_hex(&format!("{user}:{realm}:{password}"));
    let ha2 = md5_hex(&format!("GET:{uri}"));
    let qop = get("qop").split(',').any(|q| q.trim() == "auth");
    let response = if qop { md5_hex(&format!("{ha1}:{nonce}:00000001:{cnonce}:auth:{ha2}")) } else { md5_hex(&format!("{ha1}:{nonce}:{ha2}")) };
    let mut out = format!(r#"Digest username="{user}", realm="{realm}", nonce="{nonce}", uri="{uri}", response="{response}", algorithm=MD5"#);
    if let Some(o) = challenge.get("opaque") {
        let _ = write!(out, r#", opaque="{o}""#);
    }
    if qop {
        let _ = write!(out, r#", qop=auth, nc=00000001, cnonce="{cnonce}""#);
    }
    out
}

pub fn cnonce() -> String {
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}
