//! The SOAP of ONVIF: its envelope with the proof of the password (WS-Security UsernameToken, the
//! password hashed with a number and the time), and the Digest of HTTP some cameras want instead.

use base64::prelude::{Engine, BASE64_STANDARD};
use breezone_module_sdk::host::Answer;
use md5::{Digest as _, Md5};
use sha1::Sha1;
use std::collections::HashMap;
use std::fmt::Write as _;

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// "2026-12-22T18:00:00Z" from Unix seconds.
pub fn iso(at: i64) -> String {
    let (days, s) = (at.div_euclid(86_400), at.rem_euclid(86_400));
    // Days to a civil date (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

/// Unix seconds of a civil date and time.
pub fn unix(y: i64, m: i64, d: i64, h: i64, min: i64, s: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468) * 86_400 + h * 3600 + min * 60 + s
}

/// base64(SHA1(nonce + created + password)).
pub fn proof(nonce: &[u8], created: &str, password: &str) -> String {
    let mut h = Sha1::new();
    h.update(nonce);
    h.update(created.as_bytes());
    h.update(password.as_bytes());
    BASE64_STANDARD.encode(h.finalize())
}

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    // Without randomness the camera refuses a nonce seen twice: nothing worse.
    let _ = getrandom::fill(&mut b);
    b
}

/// An envelope: `to` and `action` for the calls of a subscription, which are addressed to it.
pub fn envelope(body: &str, account: Option<(&str, &str)>, at: i64, addressed: Option<(&str, &str)>) -> String {
    let security = account
        .map(|(user, password)| {
            let (nonce, created) = (random::<16>(), iso(at));
            format!(
                r#"<w:Security s:mustUnderstand="1" xmlns:w="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd" xmlns:u="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd"><w:UsernameToken><w:Username>{}</w:Username><w:Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">{}</w:Password><w:Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">{}</w:Nonce><u:Created>{created}</u:Created></w:UsernameToken></w:Security>"#,
                escape(user),
                proof(&nonce, &created, password),
                BASE64_STANDARD.encode(nonce),
            )
        })
        .unwrap_or_default();
    let addressing = addressed
        .map(|(to, action)| {
            let id: String = random::<16>().iter().map(|b| format!("{b:02x}")).collect();
            format!(
                r#"<a:Action s:mustUnderstand="1">{action}</a:Action><a:MessageID>urn:uuid:{}-{}-{}-{}-{}</a:MessageID><a:ReplyTo><a:Address>http://www.w3.org/2005/08/addressing/anonymous</a:Address></a:ReplyTo><a:To s:mustUnderstand="1">{}</a:To>"#,
                &id[..8],
                &id[8..12],
                &id[12..16],
                &id[16..20],
                &id[20..],
                escape(to)
            )
        })
        .unwrap_or_default();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" xmlns:a="http://www.w3.org/2005/08/addressing"><s:Header>{addressing}{security}</s:Header><s:Body>{body}</s:Body></s:Envelope>"#
    )
}

fn md5_hex(s: &str) -> String {
    Md5::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// The fields of the `WWW-Authenticate: Digest …` of an answer: the one in MD5, the only one spoken
/// here, when several are offered (recent cameras put SHA-256 first).
fn challenge(answer: &Answer) -> Option<HashMap<String, String>> {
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

/// The `Authorization` a refused request (401) asks for: Digest, else Basic when it wants it.
pub fn authorization(answer: &Answer, method: &str, uri: &str, user: &str, password: &str) -> Option<String> {
    let Some(c) = challenge(answer) else {
        let basic = answer.headers.iter().any(|h| h.name.eq_ignore_ascii_case("www-authenticate") && h.value.trim().to_lowercase().starts_with("basic"));
        return basic.then(|| format!("Basic {}", BASE64_STANDARD.encode(format!("{user}:{password}"))));
    };
    let get = |k: &str| c.get(k).map(String::as_str).unwrap_or_default();
    let (realm, nonce) = (get("realm"), get("nonce"));
    let cnonce: String = random::<8>().iter().map(|b| format!("{b:02x}")).collect();
    let ha1 = md5_hex(&format!("{user}:{realm}:{password}"));
    let ha2 = md5_hex(&format!("{method}:{uri}"));
    let qop = get("qop").split(',').any(|q| q.trim() == "auth");
    let response = if qop { md5_hex(&format!("{ha1}:{nonce}:00000001:{cnonce}:auth:{ha2}")) } else { md5_hex(&format!("{ha1}:{nonce}:{ha2}")) };
    let mut out = format!(r#"Digest username="{user}", realm="{realm}", nonce="{nonce}", uri="{uri}", response="{response}", algorithm=MD5"#);
    if let Some(o) = c.get("opaque") {
        let _ = write!(out, r#", opaque="{o}""#);
    }
    if qop {
        let _ = write!(out, r#", qop=auth, nc=00000001, cnonce="{cnonce}""#);
    }
    Some(out)
}
