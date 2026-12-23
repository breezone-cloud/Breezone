//! The key of a recent unit, which only Midea's cloud gives: asked once with the account of the
//! user's app (MSmartHome, else NetHome Plus), then kept; the unit is driven on the local network.

use crate::packet::udpid;
use breezone_module_sdk::{host, json, serde_json, Error, Result, Value};
use hmac::{Hmac, KeyInit, Mac};
use md5::Md5;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const TIMEOUT_MS: u32 = 10_000;
/// What the apps sign their requests with (the same for everyone, as in `msmart-ng`).
const SMART_HOME: &str = "https://mp-prod.appsmb.com/mas/v5/app/proxy?alias=";
const SMART_HOME_APP: &str = "1010";
const SMART_HOME_KEY: &str = "ac21b9f9cbfe4ca5a88562ef25e2b768";
const SMART_HOME_HMAC: &[u8] = b"PROD_VnoClJI9aikS8dyy";
const SMART_HOME_IOT: &str = "meicloud";
const NET_HOME: &str = "https://mapp.appsmb.com";
const NET_HOME_APP: &str = "1017";
const NET_HOME_KEY: &str = "3742e9e5842d4ad59c2db887e12449f9";

/// A token shown to the unit, and the key it answers with.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub token: Vec<u8>,
    pub key: [u8; 32],
}

impl Key {
    pub fn parse(token: &str, key: &str) -> Option<Key> {
        Some(Key { token: hex::decode(token).ok().filter(|t| !t.is_empty())?, key: hex::decode(key).ok()?.try_into().ok()? })
    }
}

/// Why a cloud gave nothing.
enum Refusal {
    /// It answered: the account or the unit is not one it knows.
    Said(String),
    Failed(Error),
}

type Asked<T> = std::result::Result<T, Refusal>;

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Failed(e)
    }
}

fn sha(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}

fn md5(text: &str) -> String {
    hex::encode(Md5::digest(text.as_bytes()))
}

fn random() -> Result<String> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|_| Error::Unreachable("no randomness".into()))?;
    Ok(hex::encode(b))
}

/// Year, month, day, hour, minute, second (UTC).
pub fn clock(now: i64) -> [i64; 6] {
    let (days, s) = (now.div_euclid(86_400), now.rem_euclid(86_400));
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    [yoe + era * 400 + i64::from(month <= 2), month, doy - (153 * mp + 2) / 5 + 1, s / 3600, s / 60 % 60, s % 60]
}

fn stamp() -> String {
    let [y, mo, d, h, mi, s] = clock(host::now());
    format!("{y:04}{mo:02}{d:02}{h:02}{mi:02}{s:02}")
}

/// What was asked, if the cloud took it (`ok`: the name of its code, of its result).
fn answer(a: &host::Answer, ok: (&str, &str)) -> Asked<Value> {
    if a.status >= 500 {
        return Err(Error::Unreachable(format!("Midea: its cloud answers {}", a.status)).into());
    }
    let v = a.json()?;
    let code = v[ok.0].as_i64().or_else(|| v[ok.0].as_str()?.parse().ok());
    match code {
        Some(0) => Ok(v[ok.1].clone()),
        Some(c) => Err(Refusal::Said(format!("{} ({c})", v["msg"].as_str().unwrap_or("refused")))),
        None => Err(Error::Invalid("Midea: its cloud answers something else".into()).into()),
    }
}

fn text(v: &Value) -> Asked<String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        _ => Err(Error::Invalid("Midea: its cloud answers something else".into()).into()),
    }
}

/// The two keys the cloud may have for a unit: only one opens it.
fn keys(id: u64, ask: impl Fn(&str) -> Asked<Value>) -> Asked<Vec<Key>> {
    let mut found = vec![];
    let mut refusal = None;
    for little in [true, false] {
        let udpid = udpid(id, little);
        match ask(&udpid) {
            Ok(v) => found.extend(
                v["tokenlist"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|t| t["udpId"].as_str().is_some_and(|u| u.eq_ignore_ascii_case(&udpid)))
                    .filter_map(|t| Key::parse(t["token"].as_str()?, t["key"].as_str()?)),
            ),
            Err(Refusal::Said(why)) => refusal = Some(Refusal::Said(why)),
            Err(e) => return Err(e),
        }
    }
    match refusal {
        Some(e) if found.is_empty() => Err(e),
        _ if found.is_empty() => Err(Refusal::Said("no key for this unit".into())),
        _ => Ok(found),
    }
}

fn smart_home(email: &str, password: &str, id: u64) -> Asked<Vec<Key>> {
    let device = random()?;
    let post = |alias: &str, body: &Value, access: &str| -> Asked<Value> {
        let (body, random) = (body.to_string(), random()?);
        let mut mac = <Hmac<Sha256>>::new_from_slice(SMART_HOME_HMAC).map_err(|_| Error::Invalid("Midea: key".into()))?;
        mac.update(format!("{SMART_HOME_IOT}{body}{random}").as_bytes());
        let sign = hex::encode(mac.finalize().into_bytes());
        let headers = [("Content-Type", "application/json"), ("secretVersion", "1"), ("sign", &sign), ("random", &random), ("accessToken", access)];
        answer(&host::request("POST", &format!("{SMART_HOME}{alias}"), &headers, Some(body.as_bytes()), TIMEOUT_MS)?, ("code", "data"))
    };
    let common = |more: Value| -> Result<Value> {
        let mut v = json!({"appId": SMART_HOME_APP, "src": SMART_HOME_APP, "format": 2, "clientType": 1, "language": "en_US",
            "deviceId": &device[..16], "stamp": stamp(), "reqId": random()?});
        if let (Some(v), Value::Object(more)) = (v.as_object_mut(), more) {
            v.extend(more);
        }
        Ok(v)
    };
    let login = text(&post("/v1/user/login/id/get", &common(json!({"loginAccount": email}))?, "")?["loginId"])?;
    let session = post(
        "/mj/user/login",
        &json!({
            "data": {"platform": 2, "deviceId": &device[..16]},
            "iotData": {
                "appId": SMART_HOME_APP, "src": SMART_HOME_APP, "clientType": 1, "loginAccount": email,
                "iampwd": sha(&format!("{login}{}{SMART_HOME_KEY}", md5(&md5(password)))),
                "password": sha(&format!("{login}{}{SMART_HOME_KEY}", sha(password))),
                "pushToken": format!("{}{}", random()?, random()?), "stamp": stamp(), "reqId": random()?,
            },
        }),
        "",
    )?;
    let access = text(&session["mdata"]["accessToken"])?;
    // This cloud also wants the number of the unit.
    keys(id, |udpid| post("/v1/iot/secure/getToken", &common(json!({"udpid": udpid, "applianceCodes": id.to_string()}))?, &access))
}

/// `application/x-www-form-urlencoded`.
fn form(fields: &BTreeMap<&str, String>) -> String {
    let encode = |s: &str| {
        s.bytes().fold(String::new(), |mut out, b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                out.push(char::from(b));
            } else {
                out.push('%');
                out.push_str(&hex::encode_upper([b]));
            }
            out
        })
    };
    fields.iter().map(|(k, v)| format!("{k}={}", encode(v))).collect::<Vec<_>>().join("&")
}

/// The signature of a request: its path, its fields in order, and the key of the app.
fn net_home_sign(path: &str, fields: &BTreeMap<&str, String>) -> String {
    let query = fields.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&");
    sha(&format!("{path}{query}{NET_HOME_KEY}"))
}

fn net_home(email: &str, password: &str, id: u64) -> Asked<Vec<Key>> {
    let device = random()?;
    let post = |path: &str, more: &[(&'static str, &str)], session: &str| -> Asked<Value> {
        let mut fields: BTreeMap<&str, String> = BTreeMap::from([
            ("appId", NET_HOME_APP.to_string()),
            ("src", NET_HOME_APP.to_string()),
            ("format", "2".to_string()),
            ("clientType", "1".to_string()),
            ("language", "en_US".to_string()),
            ("deviceId", device[..16].to_string()),
            ("stamp", stamp()),
            ("sessionId", session.to_string()),
        ]);
        fields.extend(more.iter().map(|(k, v)| (*k, v.to_string())));
        let sign = net_home_sign(path, &fields);
        fields.insert("sign", sign);
        let headers = [("Content-Type", "application/x-www-form-urlencoded")];
        answer(&host::request("POST", &format!("{NET_HOME}{path}"), &headers, Some(form(&fields).as_bytes()), TIMEOUT_MS)?, ("errorCode", "result"))
    };
    let login = text(&post("/v1/user/login/id/get", &[("loginAccount", email)], "")?["loginId"])?;
    let secret = sha(&format!("{login}{}{NET_HOME_KEY}", sha(password)));
    let session = text(&post("/v1/user/login", &[("loginAccount", email), ("password", &secret)], "")?["sessionId"])?;
    let id_ = id.to_string();
    keys(id, |udpid| post("/v1/iot/secure/getToken", &[("udpid", udpid), ("applianceCodes", &id_)], &session))
}

/// The keys a unit may take, from the account of the user.
pub fn fetch(email: &str, password: &str, id: u64) -> Result<Vec<Key>> {
    let first = match smart_home(email, password, id) {
        Ok(k) => return Ok(k),
        Err(e) => e,
    };
    match (first, net_home(email, password, id)) {
        (_, Ok(k)) => Ok(k),
        (Refusal::Said(a), Err(Refusal::Said(b))) => {
            host::log("warn", &format!("Midea: no key: MSmartHome says « {a} », NetHome Plus « {b} »"));
            Err(Error::Invalid(crate::REFUSED.into()))
        }
        (Refusal::Failed(e), Err(_)) | (_, Err(Refusal::Failed(e))) => Err(match e {
            Error::Unreachable(_) => e,
            e => Error::Unreachable(format!("Midea: its cloud gave no key ({e:?})")),
        }),
    }
}

/// Kept in the store of the source.
pub fn kept(id: u64) -> Option<Key> {
    let v: Value = serde_json::from_slice(&host::store_get("key")?).ok()?;
    (v["id"].as_u64() == Some(id)).then(|| Key::parse(v["token"].as_str()?, v["key"].as_str()?))?
}

pub fn keep(id: u64, k: &Key) {
    host::store_set("key", Some(json!({"id": id, "token": hex::encode(&k.token), "key": hex::encode(k.key)}).to_string().as_bytes()));
}
