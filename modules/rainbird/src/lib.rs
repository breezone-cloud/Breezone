//! Rain Bird irrigation controllers with their LNK WiFi module, on the local network, as
//! `pyrainbird` (Home Assistant) speaks to them: JSON-RPC sealed with the password
//! (`POST /stick`), whose `tunnelSip` carries the commands of the controller in hexadecimal.
//!
//!   02          its model            03 pp       its zones, 32 to a page
//!   05          its serial number    3F pp       the zones being watered
//!   3E          the rain sensor      36 / 37 dddd  the rain delay, in days
//!   39 zzzz mm  waters a zone        40          stops everything
//!
//! A zone is a `generic.switch@1`, not a relay: « switch all the plugs on » must not water the
//! garden. The controller serves one request at a time, and locks itself after wrong passwords.

mod seal;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, State, Value};
use std::cell::{Cell, RefCell};

const TIMEOUT_MS: u32 = 10_000;
/// Watering of a zone switched on by hand, in minutes (as Home Assistant).
const MINUTES: i64 = 6;
/// A refused password is left alone this long: the controller locks itself for 15 minutes.
const REFUSED_S: i64 = 15 * 60;
/// How long the controller may still tell the state it had before an order.
const SETTLE_S: i64 = 30;
/// A busy controller is asked again after this.
const BUSY_MS: u32 = 2_000;

#[derive(Clone, Debug)]
struct Unit {
    model: u16,
    zones: Vec<u16>,
    rain_sensor: bool,
    rain_delay: bool,
}

pub struct RainBird {
    host: String,
    password: String,
    minutes: i64,
    unit: RefCell<Option<Unit>>,
    refused_at: Cell<Option<i64>>,
    /// The order given last: the zone watered (none: stopped), and when.
    ordered: Cell<Option<(Option<u16>, i64)>>,
}

fn model_name(id: u16) -> &'static str {
    match id {
        0x0003 => "ESP-RZXe",
        0x0007 => "ESP-Me",
        0x0006 => "ST8x-WiFi",
        0x0005 => "ESP-TM2",
        0x0008 => "ST8x-WiFi2",
        0x0009 | 0x0010 => "ESP-ME3",
        0x000a => "ESP-TM2",
        0x0099 | 0x0100 => "TBOS-BT",
        0x0107 => "ESP-Me",
        0x0103 => "ESP-RZXe2",
        0x0812 => "RC2",
        0x0813 => "ARC8",
        _ => "",
    }
}

/// Pages of 32 zones: only the big controllers have more than one.
fn pages(model: u16) -> u8 {
    match model {
        0x000c | 0x000d | 0x0011 => 2,
        0x000e => 8,
        _ => 1,
    }
}

/// The zones of a page: a bit each, the first of each byte being the lowest.
fn zones(page: u8, mask: &str) -> Vec<u16> {
    (0..4usize)
        .filter_map(|i| Some((i, u8::from_str_radix(mask.get(i * 2..i * 2 + 2)?, 16).ok()?)))
        .flat_map(|(i, byte)| (0..8usize).filter(move |b| byte & (1 << b) != 0).map(move |b| u16::from(page) * 32 + (i * 8 + b) as u16 + 1))
        .collect()
}

fn refused() -> Error {
    Error::Invalid("Rain Bird : le programmateur refuse le mot de passe (après plusieurs essais, il se bloque 15 minutes)".into())
}

fn busy() -> Error {
    Error::Unreachable("Rain Bird : le programmateur est occupé, réessayez dans un instant".into())
}

impl RainBird {
    fn once(&self, method: &str, params: &Value) -> Result<Value> {
        if self.refused_at.get().is_some_and(|at| host::now() - at < REFUSED_S) {
            return Err(refused());
        }
        let ask = json!({"id": host::now(), "jsonrpc": "2.0", "method": method, "params": params}).to_string();
        let body = seal::seal(&ask, &self.password)?;
        let headers = [("Content-Type", "application/octet-stream"), ("Accept", "*/*"), ("Accept-Language", "en"), ("User-Agent", "RainBird/2.0 CFNetwork/811.5.4 Darwin/16.7.0")];
        let a = host::request("POST", &format!("http://{}/stick", self.host), &headers, Some(&body), TIMEOUT_MS)?;
        match a.status {
            200 => {}
            // 430: locked after too many of them.
            403 | 430 => {
                self.refused_at.set(Some(host::now()));
                return Err(refused());
            }
            503 => return Err(busy()),
            s => return Err(Error::Unreachable(format!("Rain Bird {}: HTTP {s}", self.host))),
        }
        let v = seal::open(&a.body, &self.password)?;
        match v["error"]["code"].as_i64() {
            Some(-32002) => return Err(busy()),
            Some(-32001) => {
                self.refused_at.set(Some(host::now()));
                return Err(refused());
            }
            _ if v["error"].is_object() => return Err(Error::Unsupported(format!("Rain Bird: {}", v["error"]["message"].as_str().unwrap_or("error")))),
            _ => {}
        }
        Ok(v["result"].clone())
    }

    fn call(&self, method: &str, params: &Value) -> Result<Value> {
        match self.once(method, params) {
            // Its app may be asking it something: once more, a little later.
            Err(Error::Unreachable(m)) if m.contains("occupé") => {
                host::wait(BUSY_MS);
                self.once(method, params)
            }
            r => r,
        }
    }

    /// A command of the controller; `Unsupported` when it says it does not know it.
    fn sip(&self, command: &str, length: u8, answer: &str) -> Result<String> {
        let v = self.call("tunnelSip", &json!({"data": command, "length": length}))?;
        let data = v["data"].as_str().unwrap_or_default().to_uppercase();
        if data.starts_with("00") {
            return Err(Error::Unsupported(format!("Rain Bird: command {} refused", command.get(..2).unwrap_or(command))));
        }
        data.strip_prefix(answer).map(str::to_string).ok_or_else(|| Error::Unreachable(format!("Rain Bird: unexpected answer to {}", command.get(..2).unwrap_or(command))))
    }

    fn mask(&self, model: u16, command: &str, answer: &str) -> Result<Vec<u16>> {
        let mut out = vec![];
        for page in 0..pages(model) {
            let data = self.sip(&format!("{command}{page:02X}"), 2, answer)?;
            out.extend(zones(page, data.get(2..).unwrap_or_default()));
        }
        Ok(out)
    }

    /// Whether the controller has something: only a refusal says no.
    fn has(&self, command: &str, answer: &str) -> Result<bool> {
        match self.sip(command, 1, answer) {
            Ok(_) => Ok(true),
            Err(Error::Unsupported(_)) => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn unit(&self) -> Result<Unit> {
        if let Some(u) = self.unit.borrow().clone() {
            return Ok(u);
        }
        let data = self.sip("02", 1, "82")?;
        let model = data.get(..4).and_then(|m| u16::from_str_radix(m, 16).ok()).unwrap_or(0);
        let u = Unit { model, zones: self.mask(model, "03", "83")?, rain_sensor: self.has("3E", "BE")?, rain_delay: self.has("36", "B6")? };
        *self.unit.borrow_mut() = Some(u.clone());
        Ok(u)
    }

    /// The MAC address of its WiFi module; the serial number, which many leave at zero, otherwise.
    fn identity(&self) -> Option<String> {
        let mac = self.call("getWifiParams", &json!({})).ok().and_then(|v| v["macAddress"].as_str().map(|m| m.replace([':', '-'], "").to_lowercase()));
        mac.filter(|m| !m.is_empty()).or_else(|| self.sip("05", 1, "85").ok().filter(|s| s.chars().any(|c| c != '0'))).map(|i| format!("rainbird-{i}"))
    }
}

impl Driver for RainBird {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
            return Err(Error::Invalid("invalid Rain Bird address".into()));
        }
        let password = secret.and_then(|s| s["password"].as_str().map(str::to_string)).filter(|p| !p.is_empty());
        Ok(RainBird {
            host: host_.to_string(),
            password: password.ok_or_else(|| Error::Invalid("Rain Bird : le mot de passe du programmateur est requis".into()))?,
            minutes: config["duration"].as_i64().unwrap_or(MINUTES).clamp(1, 100),
            unit: RefCell::default(),
            refused_at: Cell::default(),
            ordered: Cell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        *self.unit.borrow_mut() = None;
        let u = self.unit()?;
        let mut devices: Vec<_> = u.zones.iter().map(|z| device(format!("zone{z}"), "generic.switch", &["generic.switch@1"], format!("Arrosage zone {z}"))).collect();
        if u.rain_sensor {
            devices.push(device("rain", "sensor", &["generic.sensor@1"], "Arrosage – pluie détectée"));
        }
        if u.rain_delay {
            devices.push(device("delay", "other", &["generic.number@1"], "Arrosage – pause pluie"));
        }
        Ok(Described { model: format!("Rain Bird {}", model_name(u.model)).trim().to_string(), firmware: None, identity: self.identity(), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let u = self.unit()?;
        let mut active = self.mask(u.model, "3F", "BF")?;
        // For a moment after an order, the controller still tells what it did before.
        if let Some((zone, _)) = self.ordered.get().filter(|(_, at)| host::now() - at < SETTLE_S) {
            active = zone.into_iter().collect();
        }
        let of = |v: Value| v.as_object().cloned().unwrap_or_default();
        let mut out: Vec<(String, State)> = u.zones.iter().map(|z| (format!("zone{z}"), of(json!({"on": active.contains(z)})))).collect();
        if u.rain_sensor {
            let wet = !self.sip("3E", 1, "BE")?.trim_start_matches('0').is_empty();
            out.push(("rain".into(), of(json!({"code": if wet { "yes" } else { "no" }}))));
        }
        if u.rain_delay {
            let days = self.sip("36", 1, "B6")?.get(..4).and_then(|d| i64::from_str_radix(d, 16).ok()).unwrap_or(0);
            out.push(("delay".into(), of(json!({"value": days, "min": 0, "max": 14, "step": 1, "unit": "j"}))));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (trait_name, action) {
            ("generic.switch", "set") => {
                let zone = reference.strip_prefix("zone").and_then(|z| z.parse::<u16>().ok()).filter(|z| self.unit().is_ok_and(|u| u.zones.contains(z)));
                let zone = zone.ok_or_else(|| Error::Invalid(format!("{reference}: unknown zone")))?;
                if params.get("on").and_then(Value::as_bool).unwrap_or(false) {
                    self.sip(&format!("39{zone:04X}{:02X}", self.minutes), 4, "01")?;
                    self.ordered.set(Some((Some(zone), host::now())));
                } else {
                    // The controller only stops everything: not for a zone already stopped, which
                    // would end the watering of another.
                    let u = self.unit()?;
                    let running = match self.ordered.get().filter(|(_, at)| host::now() - at < SETTLE_S) {
                        Some((z, _)) => z == Some(zone),
                        None => self.mask(u.model, "3F", "BF")?.contains(&zone),
                    };
                    if !running {
                        return Ok(());
                    }
                    self.sip("40", 1, "01")?;
                    self.ordered.set(Some((None, host::now())));
                }
            }
            ("generic.number", "set") if reference == "delay" => {
                let days = params.get("value").and_then(Value::as_f64).unwrap_or(0.0).round().clamp(0.0, 14.0) as u16;
                self.sip(&format!("37{days:04X}"), 3, "01")?;
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let u = self.unit()?;
        Ok(json!({"model": format!("{:04x}", u.model), "zones": u.zones, "rain_sensor": u.rain_sensor, "rain_delay": u.rain_delay}))
    }
}

module!(RainBird);
