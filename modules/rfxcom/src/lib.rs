//! RFXCOM RFXtrx433 (E, XL): the sensors, detectors and remotes heard on 433 MHz, the Somfy RTS
//! shutters and the receivers of the Chacon DiO kind it drives. Its serial port (38400 baud) is
//! put on the network over TCP (ser2net, an ESP bridge…).
//!
//! What is heard once may be noise: an emitter shows from its second packet. A receiver never
//! answers: it is named in the configuration, its address comes from its name, and a button makes
//! it learn it.

mod heard;
mod packet;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, DeviceInfo, Driver, Error, Result, State, Value};
use heard::{Heard, Said};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const DEFAULT_PORT: i64 = 10_001;
const ANSWER_S: i64 = 5;
/// It is asked how it is this often: a lost serial line says nothing.
const STATUS_S: i64 = 300;
/// A sensor speaks every minute or so.
const SILENT_S: i64 = 2 * 3600;
/// Detectors rarely tell that it is over.
const OVER_S: i64 = 180;
const KEEP_S: i64 = 600;
const KEPT: &str = "heard";

const REMOTE: &[&str] = &["button@1"];

/// An emitter, as kept between two starts.
#[derive(Default, Clone)]
struct Emitter {
    kind: String,
    traits: Vec<String>,
    name: String,
    state: State,
    /// The buttons a remote was heard with, in the order they came.
    buttons: Vec<String>,
    at: i64,
    times: u32,
}

impl Emitter {
    fn to_json(&self) -> Value {
        json!({"kind": self.kind, "traits": self.traits, "name": self.name, "state": self.state, "buttons": self.buttons, "at": self.at})
    }

    fn from_json(v: &Value) -> Option<Emitter> {
        let words = |k: &str| v[k].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        Some(Emitter {
            kind: v["kind"].as_str()?.into(),
            traits: words("traits"),
            name: v["name"].as_str()?.into(),
            state: v["state"].as_object()?.clone().into_iter().collect(),
            buttons: words("buttons"),
            at: v["at"].as_i64()?,
            times: 2,
        })
    }

    fn state(&self, now: i64) -> Option<State> {
        let mut s = self.state.clone();
        match self.kind.as_str() {
            "sensor.motion" | "sensor.smoke" if now - self.at > OVER_S => {
                let field = if self.kind == "sensor.smoke" { "smoke" } else { "motion" };
                s.insert(field.into(), json!(false));
            }
            "button" => {
                s.insert("buttons".into(), json!(self.buttons.len()));
                s.insert("labels".into(), json!(self.buttons));
            }
            "sensor" | "energy.meter" if now - self.at > SILENT_S => return None,
            _ => {}
        }
        Some(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sort {
    Shutter,
    Plug,
    Light,
}

struct Receiver {
    sort: Sort,
    name: String,
    id: u32,
}

/// The same name always gives the same address: a receiver stays paired whatever is lost here.
fn address(name: &str, bits: u32) -> u32 {
    let hash = name.to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    ((hash ^ hash >> 32) as u32 & ((1 << bits) - 1)).max(1)
}

impl Receiver {
    fn reference(&self) -> String {
        format!("{}-{:X}", if self.sort == Sort::Shutter { "rts" } else { "dio" }, self.id)
    }

    fn device(&self) -> DeviceInfo {
        let (kind, name): (_, &[&str]) = match self.sort {
            Sort::Shutter => ("shutter", &["cover.position@1"]),
            Sort::Plug => ("switch.relay", &["switch.relay@1"]),
            Sort::Light => ("light", &["light@1"]),
        };
        device(self.reference(), kind, name, self.name.clone())
    }
}

fn receivers(config: &Value) -> Vec<Receiver> {
    let mut out: Vec<Receiver> = vec![];
    for (field, sort) in [("shutters", Sort::Shutter), ("plugs", Sort::Plug), ("lights", Sort::Light)] {
        for name in config[field].as_str().unwrap_or_default().split([',', ';', '\n']).map(str::trim).filter(|n| !n.is_empty()) {
            let r = Receiver { sort, name: name.into(), id: address(name, if sort == Sort::Shutter { 20 } else { 26 }) };
            if out.iter().all(|o| o.reference() != r.reference()) {
                out.push(r);
            }
        }
    }
    out
}

pub struct Rfxcom {
    url: String,
    receivers: Vec<Receiver>,
    socket: Cell<Option<u32>>,
    reader: RefCell<packet::Reader>,
    number: Cell<u8>,
    checked: Cell<i64>,
    firmware: RefCell<Option<String>>,
    emitters: RefCell<BTreeMap<String, Emitter>>,
    /// The last command of each receiver.
    asked: RefCell<BTreeMap<String, State>>,
    kept: Cell<i64>,
}

impl Rfxcom {
    fn drop_socket(&self) {
        if let Some(s) = self.socket.take() {
            host::unsubscribe(s);
        }
        self.reader.take();
    }

    fn next(&self) -> u8 {
        self.number.set(self.number.get().wrapping_add(1));
        self.number.get()
    }

    fn keep(&self) {
        let emitters: serde_json::Map<String, Value> = self.emitters.borrow().iter().filter(|(_, e)| e.times > 1).map(|(k, e)| (k.clone(), e.to_json())).collect();
        host::store_set(KEPT, Some(json!({"emitters": emitters, "asked": *self.asked.borrow()}).to_string().as_bytes()));
        self.kept.set(host::now());
    }

    /// Whether something shown changed.
    fn hear(&self, p: &[u8]) -> bool {
        let Some(h) = heard::heard(p) else { return false };
        let now = host::now();
        let mut fresh = false;
        let mut press = None;
        {
            let mut all = self.emitters.borrow_mut();
            match h {
                Heard::Measures(said) => {
                    for Said { reference, kind, traits, name, state } in said {
                        let e = all.entry(reference).or_default();
                        (e.kind, e.traits, e.at, e.times) = (kind.into(), traits.iter().map(|t| t.to_string()).collect(), now, e.times.saturating_add(1));
                        e.name = name;
                        // A counter comes now and then: the last one stays.
                        e.state.extend(state);
                        fresh |= e.times == 2;
                    }
                }
                Heard::Press { reference, name, button } => {
                    let e = all.entry(reference.clone()).or_default();
                    (e.kind, e.traits, e.name, e.times) = ("button".into(), REMOTE.iter().map(|t| t.to_string()).collect(), name, e.times.saturating_add(1));
                    fresh |= e.times == 2;
                    let known = e.buttons.iter().position(|b| *b == button);
                    let n = known.unwrap_or(e.buttons.len()) as u32 + 1;
                    if known.is_none() {
                        e.buttons.push(button);
                        fresh = true;
                    }
                    // A press is sent several times.
                    let again = e.state.get("last_button") == Some(&json!(n)) && now - e.at <= 1;
                    e.at = now;
                    e.state.extend([("last_button".to_string(), json!(n)), ("last_press".to_string(), json!("single")), ("last_at".to_string(), json!(now))]);
                    press = (e.times > 1 && !again).then_some((reference, n));
                }
            }
        }
        if let Some((reference, n)) = press {
            host::pressed(&reference, n, "single");
        }
        if fresh || now - self.kept.get() > KEEP_S {
            self.keep();
        }
        true
    }

    /// The packets that come within `ms`, what is heard among them taken.
    fn take(&self, s: u32, ms: u32) -> Result<Vec<Vec<u8>>> {
        let data = host::receive(s, ms)?;
        let mut packets = self.reader.borrow_mut().feed(&data);
        packets.retain(|p| !self.hear(p));
        Ok(packets)
    }

    /// Sends a packet, and waits for the answer `on` recognizes.
    fn ask<T>(&self, s: u32, p: &[u8], on: impl Fn(&[u8]) -> Option<T>) -> Result<T> {
        host::send(s, p)?;
        let until = host::now() + ANSWER_S;
        while host::now() <= until {
            let Ok(packets) = self.take(s, ANSWER_S as u32 * 1000) else { break };
            if let Some(out) = packets.iter().find_map(|p| on(p)) {
                return Ok(out);
            }
        }
        self.drop_socket();
        Err(Error::Unreachable("the RFXtrx does not answer: check its serial bridge (38400 baud)".into()))
    }

    fn status(&self, s: u32) -> Result<Vec<u8>> {
        let answer = self.ask(s, &packet::control(self.next(), packet::STATUS), |p| (p[1] == packet::MESSAGE && p[2] == 0 && p.len() >= 14).then(|| p.to_vec()))?;
        self.checked.set(host::now());
        Ok(answer)
    }

    fn connect(&self) -> Result<u32> {
        if let Some(s) = self.socket.get() {
            if host::now() - self.checked.get() < STATUS_S || self.status(s).is_ok() {
                return Ok(s);
            }
        }
        let s = host::subscribe(&self.url)?;
        self.socket.set(Some(s));
        host::send(s, &packet::control(0, packet::RESET))?;
        // It is deaf for a moment, and what was on its way means nothing.
        host::wait(500);
        while host::receive(s, 50).is_ok_and(|d| !d.is_empty()) {}
        self.reader.take();
        let p = self.status(s)?;
        let current = p.len() >= 21;
        let version = match (current, p.get(14)) {
            (true, Some(0x14 | 0x15 | 0x18)) => 2000,
            (true, _) => 1000,
            _ => 0,
        } + u32::from(p[6]);
        self.firmware.replace(Some(version.to_string()));
        if current {
            self.ask(s, &packet::control(self.next(), packet::START), |p| (p[1] == packet::MESSAGE && matches!(p[2], 7 | 0xff)).then_some(()))?;
        }
        Ok(s)
    }

    fn transmit(&self, p: impl Fn(u8) -> Vec<u8>) -> Result<()> {
        let s = self.connect()?;
        let n = self.next();
        let code = self.ask(s, &p(n), |a| match a[1] {
            packet::SENT if a[3] == n => Some(if a[2] == 0 { 2 } else { a[4] }),
            packet::MESSAGE if a[3] == n && matches!(a[2], 1 | 0xff) => Some(0xff),
            _ => None,
        })?;
        match code {
            0 | 1 => Ok(()),
            0xff => Err(Error::Invalid("this RFXtrx does not know this command: Somfy RTS needs an RFXtrx433E or XL".into())),
            _ => Err(Error::Invalid("the RFXtrx could not send, try again".into())),
        }
    }
}

impl Driver for Rfxcom {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let port = match &config["port"] {
            Value::Null => DEFAULT_PORT,
            Value::String(s) if s.trim().is_empty() => DEFAULT_PORT,
            v => v.as_i64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|p| (1..=65_535).contains(p)).ok_or_else(|| Error::Invalid("invalid port".into()))?,
        };
        let kept: Value = host::store_get(KEPT).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let entries = |k: &str| kept[k].as_object().cloned().unwrap_or_default().into_iter();
        Ok(Rfxcom {
            url: format!("tcp://{}:{port}", home_box::address(&config, None)?),
            receivers: receivers(&config),
            socket: Cell::new(None),
            reader: RefCell::default(),
            number: Cell::new(0),
            checked: Cell::new(0),
            firmware: RefCell::default(),
            emitters: RefCell::new(entries("emitters").filter_map(|(k, v)| Some((k, Emitter::from_json(&v)?))).collect()),
            asked: RefCell::new(entries("asked").filter_map(|(k, v)| Some((k, v.as_object()?.clone().into_iter().collect()))).collect()),
            kept: Cell::new(host::now()),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.connect()?;
        let mut devices: Vec<DeviceInfo> = vec![];
        for r in &self.receivers {
            devices.push(r.device());
            devices.push(device(format!("{}/pair", r.reference()), "other", &["generic.button@1"], format!("{} – associer", r.name)));
        }
        for (reference, e) in self.emitters.borrow().iter().filter(|(_, e)| e.times > 1) {
            devices.push(DeviceInfo { reference: reference.clone(), kind: e.kind.clone(), traits: e.traits.clone(), name: e.name.clone() });
        }
        Ok(Described { model: "RFXCOM RFXtrx433".into(), firmware: self.firmware.borrow().clone(), identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.connect()?;
        let now = host::now();
        let mut out = vec![];
        for r in &self.receivers {
            let reference = r.reference();
            let mut s = self.asked.borrow().get(&reference).cloned().unwrap_or_default();
            if r.sort == Sort::Shutter {
                s.insert("stoppable".into(), json!(true));
                // Never driven: neither open nor closed.
                s.entry("position").or_insert(json!(50));
            } else if s.is_empty() {
                s.insert("on".into(), json!(false));
            }
            out.push((format!("{reference}/pair"), State::new()));
            out.push((reference, s));
        }
        out.extend(self.emitters.borrow().iter().filter(|(_, e)| e.times > 1).filter_map(|(k, e)| Some((k.clone(), e.state(now)?))));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let unknown = || Error::Unsupported(format!("{reference}: {trait_name}.{action}"));
        let (base, part) = reference.split_once('/').unwrap_or((reference, ""));
        let r = self.receivers.iter().find(|r| r.reference() == base).ok_or_else(unknown)?;
        let on = params.get("on").and_then(Value::as_bool);
        let state: State = match (r.sort, part, trait_name, action) {
            (Sort::Shutter, "pair", "generic.button", "press") => return self.transmit(|n| packet::rfy(n, r.id, 7)),
            (_, "pair", "generic.button", "press") => return self.transmit(|n| packet::ac(n, r.id, 1, 15)),
            (Sort::Shutter, "", "cover.position", "set") => {
                let to = params.get("position").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("position is required".into()))?;
                // It only knows up and down.
                let up = to >= 50.0;
                self.transmit(|n| packet::rfy(n, r.id, if up { 1 } else { 3 }))?;
                State::from_iter([("position".into(), json!(if up { 100 } else { 0 }))])
            }
            (Sort::Shutter, "", "cover.position", "stop") => return self.transmit(|n| packet::rfy(n, r.id, 0)),
            (Sort::Plug, "", "switch.relay", "set") => {
                let on = on.ok_or_else(|| Error::Invalid("on is required".into()))?;
                self.transmit(|n| packet::ac(n, r.id, u8::from(on), if on { 15 } else { 0 }))?;
                State::from_iter([("on".into(), json!(on))])
            }
            (Sort::Light, "", "light", "set") => match (on, params.get("brightness").and_then(Value::as_f64)) {
                (Some(false), _) => {
                    self.transmit(|n| packet::ac(n, r.id, 0, 0))?;
                    State::from_iter([("on".into(), json!(false))])
                }
                (_, Some(b)) => {
                    let b = b.clamp(1.0, 100.0);
                    self.transmit(|n| packet::ac(n, r.id, 2, ((b * 15.0 / 100.0).round() as u8).max(1)))?;
                    State::from_iter([("on".into(), json!(true)), ("brightness".into(), json!(b.round() as i64))])
                }
                _ => {
                    self.transmit(|n| packet::ac(n, r.id, 1, 15))?;
                    State::from_iter([("on".into(), json!(true))])
                }
            },
            _ => return Err(unknown()),
        };
        self.asked.borrow_mut().insert(base.to_string(), state);
        self.keep();
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.socket.get() != Some(subscription) {
            return Ok(());
        }
        let packets = self.reader.borrow_mut().feed(data);
        let mut changed = false;
        for p in packets {
            changed |= self.hear(&p);
        }
        if changed {
            host::changed();
        }
        Ok(())
    }

    fn close(&self) {
        self.keep();
        self.drop_socket();
    }
}

module!(Rfxcom);
