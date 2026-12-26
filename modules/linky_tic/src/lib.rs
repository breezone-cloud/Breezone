//! The Linky meter by its customer output (TIC), without Enedis: a reader puts what it says on the
//! network, byte for byte, over TCP (ser2net, an ESP8266 or ESP32 with a serial bridge…).
//!
//! Two forms, told apart by themselves: the « historical » one (1200 baud, groups `LF label SP
//! value SP checksum CR`) and the « standard » one (9600 baud, groups `LF label HT [date HT] value
//! HT checksum CR`), the frames between STX (2) and ETX (3). Seven bits and a parity one, which
//! some readers leave: it is dropped.

mod frame;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Result, State, Value};
use frame::{Frames, Meter};
use std::cell::{Cell, RefCell};

const DEFAULT_PORT: u16 = 2000;
/// The longest frame (standard, three phases) takes about two seconds, the pause between two too.
const FIRST_S: i64 = 15;
const SILENT_S: i64 = 60;

pub struct LinkyTic {
    url: String,
    socket: Cell<Option<u32>>,
    frames: RefCell<Frames>,
    last: RefCell<Option<(i64, Meter)>>,
}

impl LinkyTic {
    fn feed(&self, data: &[u8]) {
        if let Some(m) = self.frames.borrow_mut().feed(data) {
            self.last.replace(Some((host::now(), m)));
        }
    }

    fn close(&self) {
        if let Some(s) = self.socket.take() {
            host::unsubscribe(s);
        }
        self.frames.replace(Frames::default());
    }

    /// The last frame, awaited the first time and after a silence.
    fn meter(&self) -> Result<Meter> {
        let now = host::now();
        if let Some((_, m)) = self.last.borrow().as_ref().filter(|(at, _)| now - at < SILENT_S) {
            return Ok(m.clone());
        }
        self.last.replace(None);
        self.close();
        let s = host::subscribe(&self.url)?;
        self.socket.set(Some(s));
        let mut heard = false;
        while host::now() - now <= FIRST_S {
            let Ok(data) = host::receive(s, FIRST_S as u32 * 1000) else { break };
            heard |= !data.is_empty();
            self.feed(&data);
            if let Some((_, m)) = self.last.borrow().as_ref() {
                return Ok(m.clone());
            }
        }
        self.close();
        Err(Error::Unreachable(if heard {
            "what the reader sends is not read: check its speed (1200 baud in historical mode, 9600 in standard mode)".into()
        } else {
            "the reader says nothing: check its port, and its wires on I1 and I2 of the meter".into()
        }))
    }
}

/// The devices of a meter and their states.
fn devices(m: &Meter) -> Vec<(&'static str, &'static str, &'static [&'static str], &'static str, State)> {
    let mut s = State::new();
    s.insert("power".into(), json!(m.power));
    for (k, w) in ["power_a", "power_b", "power_c"].iter().zip(&m.phases) {
        s.insert((*k).into(), json!(w));
    }
    s.insert("energy_in".into(), json!(m.taken));
    if let Some(e) = m.given {
        s.insert("energy_out".into(), json!(e));
    }
    if let Some(v) = m.voltage {
        s.insert("voltage".into(), json!(v));
    }
    let mut out: Vec<(&'static str, &'static str, &'static [&'static str], &'static str, State)> =
        vec![("meter", "energy.meter", &["energy.power@1", "energy.meter@1"], "Compteur Linky", s)];
    let mut text = |reference: &'static str, name: &'static str, value: &Option<String>| {
        if let Some(v) = value {
            out.push((reference, "sensor", &["generic.sensor@1"], name, State::from_iter([("text".to_string(), json!(v))])));
        }
    };
    text("tariff", "Tarif en cours", &m.tariff);
    text("today", "Couleur du jour", &m.today);
    text("tomorrow", "Couleur de demain", &m.tomorrow);
    if let Some(kva) = m.subscribed {
        out.push(("subscribed", "sensor", &["generic.sensor@1"], "Puissance souscrite", State::from_iter([("value".to_string(), json!(kva)), ("unit".to_string(), json!("kVA"))])));
    }
    out
}

impl Driver for LinkyTic {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let port = modbus::port_of(&config)?.unwrap_or(DEFAULT_PORT);
        Ok(LinkyTic { url: format!("tcp://{}:{port}", modbus::host_of(&config)?), socket: Cell::new(None), frames: RefCell::default(), last: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let m = self.meter()?;
        let devices = devices(&m).into_iter().map(|(reference, kind, traits, name, _)| device(reference, kind, traits, name)).collect();
        let mode = if m.standard { "standard" } else { "historique" };
        Ok(Described { model: format!("Linky (TIC {mode})"), firmware: None, identity: m.id.map(|i| format!("linky-{i}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(devices(&self.meter()?).into_iter().map(|(reference, .., s)| (reference.to_string(), s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.socket.get() == Some(subscription) {
            self.feed(data);
        }
        Ok(())
    }

    fn close(&self) {
        LinkyTic::close(self);
    }
}

module!(LinkyTic);
