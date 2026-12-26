//! APsystems micro-inverters on the local network, without an account:
//!
//! * the EZ1 family, plugged into a socket, by the HTTP interface of its « local mode » (port
//!   8050): GET `/getDeviceInfo`, `/getOutputData`, `/getMaxPower`, `/setMaxPower?p=`,
//!   `/getOnOff`, `/setOnOff?status=` (0: on), each answer `{"data", "message": "SUCCESS"}`;
//! * the others (YC600, DS3, QS1, QT2…) behind their gateway, an ECU: see [`ecu`]. It hears them
//!   every five minutes, and gives no energy by panel: it is counted here from their power.

mod ecu;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use modbus::{round, Kept, Stream};
use std::cell::RefCell;

const EZ1_PORT: u16 = 8050;
const ECU_PORT: u16 = 8899;
const TIMEOUT_MS: u32 = 6000;
/// The gateway answers one question a connection, and hangs when asked too often.
const ECU_EVERY_S: i64 = 240;
const ECU_PAUSE_MS: u32 = 2000;
/// Longest time between two readings during which a panel is taken to have given the same power.
const COUNTED_S: i64 = 900;

#[derive(Debug, Clone, PartialEq)]
enum Unit {
    Ez1 { id: String, firmware: Option<String>, min: f64, max: f64 },
    Ecu,
}

pub struct ApSystems {
    host: String,
    tz: chrono_tz::Tz,
    unit: Kept<Unit>,
    last: RefCell<Option<(i64, ecu::Ecu, Vec<ecu::Inverter>)>>,
}

/// Numbers come as numbers or as texts.
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn ez1(host_: &str, path: &str, timeout_ms: u32) -> Result<Value> {
    let (status, v) = host::get_json(&format!("http://{host_}:{EZ1_PORT}/{path}"), timeout_ms)?;
    if status >= 400 || v["message"] != "SUCCESS" {
        return Err(Error::Unreachable(format!("the inverter did not answer /{}", path.split('?').next().unwrap_or(path))));
    }
    Ok(v["data"].clone())
}

/// A question to the gateway, on a connection of its own.
fn ask(host_: &str, question: &str) -> Result<Vec<u8>> {
    Stream::new(&format!("{host_}:{ECU_PORT}"), 0, TIMEOUT_MS).once(question.as_bytes(), &ecu::take)
}

impl ApSystems {
    fn unit(&self) -> Result<Unit> {
        self.unit.get_or(|| match ez1(&self.host, "getDeviceInfo", TIMEOUT_MS) {
            Ok(d) => {
                let id = d["deviceId"].as_str().filter(|id| !id.is_empty()).ok_or_else(|| Error::Invalid("not an APsystems inverter".into()))?.to_string();
                Ok(Unit::Ez1 { id, firmware: d["devVer"].as_str().map(str::to_string), min: number(&d["minPower"]).unwrap_or(30.0), max: number(&d["maxPower"]).unwrap_or(800.0) })
            }
            Err(_) => self
                .gateway()
                .map(|_| Unit::Ecu)
                .map_err(|_| Error::Unreachable("no APsystems inverter answers: turn on the local mode of an EZ1 in its app, or give the address of the gateway (ECU)".into())),
        })
    }

    /// What the gateway says, asked again when it may have news.
    fn gateway(&self) -> Result<(ecu::Ecu, Vec<ecu::Inverter>)> {
        let now = host::now();
        if let Some((at, e, list)) = self.last.borrow().as_ref() {
            if (now - at).abs() < ECU_EVERY_S {
                return Ok((e.clone(), list.clone()));
            }
        }
        let e = ecu::ecu(&ask(&self.host, ecu::ECU_QUERY)?)?;
        host::wait(ECU_PAUSE_MS);
        let list = ecu::inverters(&ask(&self.host, &ecu::inverter_query(&e.id))?)?;
        self.last.replace(Some((now, e.clone(), list.clone())));
        Ok((e, list))
    }

    /// The energy of each panel today (kWh), from the power it had since the last reading. Kept in
    /// the store: `{"day", "at", "panels": {reference: [kWh, W]}}`.
    fn counted(&self, panels: &[(String, f64)]) -> Vec<f64> {
        let now = host::now();
        let day = chrono::DateTime::from_timestamp(now, 0).map(|t| t.with_timezone(&self.tz).date_naive().to_string()).unwrap_or_default();
        let kept: Value = host::store_get("counted").and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let same_day = kept["day"] == json!(day);
        let elapsed = now - kept["at"].as_i64().unwrap_or(now);
        let hours = if (0..=COUNTED_S).contains(&elapsed) { elapsed as f64 / 3600.0 } else { 0.0 };
        let mut next = serde_json::Map::new();
        let mut out = vec![];
        for (reference, watts) in panels {
            let before = &kept["panels"][reference];
            let had = before[0].as_f64().filter(|_| same_day).unwrap_or(0.0);
            let kwh = if same_day { had + (before[1].as_f64().unwrap_or(0.0) + watts) / 2.0 * hours / 1000.0 } else { 0.0 };
            next.insert(reference.clone(), json!([kwh, watts]));
            out.push(round(kwh, 3));
        }
        if elapsed != 0 || !same_day {
            host::store_set("counted", Some(json!({"day": day, "at": now, "panels": next}).to_string().as_bytes()));
        }
        out
    }
}

fn panel(power: f64, today: f64, inverter: &str, port: usize) -> State {
    let mut s = State::new();
    s.insert("power".into(), json!(power));
    s.insert("energy_today".into(), json!(today));
    s.insert("inverter".into(), json!(inverter));
    s.insert("port".into(), json!(port));
    s
}

fn panel_reference(uid: &str, port: usize) -> String {
    format!("pv:{uid}:{port}")
}

impl Driver for ApSystems {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(ApSystems {
            host: modbus::host_of(&config)?,
            tz: config["timezone"].as_str().and_then(|t| t.parse().ok()).unwrap_or(chrono_tz::Europe::Paris),
            unit: Kept::default(),
            last: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let inverter = |name: String| device("inverter", "solar.inverter", &["energy.power@1", "solar.inverter@1"], name);
        match self.unit()? {
            Unit::Ez1 { id, firmware, .. } => Ok(Described {
                model: "APsystems EZ1".into(),
                firmware,
                identity: Some(id),
                devices: vec![
                    inverter("APsystems EZ1".into()),
                    device("pv:1", "solar.panel", &["solar.panel@1"], "Panneau 1"),
                    device("pv:2", "solar.panel", &["solar.panel@1"], "Panneau 2"),
                    device("on", "other", &["generic.switch@1"], "Production"),
                    device("max_power", "generic.number", &["generic.number@1"], "Puissance maximale"),
                ],
            }),
            Unit::Ecu => {
                let (e, list) = self.gateway()?;
                let model = format!("APsystems {}", ecu::ecu_model(&e.id));
                let mut devices = vec![inverter(model.clone())];
                for i in &list {
                    let short = &i.uid[i.uid.len() - 4..];
                    for port in 1..=i.panels.len() {
                        devices.push(device(panel_reference(&i.uid, port), "solar.panel", &["solar.panel@1"], format!("Panneau {port} ({} {short})", ecu::inverter_model(&i.uid))));
                    }
                }
                Ok(Described { model, firmware: e.firmware, identity: Some(e.id), devices })
            }
        }
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = vec![];
        let mut s = State::new();
        match self.unit()? {
            Unit::Ez1 { min, max, .. } => {
                let d = ez1(&self.host, "getOutputData", TIMEOUT_MS)?;
                let at = |k: &str| number(&d[k]).unwrap_or(0.0);
                s.insert("power".into(), json!(round(at("p1") + at("p2"), 1)));
                s.insert("energy_today".into(), json!(round(at("e1") + at("e2"), 3)));
                s.insert("energy_total".into(), json!(round(at("te1") + at("te2"), 3)));
                s.insert("panels".into(), json!(2));
                out.push(("inverter".into(), s));
                for port in 1..=2usize {
                    let mut p = panel(at(&format!("p{port}")), round(at(&format!("e{port}")), 3), "inverter", port);
                    p.insert("energy_total".into(), json!(round(at(&format!("te{port}")), 3)));
                    out.push((format!("pv:{port}"), p));
                }
                let on = number(&ez1(&self.host, "getOnOff", TIMEOUT_MS)?["status"]) == Some(0.0);
                out.push(("on".into(), State::from_iter([("on".to_string(), json!(on))])));
                let limit = number(&ez1(&self.host, "getMaxPower", TIMEOUT_MS)?["maxPower"]).unwrap_or(max);
                let mut n = State::new();
                for (k, v) in [("value", json!(limit)), ("min", json!(min)), ("max", json!(max)), ("step", json!(10)), ("unit", json!("W"))] {
                    n.insert(k.into(), v);
                }
                out.push(("max_power".into(), n));
            }
            Unit::Ecu => {
                let (e, list) = self.gateway()?;
                s.insert("power".into(), json!(e.power));
                s.insert("energy_today".into(), json!(e.today));
                s.insert("energy_total".into(), json!(e.total));
                s.insert("panels".into(), json!(list.iter().map(|i| i.panels.len()).sum::<usize>()));
                if let Some(first) = list.iter().find(|i| i.online) {
                    s.insert("frequency".into(), json!(first.frequency));
                    s.insert("voltage".into(), json!(first.voltage));
                }
                // The hottest, which tells a trouble first.
                if let Some(t) = list.iter().filter_map(|i| i.temperature).reduce(f64::max) {
                    s.insert("temperature".into(), json!(t));
                }
                out.push(("inverter".into(), s));
                let powers: Vec<(String, f64)> =
                    list.iter().flat_map(|i| i.panels.iter().enumerate().map(|(n, w)| (panel_reference(&i.uid, n + 1), if i.online { *w } else { 0.0 }))).collect();
                let today = self.counted(&powers);
                let ports = list.iter().flat_map(|i| 1..=i.panels.len());
                for (((reference, watts), kwh), port) in powers.into_iter().zip(today).zip(ports) {
                    out.push((reference, panel(watts, kwh, "inverter", port)));
                }
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let Unit::Ez1 { min, max, .. } = self.unit()? else { return Err(Error::Unsupported("the gateway of APsystems only tells what is produced".into())) };
        let path = match (reference, trait_name, action) {
            ("on", "generic.switch", "set") => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` expected".into()))?;
                format!("setOnOff?status={}", u8::from(!on))
            }
            ("max_power", "generic.number", "set") => {
                let watts = params.get("value").and_then(Value::as_f64).filter(|w| (min..=max).contains(w)).ok_or_else(|| Error::Invalid(format!("from {min} to {max} W")))?;
                format!("setMaxPower?p={}", watts.round())
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        };
        ez1(&self.host, &path, TIMEOUT_MS).map(|_| ())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let h = host_.split(':').next().unwrap_or(host_);
        if let Ok(d) = ez1(h, "getDeviceInfo", 2_000) {
            let id = d["deviceId"].as_str()?.to_string();
            return Some(Found { model: "APsystems EZ1".into(), firmware: d["devVer"].as_str().map(str::to_string), device_id: Some(id), ..Found::default() });
        }
        let answer = Stream::new(&format!("{h}:{ECU_PORT}"), 0, 2_500).once(ecu::ECU_QUERY.as_bytes(), &ecu::take).ok()?;
        let e = ecu::ecu(&answer).ok()?;
        Some(Found { model: format!("APsystems {}", ecu::ecu_model(&e.id)), firmware: e.firmware, device_id: Some(e.id), ..Found::default() })
    }
}

module!(ApSystems);
