//! Livebox (Orange, Sosh): who is home by the devices on its network, its connection, its Wi-Fi and
//! the one of the guests, through the interface its own web page uses.
//!
//!   POST {box}/ws, `Content-Type: application/x-sah-ws-1-call+json`
//!        {"service", "method", "parameters"} → {"result": {"status", "data"?, "errors"?}}
//!   sah.Device.Information.createContext (`Authorization: X-Sah-Login`) → a context, given back
//!        with each call as `X-Context`, along with the cookies of the box
//!   Devices.get, NMC.getWANStatus, NMC.Wifi.get/set, NMC.Guest.get/set, DeviceInfo.get

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use home_box::{Follow, Host, Line};
use std::cell::RefCell;

const CONTENT: (&str, &str) = ("Content-Type", "application/x-sah-ws-1-call+json");
const TIMEOUT_MS: u32 = 10_000;
/// What the box has on its network, without itself.
const WIFI: &str = "wifi && (edev || hnid || wifi_bridge) and .PhysAddress!=\"\"";
const WIRED: &str = "eth && (edev || hnid) and .PhysAddress!=\"\"";

pub struct Livebox {
    url: String,
    user: String,
    password: String,
    session: RefCell<Option<Session>>,
    follow: Follow,
}

#[derive(Debug, Clone)]
struct Session {
    context: String,
    cookies: String,
}

impl Livebox {
    fn post(&self, headers: &[(&str, &str)], service: &str, method: &str, parameters: Value) -> Result<host::Answer> {
        let body = json!({"service": service, "method": method, "parameters": parameters}).to_string();
        let headers: Vec<(&str, &str)> = std::iter::once(CONTENT).chain(headers.iter().copied().filter(|(_, v)| !v.is_empty())).collect();
        host::request("POST", &self.url, &headers, Some(body.as_bytes()), TIMEOUT_MS)
    }

    fn login(&self) -> Result<Session> {
        let app = json!({"applicationName": "webui", "username": self.user, "password": self.password});
        let a = self.post(&[("Authorization", "X-Sah-Login")], "sah.Device.Information", "createContext", app)?;
        let v = a.json().map_err(|_| Error::Unreachable("no Livebox answers at this address".into()))?;
        let Some(context) = v["data"]["contextID"].as_str().filter(|_| a.status < 400) else {
            return Err(Error::Invalid("the Livebox refuses the password".into()));
        };
        let session = Session { context: context.to_string(), cookies: home_box::cookies(&a) };
        self.session.replace(Some(session.clone()));
        Ok(session)
    }

    /// The result of a call, logged in again once when the context has expired.
    fn call(&self, service: &str, method: &str, parameters: Value) -> Result<Value> {
        for attempt in 0..2 {
            let kept = self.session.borrow().clone();
            let s = match kept {
                Some(s) => s,
                None => self.login()?,
            };
            let a = self.post(&[("X-Context", &s.context), ("Cookie", &s.cookies)], service, method, parameters.clone())?;
            let v = a.json()?;
            let v = if v["result"].is_object() { v["result"].clone() } else { v };
            let refused = v["errors"].as_array().and_then(|e| e.first());
            if a.status < 400 && refused.is_none() {
                return Ok(v);
            }
            if attempt == 0 {
                self.session.replace(None);
                continue;
            }
            let why = refused.and_then(|e| e["description"].as_str()).unwrap_or("refused").to_string();
            return Err(Error::Unreachable(format!("Livebox: {service}.{method}: {why} (HTTP {})", a.status)));
        }
        Err(Error::Unreachable("Livebox: it does not keep the session".into()))
    }

    fn hosts(&self) -> Result<Vec<Host>> {
        Ok(hosts(&self.call("Devices", "get", json!({"expression": {"wifi": WIFI, "eth": WIRED}}))?["status"]))
    }

    fn line(&self) -> Result<Line> {
        let wan = self.call("NMC", "getWANStatus", json!({}))?["data"].clone();
        let on = |service: &str| self.call(service, "get", json!({})).ok().and_then(|v| v["status"]["Enable"].as_bool());
        let online = wan["ConnectionState"].as_str().map(|s| matches!(s, "Connected" | "Bound"));
        Ok(Line { online: online.or(wan["LinkState"].as_str().map(|s| s == "up")), wifi: on("NMC.Wifi"), guest_wifi: on("NMC.Guest"), ..Line::default() })
    }
}

fn hosts(status: &Value) -> Vec<Host> {
    let all = ["wifi", "eth"].into_iter().flat_map(|k| status[k].as_array().into_iter().flatten());
    let mut out: Vec<Host> = vec![];
    for d in all {
        let Some(mac) = d["PhysAddress"].as_str().and_then(home_box::mac) else { continue };
        // The guests' network.
        if d["InterfaceName"].as_str().is_some_and(|i| i.contains("guest")) {
            continue;
        }
        let h = Host {
            name: d["Name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&mac).to_string(),
            ip: d["IPAddress"].as_str().filter(|ip| !ip.is_empty()).map(str::to_string),
            // « Mobile », « Mobile iOS », « Mobile Android »; « Phone » is a handset of the line.
            phone: d["DeviceType"].as_str().is_some_and(|t| t.starts_with("Mobile")),
            active: d["Active"] == true,
            mac,
        };
        match out.iter_mut().find(|o| o.mac == h.mac) {
            Some(o) if h.active && !o.active => *o = h,
            Some(_) => {}
            None => out.push(h),
        }
    }
    out
}

impl Driver for Livebox {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = home_box::address(&config, None)?;
        let password =
            secret.as_ref().and_then(|s| s["password"].as_str()).filter(|p| !p.is_empty()).ok_or_else(|| Error::Invalid("the password of the Livebox is required".into()))?;
        Ok(Livebox {
            url: format!("http://{host_}/ws"),
            user: config["username"].as_str().map(str::trim).filter(|u| !u.is_empty()).unwrap_or("admin").to_string(),
            password: password.to_string(),
            session: RefCell::default(),
            follow: Follow::open(&config)?,
        })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.call("DeviceInfo", "get", json!({}))?["status"].clone();
        let text = |k: &str| info[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let mut devices = self.line()?.devices();
        devices.extend(self.follow.devices(&self.hosts()?)?);
        Ok(Described { model: text("ProductClass").unwrap_or_else(|| "Livebox".into()), firmware: text("SoftwareVersion"), identity: text("SerialNumber"), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = self.line()?.states();
        out.extend(self.follow.states(&self.hosts()?));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (service, parameters) = match (reference, trait_name, action) {
            (home_box::WIFI, "generic.switch", "set") => ("NMC.Wifi", json!({"Enable": home_box::on(params)?, "Status": home_box::on(params)?})),
            (home_box::GUEST_WIFI, "generic.switch", "set") => ("NMC.Guest", json!({"Enable": home_box::on(params)?})),
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        };
        self.call(service, "set", parameters).map(|_| ())
    }

    fn diagnostic(&self) -> Result<Value> {
        let status = self.call("Devices", "get", json!({"expression": {"wifi": WIFI, "eth": WIRED}}))?["status"].clone();
        let all = ["wifi", "eth"].into_iter().flat_map(|k| status[k].as_array().into_iter().flatten());
        Ok(json!({"devices": all.map(|d| json!({"name": d["Name"], "type": d["DeviceType"], "there": d["Active"], "interface": d["InterfaceName"]})).collect::<Vec<_>>()}))
    }

    /// The information of a Livebox is given to anyone on its network.
    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let h = host_.split(':').next().unwrap_or(host_);
        let body = json!({"service": "DeviceInfo", "method": "get", "parameters": {}}).to_string();
        let v = host::request("POST", &format!("http://{h}/ws"), &[CONTENT], Some(body.as_bytes()), 3_000).ok()?.json().ok()?;
        let s = if v["result"]["status"].is_object() { &v["result"]["status"] } else { &v["status"] };
        let model = s["ProductClass"].as_str().filter(|m| m.to_lowercase().contains("livebox"))?;
        Some(Found {
            model: model.to_string(),
            note: Some("mot de passe administrateur de la Livebox".into()),
            device_id: s["SerialNumber"].as_str().map(str::to_string),
            firmware: s["SoftwareVersion"].as_str().map(str::to_string),
            ..Found::default()
        })
    }
}

module!(Livebox);

#[cfg(test)]
mod tests;
