//! Intex PureSpa inflatable spas on the local network, as `aio-intex-spa` (used by Home Assistant)
//! speaks to their Wi-Fi module: one line of JSON each way, on TCP 8990.
//!
//!   {"data": "8888060FEE0F01…", "sid": "…", "type": 1} → {"sid", "result": "ok", "type": 2, "data": "FFFF110F01…"}
//!
//! `data` is hexadecimal and ends with a checksum. Every order but the temperature is a press on a
//! button, which turns on or off: the state is read first, never guessed.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, ReadUntil, Result, State, Value};
use std::cell::Cell;

const PORT: u16 = 8990;
const TIMEOUT_MS: u32 = 8_000;
const STATUS: &str = "8888060FEE0F01";
const TARGET: &str = "8888050F0C";
const COMMAND: u8 = 1;
const INFO: u8 = 3;
/// Above, the byte of the water temperature is an error code (+ 100).
const FIRST_ERROR: u8 = 181;
/// Below, the spa is set in °C: it has no other mark of its unit.
const MAX_CELSIUS: u8 = 40;

/// The buttons: reference, name, order, bit of the state.
const BUTTONS: [(&str, &str, &str, u8); 5] = [
    ("power", "Spa", "8888060F014000", 0),
    ("filter", "Spa – filtration", "8888060F010004", 1),
    ("jets", "Spa – jets", "8888060F011000", 3),
    ("bubbles", "Spa – bulles", "8888060F010400", 4),
    ("sanitizer", "Spa – désinfection", "8888060F010001", 5),
];
const HEATER: (&str, u8) = ("8888060F010010", 2);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Spa {
    buttons: u8,
    water: u8,
    target: u8,
}

impl Spa {
    /// The places are counted from the end of the answer.
    fn parse(hex: &str) -> Option<Spa> {
        let hex = hex.trim();
        if hex.len() < 28 || !hex.len().is_multiple_of(2) || !hex.is_ascii() {
            return None;
        }
        let bytes = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16)).collect::<std::result::Result<Vec<u8>, _>>().ok()?;
        let from_end = |n: usize| bytes[bytes.len() - 1 - n];
        Some(Spa { buttons: from_end(13), water: from_end(11), target: from_end(3) })
    }

    fn is(&self, bit: u8) -> bool {
        self.buttons >> bit & 1 == 1
    }

    fn celsius(&self, t: u8) -> f64 {
        if self.target <= MAX_CELSIUS {
            f64::from(t)
        } else {
            ((f64::from(t) - 32.0) / 1.8 * 10.0).round() / 10.0
        }
    }

    fn water(&self) -> Option<f64> {
        (self.water < FIRST_ERROR).then(|| self.celsius(self.water))
    }

    fn error(&self) -> Option<String> {
        (self.water >= FIRST_ERROR).then(|| format!("E{}", self.water - 100))
    }
}

fn with_checksum(data: &str) -> String {
    let sum: i64 = (0..data.len()).step_by(2).filter_map(|i| i64::from_str_radix(data.get(i..i + 2)?, 16).ok()).sum();
    let left = (0xFF - sum).rem_euclid(0xFF);
    format!("{data}{:02X}", if left == 0 { 0xFF } else { left })
}

pub struct IntexSpa {
    host: String,
    sid: Cell<i64>,
}

impl IntexSpa {
    fn ask(&self, data: &str, kind: u8) -> Result<Value> {
        // Its own number each time, checked in the answer.
        let sid = (host::now() * 10).max(self.sid.get() + 1);
        self.sid.set(sid);
        let sid = sid.to_string();
        let line = format!("{}\n", json!({"data": if data.is_empty() { String::new() } else { with_checksum(data) }, "sid": sid, "type": kind}));
        let raw = host::exchange(&format!("tcp://{}:{PORT}", self.host), line.as_bytes(), ReadUntil::Idle(500), TIMEOUT_MS)?;
        let read = |l: &[u8]| serde_json::from_slice::<Value>(l).ok();
        let v = raw
            .split(|b| *b == b'\n')
            .filter_map(read)
            .find(|v| v["sid"].as_str().map(str::to_string).or_else(|| v["sid"].as_i64().map(|n| n.to_string())).as_deref() == Some(sid.as_str()));
        let v = v.ok_or_else(|| Error::Unreachable("le spa Intex ne répond pas : vérifiez son Wi-Fi et son adresse".into()))?;
        if v["result"] != "ok" {
            return Err(Error::Unreachable(format!("Intex: {}", v["result"])));
        }
        Ok(v["data"].clone())
    }

    fn status(&self) -> Result<Spa> {
        let v = self.ask(STATUS, COMMAND)?;
        v.as_str().and_then(Spa::parse).ok_or_else(|| Error::Unreachable("Intex: unreadable state".into()))
    }

    /// Presses a button only when it is not already so.
    fn press(&self, spa: &Spa, order: &str, bit: u8, on: bool) -> Result<()> {
        if spa.is(bit) == on {
            return Ok(());
        }
        self.ask(order, COMMAND).map(|_| ())
    }

    /// The other buttons do nothing on a spa that is off.
    fn awake(&self, on: bool) -> Result<Spa> {
        let spa = self.status()?;
        if on && !spa.is(0) {
            self.ask(BUTTONS[0].2, COMMAND)?;
            return self.status();
        }
        Ok(spa)
    }
}

impl Driver for IntexSpa {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let h = config["host"].as_str().map(str::trim).unwrap_or_default();
        if h.is_empty() || !h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
            return Err(Error::Invalid("invalid address".into()));
        }
        Ok(IntexSpa { host: h.to_string(), sid: Cell::new(0) })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.ask("", INFO)?;
        // The description is itself a text of JSON.
        let info: Value = info.as_str().and_then(|s| serde_json::from_str(s).ok()).unwrap_or(info);
        let mut devices = vec![device("water", "climate.zone", &["climate.zone@1"], "Spa – chauffage")];
        devices.extend(BUTTONS.iter().map(|(id, name, ..)| device(*id, "generic.switch", &["generic.switch@1"], *name)));
        devices.push(device("error", "sensor", &["generic.sensor@1"], "Spa – erreur"));
        Ok(Described { model: "Intex PureSpa".into(), firmware: None, identity: info["uid"].as_str().filter(|u| !u.is_empty()).map(|u| format!("intex-{u}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let spa = self.status()?;
        let target = spa.celsius(spa.target);
        let heating = spa.is(HEATER.1);
        let mut zone = State::new();
        zone.insert("on".into(), json!(heating));
        zone.insert("setpoint".into(), json!(target));
        zone.insert("mode".into(), json!(if heating { "heating" } else { "stop" }));
        let water = spa.water();
        zone.insert("demand".into(), json!(heating && water.is_some_and(|w| w < target)));
        if let Some(w) = water {
            zone.insert("room_temp".into(), json!(w));
        }
        let mut out = vec![("water".to_string(), zone)];
        out.extend(BUTTONS.iter().map(|(id, _, _, bit)| ((*id).to_string(), State::from_iter([("on".to_string(), json!(spa.is(*bit)))]))));
        out.push(("error".into(), State::from_iter([("text".to_string(), json!(spa.error().unwrap_or_else(|| "–".into())))])));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if action != "set" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let on = params.get("on").and_then(Value::as_bool);
        if reference == "water" {
            let on = on.or_else(|| match params.get("mode").and_then(Value::as_str) {
                Some("heating") => Some(true),
                Some("stop") => Some(false),
                _ => None,
            });
            let target = params.get("setpoint").and_then(Value::as_f64);
            let spa = self.awake(on == Some(true))?;
            if let Some(t) = target {
                let asked = if spa.target <= MAX_CELSIUS { t.clamp(10.0, 40.0) } else { (t * 1.8 + 32.0).clamp(50.0, 104.0) };
                self.ask(&format!("{TARGET}{:02X}", asked.round() as u8), COMMAND)?;
            }
            if let Some(on) = on {
                self.press(&spa, HEATER.0, HEATER.1, on)?;
            }
            if on.is_none() && target.is_none() {
                return Err(Error::Invalid("nothing to change".into()));
            }
        } else {
            let (_, _, order, bit) = BUTTONS.iter().find(|(id, ..)| *id == reference).ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
            let on = on.ok_or_else(|| Error::Invalid("nothing to change".into()))?;
            let spa = self.awake(on && *bit != 0)?;
            self.press(&spa, order, *bit, on)?;
        }
        host::changed();
        Ok(())
    }
}

module!(IntexSpa);
