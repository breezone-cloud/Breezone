//! The requests to tado°: signing in, and counting what is left of the day.

use breezone_module_sdk::{host, json, Error, Result, Value};

/// The client id tado° gives to third parties
/// (support.tado.com, « How do I authenticate to access the REST API? »).
const CLIENT: &str = "1bb50063-6b0c-4d11-bd99-387f4a91cc46";
const LOGIN: &str = "https://login.tado.com/oauth2";
pub const MY: &str = "https://my.tado.com/api/v2";
pub const HOPS: &str = "https://hops.tado.com";
const TIMEOUT_MS: u32 = 15_000;

pub const REFUSED: &str = "tado° refuses this account: link it again in Settings › Accounts and services";
pub const SPENT: &str = "tado°: the requests of the day are used up (100 without a subscription): try again later";

/// The requests tado° takes in a day, and what is left of them.
#[derive(Default, Debug, PartialEq)]
pub struct Quota {
    pub day: Option<i64>,
    pub left: Option<i64>,
    /// None are taken before then.
    pub until: i64,
}

impl Quota {
    pub fn from(v: &Value) -> Quota {
        Quota { day: v["day"].as_i64(), left: v["left"].as_i64(), until: v["until"].as_i64().unwrap_or(0) }
    }

    pub fn to_json(&self) -> Value {
        json!({"day": self.day, "left": self.left, "until": self.until})
    }

    /// `ratelimit-policy: "perday";q=100;w=86400` and `ratelimit: "perday";r=0;t=123`.
    fn note(&mut self, a: &host::Answer) {
        let part = |header: &str, key: &str| {
            let h = a.headers.iter().find(|h| h.name.eq_ignore_ascii_case(header))?;
            h.value.split(';').find_map(|p| p.trim().strip_prefix(key)?.strip_prefix('=')?.parse::<i64>().ok())
        };
        self.day = part("ratelimit-policy", "q").or(self.day);
        self.left = part("ratelimit", "r").or(self.left);
        let refill = part("ratelimit", "t").unwrap_or(3600).max(60);
        if a.status == 429 || self.left == Some(0) {
            self.until = host::now() + refill;
        }
    }
}

fn form(path: &str, fields: &str) -> Result<(u16, Value)> {
    let body = format!("client_id={CLIENT}&{fields}");
    let headers = [("Content-Type", "application/x-www-form-urlencoded"), ("Accept", "application/json")];
    let a = host::request("POST", &format!("{LOGIN}/{path}"), &headers, Some(body.as_bytes()), TIMEOUT_MS)?;
    Ok((a.status, a.json().unwrap_or(Value::Null)))
}

/// Links the account: asks for a code to confirm on the site of tado°, then looks whether it was.
/// False while it waits.
pub fn link(waiting: Option<&str>) -> Result<bool> {
    let Some(code) = waiting else { return ask_code().map(|()| false) };
    let (status, v) = form("token", &format!("device_code={code}&grant_type=urn:ietf:params:oauth:grant-type:device_code"))?;
    if status == 200 && v["refresh_token"].is_string() {
        host::account_update(&json!({
            "client_id": CLIENT,
            "device_code": null,
            "refresh_token": v["refresh_token"],
            "access_token": v["access_token"],
            "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(600),
        }))?;
        return Ok(true);
    }
    match v["error"].as_str() {
        Some("authorization_pending" | "slow_down") => host::account_update(&json!({"pending": true}))?,
        Some(_) => ask_code()?,
        None => return Err(Error::Unreachable(format!("tado°: HTTP {status}"))),
    }
    Ok(false)
}

fn ask_code() -> Result<()> {
    let (status, v) = form("device_authorize", "scope=offline_access")?;
    let (Some(device), Some(code)) = (v["device_code"].as_str(), v["user_code"].as_str()) else {
        return Err(Error::Unreachable(format!("tado° gives no code (HTTP {status})")));
    };
    let url = v["verification_uri"].as_str().unwrap_or("https://login.tado.com/oauth2/device");
    host::account_update(&json!({"pending": true, "device_code": device, "shown": {"link": {"url": url, "code": code}}}))
}

fn once(quota: &mut Quota, method: &str, url: &str, body: Option<&str>) -> Result<host::Answer> {
    let bearer = format!("Bearer {}", host::access_token()?);
    let headers = [("Authorization", bearer.as_str()), ("Accept", "application/json"), ("Content-Type", "application/json")];
    let a = host::request(method, url, &headers, body.map(str::as_bytes), TIMEOUT_MS)?;
    quota.note(&a);
    Ok(a)
}

pub fn call(quota: &mut Quota, method: &str, url: &str, body: Option<&Value>) -> Result<Value> {
    if host::now() < quota.until {
        return Err(Error::Unreachable(SPENT.into()));
    }
    let body = body.map(Value::to_string);
    let mut a = once(quota, method, url, body.as_deref())?;
    if a.status == 401 {
        // The access ended before its time: another one.
        host::account_update(&json!({"expires_at": 0}))?;
        a = once(quota, method, url, body.as_deref())?;
    }
    match a.status {
        200..=299 => Ok(a.json().unwrap_or(Value::Null)),
        401 | 403 => Err(Error::Invalid(REFUSED.into())),
        429 => Err(Error::Unreachable(SPENT.into())),
        s @ 400..=499 => {
            let v = a.json().unwrap_or(Value::Null);
            Err(Error::Invalid(format!("tado°: {}", v["errors"][0]["title"].as_str().map_or_else(|| format!("HTTP {s}"), str::to_string))))
        }
        s => Err(Error::Unreachable(format!("tado°: HTTP {s}"))),
    }
}
