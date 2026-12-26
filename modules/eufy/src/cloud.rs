//! The servers of the eufy Security application:
//!
//!   GET  extend.eufylife.com/domain/{country}     → the server of the country
//!   POST /v2/passport/login_sec                   → the access; a code by e-mail the first time
//!   POST /v1/app/trust_device/add                 → no code from then on
//!   POST /v2/house/station_list, device_list      → the bases and the devices, with their settings
//!   POST /v1/apppush/register_push_token          → where the events are sent
//!   POST /v2/app/cipher/get_ciphers               → the keys to speak with a base
//!
//! The answers of `v2` come encrypted. An account has one session at a time: another sign-in
//! (the application's) ends this one.

use crate::crypt;
use breezone_module_sdk::{host, json, serde_json, Error, Result, Value};
use cloud_account::{encode, need, text, Maker};
use md5::{Digest, Md5};

pub const EUFY: Maker = Maker { kind: "eufy", name: "Eufy" };
const COUNTRIES: &str = "https://extend.eufylife.com/domain/";
const PICTURE_MS: u32 = 15_000;

const WANTS_CODE: i64 = 26_052;
const WRONG_CODE: [i64; 4] = [26_050, 26_051, 26_053, 26_054];
const WANTS_CAPTCHA: [i64; 2] = [100_032, 100_033];
const LOCKED: [i64; 3] = [100_028, 10_019, 100_056];

fn invalid(text: &str) -> Error {
    Error::Invalid(text.into())
}

fn post(account: &Value, path: &str, token: Option<&str>, body: &Value) -> Result<(u16, Value)> {
    let country = text(account, "country").unwrap_or_else(|| "FR".into()).to_uppercase();
    let (id, sn) = (need(account, "openudid")?, need(account, "sn")?);
    let mut headers = vec![
        ("Content-Type", "application/json"),
        ("App_version", "v4.6.0_1630"),
        ("Os_type", "android"),
        ("Os_version", "31"),
        ("Phone_model", "Breezone"),
        ("Model_type", "PHONE"),
        ("Net_type", "wifi"),
        ("Language", "en"),
        ("Country", &country),
        ("Openudid", &id),
        ("Sn", &sn),
    ];
    headers.extend(token.map(|t| ("X-Auth-Token", t)));
    let user = text(account, "user_id").filter(|_| token.is_some()).map(|u| crypt::hex(&Md5::digest(u)));
    headers.extend(user.as_deref().map(|u| ("gtoken", u)));
    let a = EUFY.send("POST", &format!("https://{}/{path}", need(account, "server")?), &headers, Some(&body.to_string()))?;
    Ok((a.status, a.json().unwrap_or(Value::Null)))
}

fn transaction() -> String {
    format!("{}000", host::now())
}

/// Who this Breezone is to Eufy: made once, kept with the account.
fn identity(account: &Value) -> Result<Value> {
    let mut a = account.clone();
    if text(&a, "key").is_none() || text(&a, "openudid").is_none() {
        a["key"] = json!(crypt::hex(&crypt::new_key()?.to_bytes()));
        a["openudid"] = json!(crypt::hex(&crypt::random::<8>()?));
        a["sn"] = json!(crypt::hex(&crypt::random::<6>()?));
    }
    let country = text(&a, "country").unwrap_or_else(|| "FR".into()).to_uppercase();
    if a["server_of"].as_str() != Some(&country) || text(&a, "server").is_none() {
        let v = EUFY.send("GET", &format!("{COUNTRIES}{}", encode(&country)), &[], None)?.json().unwrap_or(Value::Null);
        // The address comes from Eufy: only one of Eufy's.
        let server = text(&v["data"], "domain").filter(|d| d.ends_with(".eufylife.com") && !d.contains('/'));
        a["server"] = json!(server.ok_or_else(|| Error::Invalid(format!("Eufy: « {country} » is not the code of a country (FR, BE…)")))?);
        a["server_of"] = json!(country);
    }
    let kept: serde_json::Map<String, Value> = ["key", "openudid", "sn", "server", "server_of"].iter().map(|k| (k.to_string(), a[*k].clone())).collect();
    host::account_update(&Value::Object(kept))?;
    Ok(a)
}

fn key_of(account: &Value) -> Result<p256::SecretKey> {
    crypt::unhex(&need(account, "key")?).and_then(|k| p256::SecretKey::from_slice(&k).ok()).ok_or_else(|| EUFY.unexpected())
}

/// `asked`: someone is there to type a code; else nothing is asked by e-mail.
fn sign_in(account: &Value, asked: bool) -> Result<Value> {
    if !asked && account["stopped"] == true {
        return Err(EUFY.lost());
    }
    let (email, password) = (need(account, "email")?, need(account, "password")?);
    let account = identity(account)?;
    let key = key_of(&account)?;
    let secret = crypt::shared(&key, crypt::SERVER_KEY).ok_or_else(|| EUFY.unexpected())?;
    let code = text(&account, "code").filter(|_| asked);
    let mut body = json!({
        "ab": text(&account, "country").unwrap_or_else(|| "FR".into()).to_uppercase(),
        "client_secret_info": {"public_key": crypt::public(&key)},
        "enc": 0,
        "email": email,
        "password": crypt::seal(&secret, &password),
        "time_zone": 0,
        "transaction": transaction(),
    });
    if let Some(c) = &code {
        body["verify_code"] = json!(c);
    }
    let (_, v) = post(&account, "v2/passport/login_sec", None, &body)?;
    let (said, data) = (v["code"].as_i64().unwrap_or(-1), &v["data"]);
    let stop = |e: Error| {
        // Asked again by itself, Eufy would lock the account or send a code each time.
        let _ = host::account_update(&json!({"stopped": true}));
        Err(e)
    };
    match said {
        0 => {}
        WANTS_CODE if asked => {
            let sent = post(&account, "v1/sms/send/verify_code", text(data, "auth_token").as_deref(), &json!({"message_type": 2, "transaction": transaction()}))?;
            if sent.1["code"].as_i64() != Some(0) {
                return Err(EUFY.unexpected());
            }
            return Err(invalid("Eufy has just sent a code by e-mail: type it in « Code » and connect again"));
        }
        WANTS_CODE => return stop(EUFY.lost()),
        s if WRONG_CODE.contains(&s) => return Err(invalid("Eufy refuses the code: empty « Code » and connect again to receive another")),
        s if WANTS_CAPTCHA.contains(&s) => {
            return stop(invalid("Eufy asks to solve a picture: sign in once in the eufy Security application on this network, then try again later"))
        }
        s if LOCKED.contains(&s) => return stop(invalid("Eufy locked this account for a while: try again tomorrow")),
        -1 => return Err(EUFY.unexpected()),
        _ => return stop(EUFY.refused()),
    }
    let token = text(data, "auth_token").ok_or_else(|| EUFY.unexpected())?;
    let kept = json!({
        "access_token": token,
        "expires_at": data["token_expires_at"].as_i64().unwrap_or(0),
        "user_id": data["user_id"],
        "server_key": text(&data["server_secret_info"], "public_key").unwrap_or_else(|| crypt::SERVER_KEY.into()),
        "stopped": false,
    });
    if let Some(c) = code {
        let mut signed = account;
        signed["user_id"] = data["user_id"].clone();
        // Refused, the next sign-in only asks for a code again.
        let _ = post(&signed, "v1/app/trust_device/add", Some(&token), &json!({"verify_code": c, "transaction": transaction()}));
        host::account_update(&json!({"code": null}))?;
    }
    Ok(kept)
}

/// The account typed again: signed in with what it says now.
pub fn connect() -> Result<()> {
    let account = host::account(EUFY.kind)?;
    host::account_update(&sign_in(&account, true)?)
}

/// What the servers answer: `data`, in clear.
pub fn call(path: &str, body: &Value) -> Result<Value> {
    for again in [false, true] {
        let token = EUFY.token(|a| sign_in(a, false))?;
        let account = host::account(EUFY.kind)?;
        let (status, v) = post(&account, path, Some(&token), body)?;
        let code = v["code"].as_i64();
        if status == 401 || code == Some(401) {
            if !again {
                EUFY.expire()?;
            }
            continue;
        }
        if status >= 300 || code != Some(0) {
            return Err(match v["msg"].as_str().filter(|m| !m.is_empty()) {
                Some(m) => Error::Unreachable(format!("Eufy: {m}")),
                None => EUFY.unexpected(),
            });
        }
        let Some(sealed) = v["data"].as_str() else { return Ok(v["data"].clone()) };
        let key = crypt::shared(&key_of(&account)?, &need(&account, "server_key")?).ok_or_else(|| EUFY.unexpected())?;
        return crypt::open(&key, sealed).and_then(|p| serde_json::from_slice(&p).ok()).ok_or_else(|| EUFY.unexpected());
    }
    Err(EUFY.lost())
}

pub fn list(what: &str) -> Result<Vec<Value>> {
    let v = call(&format!("v2/house/{what}"), &json!({"device_sn": "", "num": 1000, "orderby": "", "page": 0, "station_sn": "", "time_zone": 0, "transaction": transaction()}))?;
    Ok(v.as_array().cloned().unwrap_or_default())
}

pub fn notify(token: &str) -> Result<()> {
    call("v1/apppush/register_push_token", &json!({"is_notification_enable": true, "token": token, "transaction": transaction()})).map(|_| ())
}

/// The private keys a base may have used (PEM).
pub fn cipher(id: u16, admin: &str) -> Result<Option<String>> {
    let v = call("v2/app/cipher/get_ciphers", &json!({"cipher_ids": [id], "user_id": admin, "transaction": transaction()}))?;
    Ok(v.as_array().and_then(|all| text(all.iter().find(|c| c["cipher_id"].as_u64() == Some(id.into()))?, "private_key")))
}

pub fn picture(url: &str) -> Result<Vec<u8>> {
    let a = host::request("GET", url, &[], None, PICTURE_MS)?;
    if a.status >= 300 || a.body.is_empty() {
        return Err(Error::Unreachable(format!("Eufy: HTTP {}", a.status)));
    }
    Ok(a.body)
}
