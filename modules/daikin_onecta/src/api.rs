//! The requests to Daikin: linking the account, and counting what is left of the day.

use breezone_module_sdk::{host, json, Error, Result, Value};

pub const API: &str = "https://api.onecta.daikineurope.com/v1/gateway-devices";
const IDP: &str = "https://idp.onecta.daikineurope.com/v1/oidc";
const SCOPES: &str = "openid onecta:basic.integration offline_access";
pub const ACCOUNT: &str = "daikin_onecta";
const TIMEOUT_MS: u32 = 20_000;

/// Where the authorisation goes back. Daikin wants https and refuses localhost; the page does not
/// need to exist, its address gives the code. This one is reserved for documentation: nobody can
/// have it, so the code is sent to no one.
const REDIRECT: &str = "https://192.0.2.1/breezone";

pub const REFUSED: &str = "Daikin Onecta refuses this account: connect it again in Settings › Accounts and services";
pub const SPENT: &str = "Daikin Onecta: the requests of the day are used up (200): try again later";

/// The requests Daikin takes in a day, and what is left of them.
#[derive(Default, Debug)]
pub struct Quota {
    pub day: Option<i64>,
    pub left: Option<i64>,
    /// None are sent before then.
    pub until: i64,
}

impl Quota {
    pub fn from(v: &Value) -> Quota {
        Quota { day: v["day"].as_i64(), left: v["left"].as_i64(), until: v["until"].as_i64().unwrap_or(0) }
    }

    pub fn to_json(&self) -> Value {
        json!({"day": self.day, "left": self.left, "until": self.until})
    }

    fn note(&mut self, a: &host::Answer) {
        let header = |name: &str| a.headers.iter().find(|h| h.name.eq_ignore_ascii_case(name)).and_then(|h| h.value.trim().parse::<i64>().ok());
        self.day = header("X-RateLimit-Limit-day").or(self.day);
        self.left = header("X-RateLimit-Remaining-day").or(self.left);
        if a.status == 429 {
            // Said by Daikin: a minute when it is asked too fast, hours when the day is used up.
            self.until = host::now() + header("Retry-After").unwrap_or(3600).clamp(60, 24 * 3600);
        }
    }
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The code of an authorisation: itself, or taken from the address the browser was sent to.
pub fn code_of(text: &str) -> Option<String> {
    let t = text.trim();
    let code = match t.split_once("code=") {
        Some((_, rest)) => rest.split(['&', '#']).next().unwrap_or_default(),
        None => t,
    };
    (!code.is_empty() && !code.contains(char::is_whitespace) && !code.contains("://")).then(|| code.replace("%3D", "=").replace("%2F", "/").replace("%2B", "+"))
}

/// Trades the code of an authorisation for the access kept with the account; without a code, says
/// where to get one. Nothing to do once linked.
pub fn link(a: &Value) -> Result<()> {
    let field = |k: &str| a[k].as_str().map(str::trim).filter(|v| !v.is_empty());
    let (Some(id), Some(secret)) = (field("client_id"), field("client_secret")) else {
        return Err(Error::Invalid("Daikin Onecta: the client id and the client secret of the application are required".into()));
    };
    let back = field("redirect_uri").unwrap_or(REDIRECT);
    let Some(code) = field("code").and_then(code_of) else {
        if field("refresh_token").is_some() {
            return Ok(());
        }
        let url = format!("{IDP}/authorize?response_type=code&client_id={}&redirect_uri={}&scope={}", encode(id), encode(back), encode(SCOPES));
        return Err(Error::Invalid(format!(
            "Daikin Onecta: open {url} , agree with the Onecta account, then copy the address reached (even if the page does not show) in « Code »"
        )));
    };
    let fields = [("grant_type", "authorization_code"), ("client_id", id), ("client_secret", secret), ("code", &code), ("redirect_uri", back)];
    let form = fields.map(|(k, v)| format!("{k}={}", encode(v))).join("&");
    let headers = [("Content-Type", "application/x-www-form-urlencoded"), ("Accept", "application/json")];
    let r = host::request("POST", &format!("{IDP}/token"), &headers, Some(form.as_bytes()), TIMEOUT_MS)?;
    let v = r.json().unwrap_or(Value::Null);
    if r.status >= 500 {
        return Err(Error::Unreachable(format!("Daikin Onecta: HTTP {}", r.status)));
    }
    if !v["access_token"].is_string() || !v["refresh_token"].is_string() {
        let said = v["error_description"].as_str().or(v["error"].as_str()).map_or_else(|| format!("HTTP {}", r.status), str::to_string);
        return Err(Error::Invalid(format!("Daikin Onecta refuses the code ({said}): empty « Code » and connect again, a code serves once and for a few minutes")));
    }
    host::account_update(&json!({
        "code": null,
        "refresh_token": v["refresh_token"],
        "access_token": v["access_token"],
        "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(3600),
    }))
}

fn once(quota: &mut Quota, method: &str, path: &str, body: Option<&str>) -> Result<host::Answer> {
    let token = host::access_token().map_err(|e| if format!("{e:?}").contains("refuses the refresh token") { Error::Invalid(REFUSED.into()) } else { e })?;
    let bearer = format!("Bearer {token}");
    let headers = [("Authorization", bearer.as_str()), ("Accept", "application/json"), ("Content-Type", "application/json")];
    let a = host::request(method, &format!("{API}{path}"), &headers, body.map(str::as_bytes), TIMEOUT_MS)?;
    quota.note(&a);
    Ok(a)
}

pub fn call(quota: &mut Quota, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    if host::now() < quota.until {
        return Err(Error::Unreachable(SPENT.into()));
    }
    let body = body.map(Value::to_string);
    let mut a = once(quota, method, path, body.as_deref())?;
    if a.status == 401 {
        // The access ended before its time: another one.
        host::account_update(&json!({"expires_at": 0}))?;
        a = once(quota, method, path, body.as_deref())?;
    }
    match a.status {
        200..=299 => Ok(a.json().unwrap_or(Value::Null)),
        401 | 403 => Err(Error::Invalid(REFUSED.into())),
        429 => Err(Error::Unreachable(SPENT.into())),
        s @ 400..=499 => {
            let v = a.json().unwrap_or(Value::Null);
            Err(Error::Invalid(format!("Daikin Onecta: {}", v["message"].as_str().or(v["code"].as_str()).map_or_else(|| format!("HTTP {s}"), str::to_string))))
        }
        s => Err(Error::Unreachable(format!("Daikin Onecta: HTTP {s}"))),
    }
}
