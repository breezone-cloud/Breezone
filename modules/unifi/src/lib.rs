//! UniFi Network: who is home by the devices on its network, the Internet connection and each
//! Wi-Fi network, through the application on the local network: that of a UniFi console (Dream
//! Machine, Cloud Gateway, Cloud Key) or one installed on a computer.
//!
//!   A console: the API is under `/proxy/network`, with an API key (`X-API-KEY`) or a local user
//!     (`POST /api/auth/login`, whose answer gives a cookie and `X-CSRF-Token`).
//!   A computer: `https://…:8443`, `POST /api/login`.
//!   GET /api/s/{site}/stat/sta        the devices connected now
//!   GET /api/s/{site}/rest/user       those it ever saw, with the names given
//!   GET /api/s/{site}/stat/health     the connection (`wan`)
//!   GET, PUT /api/s/{site}/rest/wlanconf[/{id}]

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use home_box::{Follow, Host, Line};
use std::cell::{Cell, RefCell};

const TIMEOUT_MS: u32 = 10_000;

pub struct Unifi {
    base: String,
    site: String,
    key: Option<String>,
    login: Option<(String, String)>,
    /// A console, or the application alone; known at the first request.
    console: Cell<Option<bool>>,
    session: RefCell<Option<Session>>,
    follow: Follow,
}

#[derive(Debug, Clone, Default)]
struct Session {
    cookies: String,
    csrf: String,
}

impl Unifi {
    fn send(&self, method: &str, path: &str, body: Option<&Value>, session: &Session) -> Result<host::Answer> {
        let mut headers = vec![("Content-Type", "application/json"), ("Accept", "application/json")];
        for (k, v) in [("X-API-KEY", self.key.as_deref().unwrap_or_default()), ("Cookie", &session.cookies), ("X-CSRF-Token", &session.csrf)] {
            if !v.is_empty() {
                headers.push((k, v));
            }
        }
        let body = body.map(Value::to_string);
        host::request_insecure(method, &format!("{}{path}", self.base), &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)
    }

    /// A console answers its login page at `/`; the application alone sends to `/manage`.
    fn on_console(&self) -> Result<bool> {
        if let Some(c) = self.console.get() {
            return Ok(c);
        }
        let a = self.send("GET", "/", None, &Session::default())?;
        let console = a.status == 200 && !String::from_utf8_lossy(&a.body).contains("href=\"/manage/\"");
        self.console.set(Some(console));
        Ok(console)
    }

    fn sign_in(&self) -> Result<Session> {
        let Some((user, password)) = &self.login else { return Ok(Session::default()) };
        let path = if self.on_console()? { "/api/auth/login" } else { "/api/login" };
        let a = self.send("POST", path, Some(&json!({"username": user, "password": password, "rememberMe": true})), &Session::default())?;
        match a.status {
            200..=299 => {}
            499 => return Err(Error::Invalid("UniFi: this account asks for a second step, create a local user without it".into())),
            400 | 401 | 403 => return Err(Error::Invalid("UniFi: user or password refused".into())),
            429 => return Err(Error::Unreachable("UniFi: too many sign-ins, trying again in a few minutes".into())),
            s => return Err(Error::Unreachable(format!("UniFi: HTTP {s} to the sign-in"))),
        }
        let csrf = a.headers.iter().find(|h| h.name.eq_ignore_ascii_case("x-csrf-token")).map(|h| h.value.clone()).unwrap_or_default();
        let session = Session { cookies: home_box::cookies(&a), csrf };
        self.session.replace(Some(session.clone()));
        Ok(session)
    }

    /// The `data` of an answer, signed in again once when the session has expired.
    fn call(&self, method: &str, path: &str, body: Option<Value>) -> Result<Vec<Value>> {
        let under = if self.on_console()? { "/proxy/network" } else { "" };
        let path = format!("{under}/api/s/{}/{path}", self.site);
        for attempt in 0..2 {
            let kept = self.session.borrow().clone();
            let session = match kept {
                Some(s) => s,
                None => self.sign_in()?,
            };
            let a = self.send(method, &path, body.as_ref(), &session)?;
            match a.status {
                200..=299 => {
                    return a.json()?["data"].as_array().cloned().ok_or_else(|| Error::Unreachable("no UniFi Network application answers at this address".into()));
                }
                401 if attempt == 0 && self.login.is_some() => {
                    self.session.replace(None);
                }
                401 => return Err(Error::Invalid("UniFi: API key refused".into())),
                403 => return Err(Error::Invalid("UniFi: this account may not do it, give it the administrator role of Network".into())),
                404 => return Err(Error::Unreachable("no UniFi Network application answers at this address".into())),
                s => return Err(Error::Unreachable(format!("UniFi: HTTP {s}"))),
            }
        }
        Err(Error::Unreachable("UniFi: it does not keep the session".into()))
    }

    /// The devices of the network. `all`: those not connected too, to name them.
    fn hosts(&self, all: bool) -> Result<Vec<Host>> {
        let mut out: Vec<Host> = self.call("GET", "stat/sta", None)?.iter().filter(|c| c["is_guest"] != true).filter_map(|c| host_of(c, true)).collect();
        if all {
            for c in self.call("GET", "rest/user", None)?.iter().filter(|c| c["is_guest"] != true).filter_map(|c| host_of(c, false)) {
                if !out.iter().any(|h| h.mac == c.mac) {
                    out.push(c);
                }
            }
        }
        Ok(out)
    }

    fn line(&self) -> Result<Line> {
        let health = self.call("GET", "stat/health", None)?;
        // Without a UniFi gateway, the application knows nothing of the connection.
        let of = |name: &str| health.iter().find(|h| h["subsystem"] == name).filter(|h| h["status"].as_str().is_some_and(|s| s != "unknown"));
        let bits = |k: &str| of("www").or(of("wan")).and_then(|h| h[k].as_f64()).map(|bytes| bytes * 8.0);
        Ok(Line { online: of("wan").map(|h| h["status"] != "error"), download: bits("rx_bytes-r"), upload: bits("tx_bytes-r"), ..Line::default() })
    }

    /// The Wi-Fi networks: identifier, name, on.
    fn networks(&self) -> Result<Vec<(String, String, bool)>> {
        let all = self.call("GET", "rest/wlanconf", None)?;
        Ok(all.iter().filter_map(|w| Some((format!("wlan:{}", w["_id"].as_str()?), w["name"].as_str()?.to_string(), w["enabled"] == true))).collect())
    }
}

fn host_of(c: &Value, active: bool) -> Option<Host> {
    let mac = c["mac"].as_str().and_then(home_box::mac)?;
    let text = |k: &str| c[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    Some(Host { name: text("name").or(text("hostname")).unwrap_or_else(|| mac.clone()), ip: text("ip").or(text("last_ip")), phone: false, active, mac })
}

impl Driver for Unifi {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = home_box::address(&config, None)?;
        let kept = |k: &str| secret.as_ref().and_then(|s| s[k].as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let text = |k: &str| config[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let key = kept("api_key");
        let login = text("username").zip(kept("password")).filter(|_| key.is_none());
        if key.is_none() && login.is_none() {
            return Err(Error::Invalid("UniFi: an API key, or a user and a password, are required".into()));
        }
        let site = text("site").unwrap_or_else(|| "default".into());
        if !site.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
            return Err(Error::Invalid("UniFi: the site is the word after /site/ in the address of its page".into()));
        }
        Ok(Unifi { base: format!("https://{host_}"), site, key, login, console: Cell::new(None), session: RefCell::default(), follow: Follow::open(&config)? })
    }

    fn describe(&self) -> Result<Described> {
        let mut devices = self.line()?.devices();
        devices.extend(self.networks()?.into_iter().map(|(id, name, _)| device(id, "other", &["generic.switch@1"], format!("Wi-Fi {name}"))));
        devices.extend(self.follow.devices(&self.hosts(true)?)?);
        Ok(Described { model: "UniFi Network".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = self.line()?.states();
        out.extend(self.networks()?.into_iter().map(|(id, _, on)| (id, State::from_iter([("on".to_string(), json!(on))]))));
        out.extend(self.follow.states(&self.hosts(false)?));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference.strip_prefix("wlan:"), trait_name, action) {
            (Some(id), "generic.switch", "set") => self.call("PUT", &format!("rest/wlanconf/{id}"), Some(json!({"enabled": home_box::on(params)?}))).map(|_| ()),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let health = self.call("GET", "stat/health", None)?;
        Ok(json!({
            "console": self.console.get(),
            "health": health.iter().map(|h| json!({"subsystem": h["subsystem"], "status": h["status"]})).collect::<Vec<_>>(),
            "devices": self.hosts(false)?.iter().map(|h| &h.name).collect::<Vec<_>>(),
        }))
    }

    /// Without a key, the Network application of a console answers 401, and one alone tells its
    /// version at `/status`.
    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let get = |path: &str| host::request_insecure("GET", &format!("https://{host_}{path}"), &[], None, 2_500).ok();
        let alone = || get("/status").filter(|a| a.status == 200).and_then(|a| a.json().ok()).is_some_and(|v| v["meta"]["server_version"].is_string());
        let unifi =
            |a: &host::Answer| a.headers.iter().any(|h| h.name.eq_ignore_ascii_case("x-csrf-token") || (h.name.eq_ignore_ascii_case("set-cookie") && h.value.contains("TOKEN")));
        let console = get("/proxy/network/api/s/default/self").is_some_and(|a| a.status == 401 && unifi(&a));
        (console || alone()).then(|| Found {
            model: "UniFi Network".into(),
            note: Some(
                if console { "créez une clé d'API dans UniFi OS › Paramètres › Control Plane › Intégrations" } else { "utilisateur et mot de passe de UniFi Network" }.into(),
            ),
            ..Found::default()
        })
    }
}

module!(Unifi);

#[cfg(test)]
mod tests;
