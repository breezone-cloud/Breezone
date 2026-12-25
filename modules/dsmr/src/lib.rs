//! Dutch, Belgian and Luxembourg smart meters (DSMR, ESMR): the telegrams of their P1 port, given
//! as they come by a network reader (SlimmeLezer, ser2net…) over TCP. One each second or each ten
//! seconds; the last whole one, its CRC right, is what is read.
//!
//! In Luxembourg the telegrams are encrypted (AES-128-GCM, the key given by the network operator).

mod telegram;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, State, Value};
use std::cell::{Cell, RefCell};
use telegram::{Meter, Telegrams};

const DEFAULT_PORT: u64 = 23;
/// How long a telegram is awaited: they come every 10 s at most.
const FIRST_S: i64 = 15;
/// A reader that has said nothing for this long is opened again.
const SILENT_S: i64 = 60;

pub struct Dsmr {
    url: String,
    socket: Cell<Option<u32>>,
    stream: RefCell<Telegrams>,
    last: RefCell<Option<(i64, Meter)>>,
}

impl Dsmr {
    fn feed(&self, data: &[u8]) -> Result<()> {
        if let Some(m) = self.stream.borrow_mut().feed(data)? {
            *self.last.borrow_mut() = Some((host::now(), m));
        }
        Ok(())
    }

    fn close(&self) {
        if let Some(s) = self.socket.take() {
            host::unsubscribe(s);
        }
        self.stream.borrow_mut().clear();
    }

    /// The last telegram, awaited the first time and after a silence.
    fn meter(&self) -> Result<Meter> {
        let now = host::now();
        if let Some((_, m)) = self.last.borrow().as_ref().filter(|(at, _)| now - at < SILENT_S) {
            return Ok(m.clone());
        }
        self.last.replace(None);
        self.close();
        let s = host::subscribe(&self.url)?;
        self.socket.set(Some(s));
        while host::now() - now <= FIRST_S {
            let data = host::receive(s, FIRST_S as u32 * 1000).inspect_err(|_| self.close());
            let Ok(data) = data else { break };
            self.feed(&data)?;
            if let Some((_, m)) = self.last.borrow().as_ref() {
                return Ok(m.clone());
            }
        }
        Err(Error::Unreachable("le lecteur P1 n'envoie aucun relevé : vérifiez son port et le câble du compteur".into()))
    }
}

/// What is measured, by device.
fn states(m: &Meter) -> Vec<(String, State)> {
    let mut s = State::new();
    s.insert("power".into(), json!(m.power));
    s.insert("energy_in".into(), json!(m.taken));
    s.insert("energy_out".into(), json!(m.given));
    let phases = m.phases.iter().filter(|p| p.is_some()).count();
    for (p, key) in m.phases.iter().zip(["power_a", "power_b", "power_c"]) {
        if let Some(w) = p.filter(|_| phases > 1) {
            s.insert(key.into(), json!(w));
        }
    }
    if let Some(v) = m.voltage {
        s.insert("voltage".into(), json!(v));
    }
    let mut out = vec![("meter".to_string(), s)];
    for (kind, v) in &m.volumes {
        let mut s = State::new();
        s.insert("value".into(), json!(v));
        s.insert("unit".into(), json!("m³"));
        out.push((kind.to_string(), s));
    }
    out
}

impl Driver for Dsmr {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default();
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
            return Err(Error::Invalid("invalid address of the P1 reader".into()));
        }
        let port = config["port"].as_u64().or_else(|| config["port"].as_str()?.trim().parse().ok()).unwrap_or(DEFAULT_PORT);
        let key = secret.as_ref().and_then(|s| s["key"].as_str()).map(str::trim).filter(|k| !k.is_empty()).map(telegram::key).transpose()?;
        Ok(Dsmr { url: format!("tcp://{host_}:{port}"), socket: Cell::new(None), stream: RefCell::new(Telegrams::new(key)), last: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let m = self.meter()?;
        let mut devices = vec![device("meter", "energy.meter", &["energy.power@1", "energy.meter@1"], "Compteur électrique")];
        for (kind, _) in &m.volumes {
            devices.push(device(*kind, "sensor", &["generic.sensor@1"], if *kind == "gas" { "Compteur de gaz" } else { "Compteur d'eau" }));
        }
        Ok(Described { model: m.model, firmware: None, identity: m.id.map(|i| format!("dsmr-{i}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(states(&self.meter()?))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.socket.get() == Some(subscription) {
            self.feed(data)?;
        }
        Ok(())
    }

    fn close(&self) {
        Dsmr::close(self);
    }
}

module!(Dsmr);
