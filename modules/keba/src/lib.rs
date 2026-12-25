//! KEBA KeContact P20 and P30 chargers, and the BMW wallboxes KEBA makes, on the local network:
//! their UDP protocol, as `keba-kecontact` (Home Assistant) speaks it. The charger answers on the
//! port 7090 of the server. The UDP functions are turned on by a DIP switch (DSW1.3) of the charger.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Result, State, Value};
use std::cell::{Cell, RefCell};
use std::net::Ipv4Addr;

const PORT: u16 = 7090;
const REFERENCE: &str = "charger";
const ANSWER_MS: u32 = 2_000;
/// What the charger needs between two messages.
const PAUSE_MS: u32 = 100;
/// What other chargers say on the same port, before giving up.
const OTHERS_AT_MOST: usize = 40;

pub struct Keba {
    ip: Ipv4Addr,
    serial: Option<String>,
    listen: Cell<Option<u32>>,
    link: Cell<Option<u32>>,
    /// Since when a car is plugged in, seen from here.
    since: RefCell<Option<i64>>,
}

/// Numbers come as numbers, or as texts on some firmwares.
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn text(v: &Value) -> String {
    v.as_str().map(|s| s.trim().to_string()).or_else(|| v.as_i64().map(|n| n.to_string())).unwrap_or_default()
}

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    (v * f).round() / f
}

impl Keba {
    fn opened(&self) -> Result<(u32, u32)> {
        if self.listen.get().is_none() {
            self.listen.set(Some(host::listen_udp(PORT)?));
        }
        if self.link.get().is_none() {
            self.link.set(Some(host::udp(&format!("udp://{}:{PORT}", self.ip))?));
        }
        Ok((self.listen.get().unwrap_or_default(), self.link.get().unwrap_or_default()))
    }

    /// Sends `message` and waits for what `wanted` accepts among what this charger says.
    fn ask<T>(&self, message: &str, wanted: impl Fn(&str) -> Option<T>) -> Result<T> {
        let (listen, link) = self.opened()?;
        host::send(link, message.as_bytes())?;
        for _ in 0..OTHERS_AT_MOST {
            let Ok(datagram) = host::receive(listen, ANSWER_MS) else { break };
            let said = host::heard(&datagram).filter(|(from, _)| *from == self.ip).map(|(_, body)| String::from_utf8_lossy(body).into_owned());
            if let Some(answer) = said.as_deref().and_then(&wanted) {
                host::wait(PAUSE_MS);
                return Ok(answer);
            }
        }
        Err(Error::Unreachable(format!("la borne KEBA {} ne répond pas : activez ses fonctions UDP (interrupteur DSW1.3 sur ON) et vérifiez son adresse", self.ip)))
    }

    fn report(&self, n: i64) -> Result<Value> {
        self.ask(&format!("report {n}"), |said| {
            let v: Value = serde_json::from_str(said).ok()?;
            (number(&v["ID"]) == Some(n as f64)).then_some(v)
        })
    }

    fn order(&self, message: &str) -> Result<()> {
        let done = self.ask(message, |said| if said.contains("TCH-OK") { Some(true) } else { said.contains("TCH-ERR").then_some(false) })?;
        if done {
            Ok(())
        } else {
            Err(Error::Invalid("la borne KEBA refuse cette commande".into()))
        }
    }

    fn state(&self) -> Result<State> {
        let (status, meter) = (self.report(2)?, self.report(3)?);
        let at = |v: &Value, k: &str| number(&v[k]).unwrap_or(0.0);
        let plug = at(&status, "Plug") as i64;
        let vehicle = plug >= 5;
        let mut since = self.since.borrow_mut();
        *since = if vehicle { since.or_else(|| Some(host::now())) } else { None };
        let mut s = State::new();
        s.insert(
            "status".into(),
            json!(match at(&status, "State") as i64 {
                4 => "fault",
                3 => "charging",
                _ if vehicle => "plugged",
                _ => "available",
            }),
        );
        s.insert("vehicle".into(), json!(vehicle));
        s.insert("paused".into(), json!(status.get("Enable user").and_then(number) == Some(0.0)));
        // The cable, held in the charger.
        s.insert("locked".into(), json!(matches!(plug, 3 | 7)));
        // Tenths of Wh.
        s.insert("session_energy".into(), json!(round(at(&meter, "E pres") / 10_000.0, 2)));
        s.insert("session_secs".into(), json!(since.map_or(0, |t| (host::now() - t).max(0))));
        let user = (at(&status, "Curr user") / 1000.0).round() as i64;
        if user > 0 {
            s.insert("limit".into(), json!(user));
        }
        s.insert("limit_min".into(), json!(6));
        let hardware = [at(&status, "Curr HW"), 32_000.0].into_iter().find(|a| *a >= 6000.0).unwrap_or(32_000.0);
        s.insert("limit_max".into(), json!((hardware / 1000.0).round() as i64));
        s.insert("power".into(), json!(round(at(&meter, "P") / 1000.0, 0)));
        if at(&meter, "U1") > 0.0 {
            s.insert("voltage".into(), json!(at(&meter, "U1")));
        }
        let currents: Vec<f64> = ["I1", "I2", "I3"].iter().map(|k| at(&meter, k) / 1000.0).filter(|a| *a > 0.5).collect();
        if !currents.is_empty() {
            s.insert("phases".into(), json!(currents.len()));
        }
        if let [a] = currents[..] {
            s.insert("current".into(), json!(round(a, 1)));
        }
        s.insert("energy_in".into(), json!(round(at(&meter, "E total") / 10_000.0, 3)));
        Ok(s)
    }
}

impl Driver for Keba {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let ip = config["host"].as_str().and_then(|h| h.trim().parse().ok()).ok_or_else(|| Error::Invalid("give the IP address of the charger".into()))?;
        Ok(Keba {
            ip,
            serial: config["device_id"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
            listen: Cell::new(None),
            link: Cell::new(None),
            since: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let v = self.report(1)?;
        let serial = text(&v["Serial"]);
        if let Some(expected) = self.serial.as_ref().filter(|e| **e != serial) {
            return Err(Error::Unreachable(format!("{} is now another charger ({serial}, not {expected}): give its new address", self.ip)));
        }
        // "KC-P30-EC240422-E00": maker, model, version.
        let product = text(&v["Product"]);
        let parts: Vec<&str> = product.split('-').collect();
        let model = match parts[..] {
            ["BMW", ..] => "BMW Wallbox".to_string(),
            [_, model, ..] => format!("KEBA KeContact {model}"),
            _ => "KEBA KeContact".into(),
        };
        Ok(Described {
            model: model.clone(),
            firmware: Some(text(&v["Firmware"])).filter(|f| !f.is_empty()),
            identity: (!serial.is_empty()).then(|| format!("keba-{serial}")),
            devices: vec![device(REFERENCE, "ev.charger", &["ev.charger@1", "energy.power@1", "energy.meter@1"], model)],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(vec![(REFERENCE.into(), self.state()?)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let limit = params.get("limit").and_then(Value::as_i64).map(|a| format!("curr {}", a.clamp(6, 32) * 1000));
        match (trait_name, action) {
            ("ev.charger", "set_limit") => self.order(&limit.ok_or_else(|| Error::Invalid("`limit` is required".into()))?)?,
            ("ev.charger", "start") => {
                if let Some(l) = limit {
                    self.order(&l)?;
                }
                // Tenths of Wh; 0 lifts the goal of a charge before.
                let goal = params.get("energy").and_then(Value::as_f64).filter(|e| *e > 0.0).unwrap_or(0.0);
                self.order(&format!("setenergy {}", (goal * 10_000.0).round() as i64))?;
                self.order("ena 1")?;
            }
            ("ev.charger", "stop") => {
                self.order("ena 0")?;
                // The charger takes no other message right after it.
                host::wait(2_000);
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }
}

module!(Keba);
