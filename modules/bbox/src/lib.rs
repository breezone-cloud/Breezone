//! Bbox (Bouygues Telecom): who is home by the devices on its network, its connection, its Wi-Fi
//! and the one of the guests, through its local interface (« API Bbox »).
//!
//!   POST {box}/api/v1/login password=…&remember=1 → the cookie BBOX_ID; 401 or 403 when refused,
//!        429 when it locks itself after some refusals (and longer at each new try)
//!   GET  {box}/api/v1/{device, wan/ip, wan/ip/stats, wireless, hosts, device/token}
//!   PUT  {box}/api/v1/{wireless/24, wireless/5, wireless/guestenable}?btoken=…

use breezone_module_sdk::{host, module, Described, Driver, Error, Found, Result, State, Value};
use home_box::{Follow, Host, Line};
use std::cell::{Cell, RefCell};

const NAME: &str = "mabbox.bytel.fr";
const TIMEOUT_MS: u32 = 10_000;
const LOCKED_S: i64 = 15 * 60;

pub struct Bbox {
    base: String,
    password: String,
    cookie: RefCell<Option<String>>,
    refused: Cell<bool>,
    locked_until: Cell<i64>,
    follow: Follow,
}

/// A value put in a form.
fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Nearly every answer is a list of one.
fn first(v: &Value) -> &Value {
    v.get(0).unwrap_or(v)
}

impl Bbox {
    fn send(&self, method: &str, path: &str, body: Option<&str>) -> Result<host::Answer> {
        let cookie = self.cookie.borrow().clone().unwrap_or_default();
        let mut headers = vec![("Accept", "application/json"), ("X-Requested-With", "XMLHttpRequest"), ("Origin", self.base.as_str())];
        if !cookie.is_empty() {
            headers.push(("Cookie", &cookie));
        }
        if body.is_some() {
            headers.push(("Content-Type", "application/x-www-form-urlencoded; charset=UTF-8"));
        }
        host::request_insecure(method, &format!("{}/api/v1/{path}", self.base), &headers, body.map(str::as_bytes), TIMEOUT_MS)
    }

    fn login(&self) -> Result<()> {
        let locked = || Error::Unreachable("the Bbox locks its access for some minutes after wrong passwords".into());
        if self.refused.get() {
            return Err(Error::Invalid("the Bbox refuses the password".into()));
        }
        if host::now() < self.locked_until.get() {
            return Err(locked());
        }
        self.cookie.replace(None);
        let a = self.send("POST", "login", Some(&format!("password={}&remember=1", encode(&self.password))))?;
        match a.status {
            429 => {
                self.locked_until.set(host::now() + LOCKED_S);
                return Err(locked());
            }
            401 | 403 => {
                self.refused.set(true);
                return Err(Error::Invalid("the Bbox refuses the password".into()));
            }
            _ => {}
        }
        let cookies = home_box::cookies(&a);
        if a.status >= 400 || !cookies.contains("BBOX_ID=") {
            return Err(Error::Unreachable("no Bbox answers at this address".into()));
        }
        self.cookie.replace(Some(cookies));
        Ok(())
    }

    /// Logged in first, and again once when the session has expired.
    fn asked(&self, method: &str, path: &dyn Fn() -> Result<String>, body: Option<&str>) -> Result<host::Answer> {
        if self.cookie.borrow().is_none() {
            self.login()?;
        }
        let a = self.send(method, &path()?, body)?;
        if a.status != 401 {
            return Ok(a);
        }
        self.login()?;
        self.send(method, &path()?, body)
    }

    fn get(&self, route: &str) -> Result<Value> {
        let a = self.asked("GET", &|| Ok(route.to_string()), None)?;
        if a.status >= 400 {
            return Err(Error::Unreachable(format!("the Bbox answers {} to {route}", a.status)));
        }
        a.json()
    }

    fn set(&self, route: &str, field: &str, on: bool) -> Result<()> {
        let path = || {
            let token = self.get("device/token")?;
            let token = first(&token)["device"]["token"].as_str().ok_or_else(|| Error::Unreachable("the Bbox gives no token".into()))?;
            Ok(format!("{route}?btoken={}", encode(token)))
        };
        let a = self.asked("PUT", &path, Some(&format!("{field}={}", u8::from(on))))?;
        if a.status >= 400 {
            return Err(Error::Invalid(format!("the Bbox refuses this change ({})", a.status)));
        }
        Ok(())
    }

    fn line(&self) -> Result<Line> {
        let wan = self.get("wan/ip")?;
        // Not on every model.
        let of = |route: &str| self.get(route).unwrap_or_default();
        let (stats, wireless) = (of("wan/ip/stats"), of("wireless"));
        let stats = &first(&stats)["wan"]["ip"]["stats"];
        let wireless = &first(&wireless)["wireless"];
        let enabled = |v: &Value| v["enable"].as_i64().or_else(|| v["enable"].as_str()?.parse().ok()).map(|n| n == 1);
        let radio = &wireless["radio"];
        let (low, high) = (enabled(&radio["24"]), enabled(&radio["5"]));
        Ok(Line {
            online: first(&wan)["wan"]["ip"]["state"].as_str().map(|s| s.eq_ignore_ascii_case("up")),
            // In kbit/s.
            download: stats["rx"]["bandwidth"].as_f64().map(|k| k * 1000.0),
            upload: stats["tx"]["bandwidth"].as_f64().map(|k| k * 1000.0),
            wifi: (low.is_some() || high.is_some()).then(|| low == Some(true) || high == Some(true)),
            guest_wifi: enabled(&radio["guest"]).or_else(|| enabled(&wireless["ssid"]["guest"])),
        })
    }

    fn hosts(&self) -> Result<Vec<Host>> {
        Ok(hosts(&self.get("hosts")?))
    }
}

/// The list may come in several parts.
fn hosts(v: &Value) -> Vec<Host> {
    let parts: Vec<&Value> = v.as_array().map_or_else(|| vec![v], |a| a.iter().collect());
    let text = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let mut out: Vec<Host> = vec![];
    for h in parts.iter().flat_map(|p| p["hosts"]["list"].as_array().into_iter().flatten()) {
        let Some(mac) = h["macaddress"].as_str().and_then(home_box::mac) else { continue };
        let device = Host {
            name: text(&h["userfriendlyname"]).or_else(|| text(&h["hostname"])).unwrap_or_else(|| mac.clone()),
            ip: text(&h["ipaddress"]),
            phone: h["devicetype"].as_str().is_some_and(|t| t.to_lowercase().contains("phone")),
            active: h["active"].as_i64() == Some(1) || h["active"] == "1",
            mac,
        };
        match out.iter_mut().find(|o| o.mac == device.mac) {
            Some(o) if device.active && !o.active => *o = device,
            Some(_) => {}
            None => out.push(device),
        }
    }
    out
}

impl Driver for Bbox {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let password =
            secret.as_ref().and_then(|s| s["password"].as_str()).filter(|p| !p.is_empty()).ok_or_else(|| Error::Invalid("the password of the Bbox is required".into()))?;
        Ok(Bbox {
            base: format!("https://{}", home_box::address(&config, Some(NAME))?),
            password: password.to_string(),
            cookie: RefCell::default(),
            refused: Cell::new(false),
            locked_until: Cell::new(0),
            follow: Follow::open(&config)?,
        })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.get("device")?;
        let info = &first(&info)["device"];
        let text = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let mut devices = self.line()?.devices();
        devices.extend(self.follow.devices(&self.hosts()?)?);
        Ok(Described {
            model: text(&info["modelname"]).map_or_else(|| "Bbox".into(), |m| format!("Bbox ({m})")),
            firmware: text(&info["main"]["version"]),
            identity: text(&info["serialnumber"]),
            devices,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = self.line()?.states();
        out.extend(self.follow.states(&self.hosts()?));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference, trait_name, action) {
            (home_box::WIFI, "generic.switch", "set") => {
                let on = home_box::on(params)?;
                self.set("wireless/24", "radio.enable", on)?;
                self.set("wireless/5", "radio.enable", on)
            }
            (home_box::GUEST_WIFI, "generic.switch", "set") => self.set("wireless/guestenable", "enable", home_box::on(params)?),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    /// The box tells its model to anyone on its network.
    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let h = host_.split(':').next().unwrap_or(host_);
        let a = host::request_insecure("GET", &format!("https://{h}/api/v1/device"), &[], None, 3_000).ok()?;
        let v = a.json().ok()?;
        let d = &first(&v)["device"];
        let known = d["modelname"].is_string() && d["serialnumber"].is_string();
        known.then(|| Found {
            model: "Bbox".into(),
            note: Some("mot de passe administrateur de la Bbox".into()),
            device_id: d["serialnumber"].as_str().map(str::to_string),
            firmware: d["main"]["version"].as_str().map(str::to_string),
            ..Found::default()
        })
    }
}

module!(Bbox);

#[cfg(test)]
mod tests;
