//! The sign-in of the Vaillant group, as its applications do it: the pages of the brand and of the
//! country, a proof of work, a code in the last redirection, then the tokens.

use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use breezone_module_sdk::{host, json, Error, Result, Value};
use cloud_account::{code_of, form, header, need, text, Browser, REFUSED_S};
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256, Sha384, Sha512};

const IDENTITY: &str = "https://identity.vaillant-group.com";
const CLIENT: &str = "myvaillant";
const REDIRECT: &str = "enduservaillant.page.link://login";
/// The server stops a call that computes for ten seconds.
const COMPUTE_S: i64 = 7;
const COUNTRIES: [(&str, &str); 24] = [
    ("belgique", "belgium"),
    ("belgica", "belgium"),
    ("suisse", "switzerland"),
    ("suiza", "switzerland"),
    ("espagne", "spain"),
    ("espana", "spain"),
    ("españa", "spain"),
    ("allemagne", "germany"),
    ("alemania", "germany"),
    ("italie", "italy"),
    ("italia", "italy"),
    ("autriche", "austria"),
    ("pays-bas", "netherlands"),
    ("paisesbajos", "netherlands"),
    ("royaume-uni", "unitedkingdom"),
    ("reinounido", "unitedkingdom"),
    ("grandebretagne", "unitedkingdom"),
    ("pologne", "poland"),
    ("tchequie", "czechrepublic"),
    ("czechia", "czechrepublic"),
    ("roumanie", "romania"),
    ("grece", "greece"),
    ("irlande", "ireland"),
    ("francia", "france"),
];

/// The realms an account of this country may be in: Vaillant, then its sister brands.
fn realms(country: &str) -> Vec<String> {
    let typed: String = country.to_lowercase().chars().filter(|c| !c.is_whitespace()).map(|c| if matches!(c, 'é' | 'è') { 'e' } else { c }).collect();
    let typed = if typed.is_empty() { "france".to_string() } else { typed };
    let country = COUNTRIES.iter().find(|(k, _)| *k == typed).map_or(typed.as_str(), |(_, c)| c);
    let sister = match country {
        "belgium" => Some("bulex-b2c".to_string()),
        "unitedkingdom" => Some("glow-worm-b2c".into()),
        "austria" | "czechrepublic" | "finland" | "france" | "greece" | "hungary" | "italy" | "lithuania" | "luxembourg" | "poland" | "portugal" | "romania" | "slovakia"
        | "spain" => Some(format!("sdbg-{country}-b2c")),
        _ => None,
    };
    std::iter::once(format!("vaillant-{country}-b2c")).chain(sister).collect()
}

fn derive<M: Mac + KeyInit + Clone>(password: &[u8], salt: &[u8], cost: u32) -> Vec<u8> {
    let Ok(keyed) = <M as KeyInit>::new_from_slice(password) else { return vec![] };
    let mut first = keyed.clone();
    first.update(salt);
    first.update(&1u32.to_be_bytes());
    let mut u = first.finalize().into_bytes();
    let mut out = u.to_vec();
    for _ in 1..cost {
        let mut m = keyed.clone();
        m.update(&u);
        u = m.finalize().into_bytes();
        out.iter_mut().zip(u.iter()).for_each(|(o, b)| *o ^= b);
    }
    out
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len() / 2).filter_map(|i| u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()).collect()
}

/// The proof of work the page asks for (ALTCHA): the counter whose derivation starts as told.
pub fn solve(challenge: &Value, until: i64) -> Result<String> {
    let p = &challenge["parameters"];
    let read = |k: &str| hex(p[k].as_str().unwrap_or_default());
    let (nonce, salt, prefix) = (read("nonce"), read("salt"), read("keyPrefix"));
    let cost = p["cost"].as_u64().and_then(|c| u32::try_from(c).ok()).unwrap_or(1).max(1);
    let length = p["keyLength"].as_u64().map_or(32, |l| l as usize);
    let algorithm = p["algorithm"].as_str().unwrap_or_default();
    for counter in 0u32.. {
        let password = [nonce.as_slice(), &counter.to_be_bytes()].concat();
        let mut key = match algorithm {
            "PBKDF2/SHA-512" => derive::<Hmac<Sha512>>(&password, &salt, cost),
            "PBKDF2/SHA-384" => derive::<Hmac<Sha384>>(&password, &salt, cost),
            _ => derive::<Hmac<Sha256>>(&password, &salt, cost),
        };
        key.truncate(length);
        if key.starts_with(&prefix) {
            let derived: String = key.iter().map(|b| format!("{b:02x}")).collect();
            let solution = json!({"counter": counter, "derivedKey": derived, "time": 0});
            let signed = json!({"parameters": p, "signature": challenge["signature"]});
            return Ok(STANDARD.encode(json!({"challenge": signed, "solution": solution}).to_string()));
        }
        if host::now() > until {
            break;
        }
    }
    Err(Error::Unreachable("Vaillant: the sign-in took too long, send again".into()))
}

fn tokens(realm: &str, fields: &[(&str, &str)]) -> Result<Option<Value>> {
    let url = format!("{IDENTITY}/auth/realms/{realm}/protocol/openid-connect/token");
    let a = crate::VAILLANT.send("POST", &url, &[("Content-Type", "application/x-www-form-urlencoded")], Some(&form(fields)))?;
    let v = a.json().unwrap_or(Value::Null);
    let Some(access) = text(&v, "access_token").filter(|_| a.status < 300) else { return Ok(None) };
    let ends = host::now() + v["expires_in"].as_i64().unwrap_or(300);
    Ok(Some(json!({"access_token": access, "expires_at": ends, "refresh_token": v["refresh_token"], "realm": realm})))
}

/// Signs in on one realm. None: it does not know this account.
fn sign_in(realm: &str, email: &str, password: &str, until: i64) -> Result<Option<Value>> {
    let mut random = [0u8; 48];
    getrandom::fill(&mut random).map_err(|e| Error::Unreachable(e.to_string()))?;
    let verifier = URL_SAFE_NO_PAD.encode(random);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let browser = Browser::new("okhttp/4.9.2");
    let query = [
        ("response_type", "code"),
        ("client_id", CLIENT),
        ("code", "code_challenge"),
        ("redirect_uri", REDIRECT),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
    ];
    let page = browser.page("GET", &format!("{IDENTITY}/auth/realms/{realm}/protocol/openid-connect/auth?{}", form(&query)), &[], None)?;
    if page.status >= 400 {
        return Ok(None);
    }
    let html = String::from_utf8_lossy(&page.body).into_owned();
    let form_at = html.find(&format!("{IDENTITY}/auth/realms/{realm}/login-actions/authenticate?"));
    let action = form_at.and_then(|i| html[i..].split('"').next()).ok_or_else(|| crate::VAILLANT.unexpected())?.replace("&amp;", "&");
    let asked = browser.page("GET", &format!("{IDENTITY}/api/altcha/challenge"), &[], None)?;
    let proof = match asked.json() {
        Ok(v) if asked.status == 200 && v["parameters"].is_object() => solve(&v, until)?,
        _ => String::new(),
    };
    let mut fields = vec![("username", email), ("password", password), ("credentialId", "")];
    if !proof.is_empty() {
        fields.push(("altcha", &proof));
    }
    let a = browser.page("POST", &action, &[("Content-Type", "application/x-www-form-urlencoded")], Some(&form(&fields)))?;
    let Some(code) = header(&a, "location").filter(|l| l.contains("code=")).and_then(code_of) else { return Ok(None) };
    let fields = [("grant_type", "authorization_code"), ("client_id", CLIENT), ("code", &code), ("code_verifier", &verifier), ("redirect_uri", REDIRECT)];
    tokens(realm, &fields)
}

pub fn login(account: &Value) -> Result<Value> {
    if let (Some(realm), Some(refresh)) = (text(account, "realm"), text(account, "refresh_token")) {
        if let Some(kept) = tokens(&realm, &[("grant_type", "refresh_token"), ("client_id", CLIENT), ("refresh_token", &refresh)])? {
            return Ok(kept);
        }
    }
    crate::VAILLANT.held(account)?;
    let (email, password) = (need(account, "email")?, need(account, "password")?);
    let mut all = realms(account["country"].as_str().unwrap_or_default());
    // The one that knew the account, or the one that was not tried yet, first.
    let first = text(account, "realm").or_else(|| text(account, "next"));
    all.sort_by_key(|r| Some(r) != first.as_ref());
    let until = host::now() + COMPUTE_S;
    for realm in all {
        host::account_update(&json!({"next": realm}))?;
        if let Some(kept) = sign_in(&realm, &email, &password, until)? {
            return Ok(kept);
        }
    }
    host::account_update(&json!({"next": null}))?;
    let refused = Error::Invalid("Vaillant refuses the e-mail or the password, or the account is of another country".into());
    Err(crate::VAILLANT.hold(refused, REFUSED_S))
}
