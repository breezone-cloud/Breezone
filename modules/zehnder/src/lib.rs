//! Zehnder ComfoAir Q and Flex ventilation units, through their ComfoConnect gateway (LAN C, Pro,
//! or the one built into a Flex) on the local network: TCP 56747, protocol buffers.
//!
//! An application registers with the PIN of the gateway, opens a session (one at a time), then
//! subscribes to the values of the unit (PDO), which come by themselves. The commands are the
//! timers of its schedules (RMI).

mod proto;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use proto::{Fields, Frame, Id, Msg};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const PORT: u16 = 56_747;
/// How Breezone presents itself to the gateway.
const APP: Id = *b"Breezone-ComfoQ1";
const ANSWER_S: i64 = 5;
/// The first values said after a subscription are not measured yet: the right ones follow.
const SETTLE_S: i64 = 3;

mod op {
    pub const REGISTER: u64 = 2;
    pub const START: u64 = 3;
    pub const CLOSE: u64 = 4;
    pub const TIME: u64 = 30;
    pub const NODE: u64 = 32;
    pub const RMI: u64 = 33;
    pub const SUBSCRIBE: u64 = 38;
    pub const VALUE: u64 = 40;
}

const NOT_REACHABLE: u64 = 3;
const OTHER_SESSION: u64 = 4;
const NOT_ALLOWED: u64 = 5;

const U8: u64 = 1;
const U16: u64 = 2;
const U32: u64 = 3;
const I16: u64 = 6;

/// The values asked: number, type.
const VALUES: [(u32, u64); 20] = [
    (STATE, U8),
    (PRESET_TIMER, U8),
    (SPEED, U8),
    (BYPASS, U8),
    (PROFILE, U8),
    (EXHAUST_FLOW, U16),
    (SUPPLY_FLOW, U16),
    (POWER, U16),
    (ENERGY, U16),
    (FILTER_DAYS, U16),
    (BYPASS_OPEN, U8),
    (BYPASS_TIMERS, U32),
    (274, I16),
    (276, I16),
    (221, I16),
    (275, I16),
    (290, U8),
    (292, U8),
    (294, U8),
    (291, U8),
];
const STATE: u32 = 16;
const PRESET_TIMER: u32 = 49;
const SPEED: u32 = 65;
const BYPASS: u32 = 66;
const PROFILE: u32 = 67;
const EXHAUST_FLOW: u32 = 119;
const SUPPLY_FLOW: u32 = 120;
const POWER: u32 = 128;
const ENERGY: u32 = 130;
const FILTER_DAYS: u32 = 192;
const BYPASS_OPEN: u32 = 227;
const BYPASS_TIMERS: u32 = 338;

/// Reference, name, temperature, humidity.
const AIRS: [(&str, &str, u32, u32); 4] =
    [("extract", "air extrait", 274, 290), ("outdoor", "air extérieur", 276, 292), ("supply", "air soufflé", 221, 294), ("exhaust", "air rejeté", 275, 291)];

const AUTO: &str = "Automatique";
const SPEEDS: [&str; 4] = ["Absence", "Petite vitesse", "Vitesse moyenne", "Grande vitesse"];
const BYPASSES: [&str; 3] = [AUTO, "Ouvert", "Fermé"];
const PROFILES: [&str; 3] = ["Normal", "Frais", "Chaud"];

/// The schedules of the unit, and the timers of the speed.
const PRESETS: u8 = 1;
const BYPASS_SCHEDULE: u8 = 2;
const PROFILE_SCHEDULE: u8 = 3;
const MANUAL: u8 = 8;
const TIMER: u8 = 1;
const BOOST: u8 = 6;

/// The ventilation units, among what is on the bus of the gateway.
const UNITS: [u64; 2] = [1, 8];

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.len() <= 253 && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

/// The gateway from its answer to a search: identifier, model.
fn gateway(reply: &[u8]) -> Option<(Id, &'static str)> {
    let all = Fields::read(reply)?;
    let found = Fields::read(all.bytes(2))?;
    let id = Id::try_from(found.bytes(2)).ok()?;
    Some((id, ["Zehnder ComfoConnect LAN C", "Zehnder ComfoConnect", "Zehnder ComfoConnect Pro"].get(found.int(4) as usize).copied().unwrap_or("Zehnder ComfoConnect")))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn one(k: &str, v: Value) -> State {
    State::from_iter([(k.to_string(), v)])
}

struct Link {
    socket: u32,
    to: Id,
    buffer: Vec<u8>,
    reference: u64,
    unit: Option<u64>,
}

pub struct Zehnder {
    host: String,
    pin: u64,
    link: RefCell<Option<Link>>,
    values: RefCell<BTreeMap<u32, Vec<u8>>>,
    /// The gateway and what it is, found once.
    who: Cell<Option<(Id, &'static str)>>,
}

impl Zehnder {
    fn search(&self) -> Result<(Id, &'static str)> {
        if let Some(w) = self.who.get() {
            return Ok(w);
        }
        let a = host::exchange(&format!("udp://{}:{PORT}", self.host), &[0x0a, 0], breezone_module_sdk::ReadUntil::Idle(300), 4000)?;
        let w = gateway(&a).ok_or_else(|| Error::Invalid("this address is not a ComfoConnect gateway".into()))?;
        self.who.set(Some(w));
        Ok(w)
    }

    fn drop_link(&self) {
        if let Some(l) = self.link.take() {
            host::unsubscribe(l.socket);
        }
    }

    /// Takes what came on the connection; whether something shown changed.
    fn hear(&self, data: &[u8]) -> Result<(Vec<Frame>, bool)> {
        let mut link = self.link.borrow_mut();
        let Some(l) = link.as_mut() else { return Ok((vec![], false)) };
        l.buffer.extend(data);
        let (mut frames, mut changed) = (vec![], false);
        loop {
            match proto::take(&mut l.buffer) {
                Ok(Some(f)) => match f.kind {
                    op::NODE => {
                        let (node, product, mode) = (f.body.int(1), f.body.int(2), f.body.int(4));
                        if UNITS.contains(&product) && mode != 1 {
                            l.unit = Some(l.unit.map_or(node, |u| u.min(node)));
                        } else if l.unit == Some(node) {
                            l.unit = None;
                        }
                    }
                    op::VALUE => {
                        let (id, v) = (f.body.int(1) as u32, f.body.bytes(2).to_vec());
                        changed |= self.values.borrow_mut().insert(id, v.clone()) != Some(v);
                    }
                    op::CLOSE => return Err(Error::Unreachable("the gateway closed the session".into())),
                    _ => frames.push(f),
                },
                Ok(None) => return Ok((frames, changed)),
                Err(()) => return Err(Error::Unreachable("the gateway sent something unreadable".into())),
            }
        }
    }

    fn post(&self, kind: u64, body: &Msg) -> Result<(u32, u64)> {
        let mut link = self.link.borrow_mut();
        let l = link.as_mut().ok_or_else(|| Error::Unreachable("not connected".into()))?;
        l.reference += 1;
        host::send(l.socket, &proto::frame(&APP, &l.to, kind, l.reference, body))?;
        Ok((l.socket, l.reference))
    }

    fn call(&self, kind: u64, body: &Msg) -> Result<Frame> {
        let (socket, reference) = self.post(kind, body)?;
        let until = host::now() + ANSWER_S;
        while host::now() <= until {
            let Ok(data) = host::receive(socket, ANSWER_S as u32 * 1000) else { break };
            if let Some(f) = self.hear(&data)?.0.into_iter().find(|f| f.reference == reference) {
                return match f.result {
                    0 => Ok(f),
                    OTHER_SESSION => Err(Error::Unreachable("another application uses the ComfoConnect gateway: close the Zehnder application".into())),
                    NOT_ALLOWED if kind == op::REGISTER => Err(Error::Invalid("the gateway refuses the PIN".into())),
                    NOT_REACHABLE => Err(Error::Unreachable("the ventilation unit does not answer its gateway".into())),
                    r => Err(Error::Unreachable(format!("the gateway refuses the request ({r})"))),
                };
            }
        }
        Err(Error::Unreachable("the ComfoConnect gateway does not answer".into()))
    }

    fn connect(&self) -> Result<()> {
        let (to, _) = self.search()?;
        let socket = host::subscribe(&format!("tcp://{}:{PORT}", self.host))?;
        *self.link.borrow_mut() = Some(Link { socket, to, buffer: vec![], reference: 0, unit: None });
        self.values.borrow_mut().clear();
        // An application known already is accepted again.
        self.call(op::REGISTER, &Msg::default().bytes(1, &APP).int(2, self.pin).bytes(3, b"Breezone"))?;
        self.call(op::START, &Msg::default().int(1, 0))?;
        let ask = |(id, kind): (u32, u64)| Msg::default().int(1, u64::from(id)).int(2, 1).int(3, kind);
        for v in VALUES {
            // A unit without this value refuses it: the others are still told.
            if let Err(e) = self.call(op::SUBSCRIBE, &ask(v)) {
                if v.0 == STATE {
                    return Err(e);
                }
            }
        }
        let until = host::now() + SETTLE_S;
        while host::now() < until {
            let Ok(data) = host::receive(socket, 1000) else { break };
            self.hear(&data)?;
        }
        Ok(())
    }

    /// The session, kept alive.
    fn ready(&self) -> Result<()> {
        let known = self.link.borrow().is_some();
        let r = if known { self.call(op::TIME, &Msg::default()).map(|_| ()) } else { self.connect() };
        match r {
            Err(_) if known => {
                self.drop_link();
                self.connect().inspect_err(|_| self.drop_link())
            }
            r => r.inspect_err(|_| self.drop_link()),
        }
    }

    fn number(&self, id: u32) -> Option<i64> {
        let kind = VALUES.iter().find(|(v, _)| *v == id)?.1;
        let values = self.values.borrow();
        let v = values.get(&id)?;
        Some(match kind {
            U8 => i64::from(*v.first()?),
            I16 => i64::from(i16::from_le_bytes([*v.first()?, *v.get(1)?])),
            U16 => i64::from(u16::from_le_bytes([*v.first()?, *v.get(1)?])),
            _ => i64::from(u32::from_le_bytes(v.get(..4)?.try_into().ok()?)),
        })
    }

    fn states(&self) -> Vec<(String, State)> {
        let mut out = vec![];
        let n = |id| self.number(id);
        let mut add = |r: &str, s: State| out.push((r.to_string(), s));
        if let Some(flow) = n(SUPPLY_FLOW).max(n(EXHAUST_FLOW)) {
            let mut s = State::from_iter([
                ("flow".to_string(), json!(flow)),
                ("boost".to_string(), json!(n(PRESET_TIMER) == Some(i64::from(BOOST)))),
                ("sensors".to_string(), json!(false)),
            ]);
            s.extend(n(POWER).map(|p| ("power".to_string(), json!(p))));
            add("unit", s);
        }
        let choice = |said: &str, all: &[&str]| State::from_iter([("value".to_string(), json!(said)), ("options".to_string(), json!(all))]);
        if let Some(speed) = n(SPEED).and_then(|s| SPEEDS.get(s as usize)) {
            let said = if n(PRESET_TIMER) == Some(255) { AUTO } else { speed };
            add("speed", choice(said, &[&[AUTO], &SPEEDS[..]].concat()));
        }
        if let (Some(timers), Some(b)) = (n(BYPASS_TIMERS), n(BYPASS).and_then(|b| BYPASSES.get(b as usize))) {
            add("bypass", choice(if timers == 0 { AUTO } else { b }, &BYPASSES));
        }
        if let Some(p) = n(PROFILE).and_then(|p| PROFILES.get(p as usize)) {
            add("profile", choice(p, &PROFILES));
        }
        for (r, _, temperature, humidity) in AIRS {
            let mut s = State::new();
            s.extend(n(temperature).map(|t| ("temperature".to_string(), json!(t as f64 / 10.0))));
            s.extend(n(humidity).filter(|h| (1..=100).contains(h)).map(|h| ("humidity".to_string(), json!(h))));
            if !s.is_empty() {
                add(r, s);
            }
        }
        if let Some(e) = n(ENERGY) {
            add("energy", one("energy_in", json!(e)));
        }
        for (r, id, unit) in [("filter", FILTER_DAYS, "j"), ("bypass_open", BYPASS_OPEN, "%")] {
            if let Some(v) = n(id) {
                add(r, State::from_iter([("value".to_string(), json!(v)), ("unit".to_string(), json!(unit))]));
            }
        }
        out
    }

    /// A request to the unit itself.
    fn rmi(&self, message: &[u8]) -> Result<()> {
        let unit = self.link.borrow().as_ref().and_then(|l| l.unit).unwrap_or(1);
        self.call(op::RMI, &Msg::default().int(1, unit).bytes(2, message)).map(|_| ())
    }

    /// Starts a timer of a schedule: for `seconds`, -1 without end, 1 as long as the unit wants.
    fn hold(&self, schedule: u8, timer: u8, seconds: i32, value: u8) -> Result<()> {
        let mut m = vec![0x84, 0x15, schedule, timer, 0, 0, 0, 0];
        m.extend(seconds.to_le_bytes());
        m.push(value);
        self.rmi(&m)
    }

    fn release(&self, schedule: u8, timer: u8) -> Result<()> {
        self.rmi(&[0x85, 0x15, schedule, timer])
    }
}

impl Driver for Zehnder {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).filter(|h| valid_host(h)).ok_or_else(|| Error::Invalid("invalid address".into()))?;
        let pin = match config["pin"].as_str().map(str::trim) {
            None | Some("") => 0,
            Some(p) => p.parse().ok().filter(|p| *p <= 9999).ok_or_else(|| Error::Invalid("the PIN has 4 digits".into()))?,
        };
        Ok(Zehnder { host: host_.into(), pin, link: RefCell::default(), values: RefCell::default(), who: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.ready()?;
        let (id, model) = self.search()?;
        let states = self.states();
        if states.is_empty() {
            return Err(Error::Unreachable("the ventilation unit does not answer its gateway".into()));
        }
        let of = |r: &str| match r {
            "unit" => ("ventilation.unit", "ventilation.unit@1", "VMC".to_string()),
            "speed" => ("select", "generic.select@1", "VMC – vitesse".into()),
            "bypass" => ("select", "generic.select@1", "VMC – bypass".into()),
            "profile" => ("select", "generic.select@1", "VMC – profil de température".into()),
            "energy" => ("energy.meter", "energy.meter@1", "VMC – énergie".into()),
            "filter" => ("sensor", "generic.sensor@1", "VMC – filtres à changer dans".into()),
            "bypass_open" => ("sensor", "generic.sensor@1", "VMC – ouverture du bypass".into()),
            air => ("sensor", "environment.sensor@1", format!("VMC – {}", AIRS.iter().find(|(r, ..)| *r == air).map_or(air, |a| a.1))),
        };
        let devices = states
            .iter()
            .map(|(r, _)| {
                let (kind, t, name) = of(r);
                device(r.clone(), kind, &[t], name)
            })
            .collect();
        Ok(Described { model: model.into(), firmware: None, identity: Some(format!("comfoconnect-{}", hex(&id))), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.ready()?;
        Ok(self.states())
    }

    fn on_message(&self, _subscription: u32, data: &[u8]) -> Result<()> {
        match self.hear(data) {
            Ok((_, true)) => host::changed(),
            Ok(_) => {}
            Err(e) => {
                self.drop_link();
                return Err(e);
            }
        }
        Ok(())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.ready()?;
        let said = params.get("value").and_then(Value::as_str).unwrap_or_default();
        let pick = |all: &[&str]| all.iter().position(|s| *s == said).map(|p| p as u8).ok_or_else(|| Error::Invalid(format!("{said}: no such choice")));
        match (reference, trait_name, action) {
            ("unit", "ventilation.unit", "boost") => {
                let minutes = params.get("minutes").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("`minutes` is required".into()))?;
                self.hold(PRESETS, BOOST, minutes.clamp(1, 1440) as i32 * 60, 3)?;
            }
            ("unit", "ventilation.unit", "stop_boost") => self.release(PRESETS, BOOST)?,
            ("speed", "generic.select", "set") if said == AUTO => {
                self.release(MANUAL, TIMER)?;
                self.release(PRESETS, TIMER)?;
            }
            ("speed", "generic.select", "set") => {
                let speed = pick(&SPEEDS)?;
                // Kept until another choice, as the button of the unit does.
                self.hold(MANUAL, TIMER, 1, 1)?;
                self.hold(PRESETS, TIMER, 1, speed)?;
            }
            ("bypass", "generic.select", "set") if said == AUTO => self.release(BYPASS_SCHEDULE, TIMER)?,
            ("bypass", "generic.select", "set") => self.hold(BYPASS_SCHEDULE, TIMER, -1, pick(&BYPASSES)?)?,
            ("profile", "generic.select", "set") => self.hold(PROFILE_SCHEDULE, TIMER, -1, pick(&PROFILES)?)?,
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn close(&self) {
        if self.link.borrow().is_some() {
            // The session is left to the application of the user.
            let _ = self.post(op::CLOSE, &Msg::default());
            self.drop_link();
        }
    }

    fn identify(_host: &str, announced: Option<&Value>) -> Option<Found> {
        let reply = announced?.get("udp")?.get("reply")?.as_str()?;
        let bytes: Vec<u8> = (0..reply.len() / 2).filter_map(|i| u8::from_str_radix(reply.get(2 * i..2 * i + 2)?, 16).ok()).collect();
        let (id, model) = gateway(&bytes)?;
        Some(Found { model: model.into(), device_id: Some(format!("comfoconnect-{}", hex(&id))), ..Found::default() })
    }
}

module!(Zehnder);
