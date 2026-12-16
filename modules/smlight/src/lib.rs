//! SMLIGHT SLZB adapters (SLZB-06, -06M, -06P7, -06P10, -07, -MR1, -MR2, -MR3, -Ultima…), the
//! Ethernet and Wi-Fi Zigbee, Thread and Z-Wave radios a Zigbee or Thread stack connects to, on
//! the local network: their own HTTP API, as `smlight` (Home Assistant, pysmlight) speaks it.
//!
//!   GET  /ha_info                  → {"Info": {model, MAC, sw_version, radios: [{zb_hw, zb_version, zb_type}]…}}
//!   GET  /ha_sensors               → {"Sensors": {esp32_temp, zb_temp, zb_temp2, uptime, socket_uptime,
//!                                     ethernet, wifi_connected, disable_leds, night_mode…}}
//!   GET  /api2?action=4&cmd=3      → "ok": restart the adapter (cmd 1 with `idx`: restart a radio)
//!   POST /settings/saveParams      pageId=8&disableLeds=on|off&ha=true (nightMode alike)
//!
//! The web interface may ask a user and password (HTTP Basic). A firmware older than 2.0 has no
//! `/ha_info`: it is asked to be updated.

#[cfg(test)]
mod tests;

use base64::Engine;
use breezone_module_sdk::{device, host, module, serde_json, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use serde_json::Map;
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5000;
const PAGE_LED: u32 = 8;
const ADAPTER: &str = "adapter";
/// The radio mode "Thread + OTBR running on device": the adapter is a Thread border router itself.
const BORDER_ROUTER: i64 = 8;
/// Its OpenThread REST API (the one of ot-br-posix).
const OTBR_PORT: u16 = 8080;

pub struct Smlight {
    host: String,
    auth: Option<String>,
    device_id: Option<String>,
    info: RefCell<Option<Value>>,
}

/// What a radio of the adapter is set to be (the values of `radioN_role`).
pub fn role(zb_type: i64) -> &'static str {
    match zb_type {
        0 => "zigbee_coordinator",
        1 => "zigbee_router",
        2 | 8 => "thread",
        4 => "zigbee_hub",
        5..=7 => "zwave",
        _ => "unknown",
    }
}

/// `dd88fcaaeeff` from `DD:88:FC:AA:EE:FF`.
fn mac(info: &Value) -> Option<String> {
    info["MAC"].as_str().map(|m| m.replace([':', '-'], "").to_lowercase()).filter(|m| m.len() == 12)
}

/// A number the adapter sends as a number or as text ("39.44").
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).filter(|n: &f64| n.is_finite())
}

/// The radios fitted (a slot left empty, the Z-Wave module of an Ultima not fitted, is left out).
fn radios(info: &Value) -> Vec<Value> {
    let all = match info["radios"].as_array() {
        Some(r) if !r.is_empty() => r.clone(),
        // Before 2.5: one radio, at the top.
        _ => vec![json!({"chip_index": 0, "zb_hw": info["zb_hw"], "zb_version": info["zb_version"], "zb_type": info["zb_type"]})],
    };
    all.into_iter().enumerate().filter(|(i, r)| *i == 0 || !(r["zb_type"].as_i64() == Some(-1) && r["zb_version"].as_i64() == Some(-1))).map(|(_, r)| r).collect()
}

/// Its name in the list of radios, the one `restart_radio` is given back.
fn chip(r: &Value, i: usize) -> String {
    r["zb_hw"].as_str().map(str::to_string).unwrap_or_else(|| format!("radio {}", i + 1))
}

/// The state of a Thread node, as the OpenThread REST API numbers it.
fn thread_state(n: i64) -> &'static str {
    match n {
        4 => "leader",
        3 => "router",
        2 => "child",
        1 => "detached",
        _ => "disabled",
    }
}

fn rounded(t: f64) -> f64 {
    (t * 10.0).round() / 10.0
}

impl Smlight {
    fn get(&self, path: &str) -> Result<(u16, String)> {
        let mut headers = vec![];
        if let Some(a) = &self.auth {
            headers.push(("Authorization", a.as_str()));
        }
        let a = host::request("GET", &format!("http://{}{path}", self.host), &headers, None, TIMEOUT_MS)?;
        if a.status == 401 {
            return Err(Error::Invalid("l'adaptateur SMLIGHT refuse l'utilisateur ou le mot de passe : ce sont ceux de son interface web".into()));
        }
        Ok((a.status, String::from_utf8_lossy(&a.body).into_owned()))
    }

    fn json(&self, path: &str, key: &str) -> Result<Value> {
        let (status, body) = self.get(path)?;
        if status == 404 {
            return Err(Error::Unsupported("le micrologiciel de cet adaptateur SMLIGHT est trop ancien : mettez-le à jour (2.0 ou plus) depuis son interface web".into()));
        }
        let v: Value = serde_json::from_str(&body).map_err(|_| Error::Unreachable(format!("{}: not an SMLIGHT adapter (HTTP {status})", self.host)))?;
        match v.get(key) {
            Some(x) if status == 200 && x.is_object() => Ok(x.clone()),
            _ => Err(Error::Unreachable(format!("{}: not an SMLIGHT adapter (HTTP {status})", self.host))),
        }
    }

    fn info(&self) -> Result<Value> {
        if let Some(v) = self.info.borrow().clone() {
            return Ok(v);
        }
        let v = self.json("/ha_info", "Info")?;
        if let (Some(expected), Some(found)) = (&self.device_id, mac(&v)) {
            if *expected != found {
                return Err(Error::Unreachable(format!("{} is now another SMLIGHT adapter ({found}): its address changed", self.host)));
            }
        }
        *self.info.borrow_mut() = Some(v.clone());
        Ok(v)
    }

    fn sensors(&self) -> Result<Value> {
        self.json("/ha_sensors", "Sensors").inspect_err(|e| {
            if matches!(e, Error::Unreachable(_)) {
                *self.info.borrow_mut() = None;
            }
        })
    }

    fn command(&self, cmd: u32, idx: i64) -> Result<()> {
        let extra = if idx > 0 { format!("&idx={idx}") } else { String::new() };
        let (status, body) = self.get(&format!("/api2?action=4&cmd={cmd}{extra}"))?;
        if status != 200 || body.trim() != "ok" {
            return Err(Error::Unreachable(format!("SMLIGHT: the command was refused (HTTP {status})")));
        }
        Ok(())
    }

    fn toggle(&self, key: &str, on: bool) -> Result<()> {
        let body = format!("pageId={PAGE_LED}&{key}={}&ha=true", if on { "on" } else { "off" });
        let mut headers = vec![("Content-Type", "application/x-www-form-urlencoded")];
        if let Some(a) = &self.auth {
            headers.push(("Authorization", a.as_str()));
        }
        let a = host::request("POST", &format!("http://{}/settings/saveParams", self.host), &headers, Some(body.as_bytes()), TIMEOUT_MS)?;
        match a.status {
            200 => Ok(()),
            401 => Err(Error::Invalid("l'adaptateur SMLIGHT refuse l'utilisateur ou le mot de passe : ce sont ceux de son interface web".into())),
            s => Err(Error::Unreachable(format!("SMLIGHT: HTTP {s}"))),
        }
    }

    /// `host:8080` of its border router (the adapter's address, without a port).
    fn border_router(&self) -> String {
        let host = match self.host.rsplit_once(':') {
            Some((h, p)) if !h.ends_with(']') && p.bytes().all(|b| b.is_ascii_digit()) && !h.contains(':') => h,
            _ => self.host.as_str(),
        };
        format!("{host}:{OTBR_PORT}")
    }

    /// What its border router says of its Thread network: its name, channel, state and routers.
    /// The dataset also holds the network key: only the channel is kept from it.
    fn thread(&self, address: &str, state: &mut Map<String, Value>) {
        let get = |path: &str| -> Option<Value> {
            let a = host::request("GET", &format!("http://{address}{path}"), &[("Accept", "application/json")], None, TIMEOUT_MS).ok()?;
            (a.status == 200).then(|| serde_json::from_slice(&a.body).ok()).flatten()
        };
        let Some(node) = get("/node") else {
            state.insert("thread_state".into(), json!("disabled"));
            return;
        };
        state.insert("thread_state".into(), json!(thread_state(node["State"].as_i64().unwrap_or(0))));
        if let Some(name) = node["NetworkName"].as_str().filter(|n| !n.is_empty()) {
            state.insert("thread_network".into(), json!(name));
        }
        if let Some(n) = node["NumOfRouter"].as_i64() {
            state.insert("thread_routers".into(), json!(n));
        }
        if let Some(channel) = get("/node/dataset/active").and_then(|d| d["Channel"].as_i64()) {
            state.insert("thread_channel".into(), json!(channel));
        }
    }

    fn devices(info: &Value) -> Vec<DeviceInfo> {
        // One device: its radios, temperatures, lights and restarts are what the adapter is, not devices of the home.
        vec![device(ADAPTER, "radio.adapter", &["radio.adapter@1"], info["model"].as_str().unwrap_or("SLZB"))]
    }
}

impl Driver for Smlight {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("l'adresse de l'adaptateur SMLIGHT est requise".into()))?;
        let user = config["username"].as_str().map(str::trim).filter(|u| !u.is_empty());
        let password = secret.as_ref().and_then(|s| s["password"].as_str()).or(config["password"].as_str()).unwrap_or("");
        let auth = user.map(|u| format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{u}:{password}"))));
        let device_id = config["device_id"].as_str().map(|m| m.replace([':', '-'], "").to_lowercase()).filter(|m| !m.is_empty());
        Ok(Smlight { host: host.to_string(), auth, device_id, info: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.info()?;
        Ok(Described {
            model: format!("SMLIGHT {}", info["model"].as_str().unwrap_or("SLZB")),
            firmware: info["sw_version"].as_str().map(str::to_string),
            identity: mac(&info),
            devices: Self::devices(&info),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let info = self.info()?;
        let s = self.sensors()?;
        let radios = radios(&info);
        let mut state = Map::new();
        // A Zigbee or Thread stack holds the radio's socket open: its uptime is 0 when none does.
        let connected = ["socket_uptime", "socket2_uptime", "socket3_uptime", "otbr_uptime"].iter().any(|k| s[*k].as_i64().unwrap_or(0) > 0);
        state.insert("connected".into(), json!(connected));
        let link = if s["ethernet"].as_bool() == Some(true) {
            "ethernet"
        } else if s["wifi_connected"].as_bool() == Some(true) {
            "wifi"
        } else {
            "usb"
        };
        state.insert("link".into(), json!(link));
        state.insert("radios".into(), json!(radios.iter().enumerate().map(|(i, r)| chip(r, i)).collect::<Vec<_>>()));
        for (i, r) in radios.iter().enumerate().take(2) {
            let n = i + 1;
            state.insert(format!("radio{n}"), json!(chip(r, i)));
            state.insert(format!("radio{n}_role"), json!(role(r["zb_type"].as_i64().unwrap_or(-1))));
            if let Some(t) = number(&s[if i == 0 { "zb_temp" } else { "zb_temp2" }]) {
                state.insert(format!("radio{n}_temperature"), json!(rounded(t)));
            }
        }
        if let Some((i, r)) = radios.iter().enumerate().find(|(_, r)| r["zb_type"].as_i64() == Some(BORDER_ROUTER)) {
            let address = self.border_router();
            state.insert("thread_radio".into(), json!(chip(r, i)));
            state.insert("thread_address".into(), json!(address));
            self.thread(&address, &mut state);
        }
        if let Some(t) = number(&s["esp32_temp"]) {
            state.insert("cpu_temperature".into(), json!(rounded(t)));
        }
        if let Some(off) = s["disable_leds"].as_bool() {
            state.insert("leds".into(), json!(!off));
        }
        if let Some(n) = s["night_mode"].as_bool() {
            state.insert("night_mode".into(), json!(n));
        }
        Ok(vec![(ADAPTER.into(), state)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let on = || params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is required".into()));
        match (reference, trait_name, action) {
            (ADAPTER, "radio.adapter", "restart") => {
                self.command(3, 0)?;
                *self.info.borrow_mut() = None;
            }
            (ADAPTER, "radio.adapter", "restart_radio") => {
                let wanted = params.get("radio").and_then(Value::as_str).ok_or_else(|| Error::Invalid("radio is required".into()))?;
                let radios = radios(&self.info()?);
                let (i, r) = radios.iter().enumerate().find(|(i, r)| chip(r, *i) == wanted).ok_or_else(|| Error::Invalid(format!("no radio {wanted}")))?;
                self.command(1, r["chip_index"].as_i64().unwrap_or(i as i64))?;
            }
            (ADAPTER, "radio.adapter", "set_leds") => self.toggle("disableLeds", !on()?)?,
            (ADAPTER, "radio.adapter", "set_night_mode") => self.toggle("nightMode", on()?)?,
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let a = host::request("GET", &format!("http://{host_}/ha_info"), &[], None, 2_000).ok()?;
        let info = match a.status {
            200 => serde_json::from_slice::<Value>(&a.body).ok()?.get("Info")?.clone(),
            // Its web interface asks a password: an SMLIGHT adapter if it announced itself as one.
            401 => {
                return announced.map(|_| Found {
                    model: "SMLIGHT SLZB".into(),
                    note: Some("donnez l'utilisateur et le mot de passe de son interface web".into()),
                    ..Found::default()
                });
            }
            _ => return None,
        };
        let model = info["model"].as_str().filter(|m| m.to_uppercase().starts_with("SLZB") || m.to_uppercase().starts_with("SMHUB"))?;
        Some(Found { model: format!("SMLIGHT {model}"), device_id: mac(&info), mac: mac(&info), firmware: info["sw_version"].as_str().map(str::to_string), ..Found::default() })
    }

    fn diagnostic(&self) -> Result<Value> {
        let info = self.info()?;
        let radios: Vec<Value> =
            radios(&info).iter().map(|r| json!({"chip": r["zb_hw"], "firmware": r["zb_version"], "role": role(r["zb_type"].as_i64().unwrap_or(-1))})).collect();
        let s = self.sensors().ok();
        Ok(json!({
            "model": info["model"],
            "firmware": info["sw_version"],
            "hardware": info["hw_version"],
            "radios": radios,
            "uptime_s": s.as_ref().map(|s| s["uptime"].clone()),
            "ram_kb": s.as_ref().map(|s| s["ram_usage"].clone()),
        }))
    }
}

module!(Smlight);
