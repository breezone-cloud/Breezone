//! EnOcean: the switches and sensors that need no battery, and the modules, shutters and pilot
//! wires they command. The transceiver (USB 300, TCM 310) has its serial port (57600 baud) put on
//! the network over TCP.
//!
//! An emitter tells its profile when its learning button is pressed; the switches, the handles and
//! the contacts are recognized without it. A module (`D2`) asks to be paired: it is answered. The
//! older receivers never answer: they are named in the configuration, and learn a switch that
//! Breezone plays.

mod esp3;
mod profile;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, DeviceInfo, Driver, Error, Result, State, Value};
use esp3::Telegram;
use profile::Profile;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const DEFAULT_PORT: i64 = 10_001;
const ANSWER_S: i64 = 3;
const CHECK_S: i64 = 300;
/// A module is asked its state this often, in case a telegram was missed.
const ASK_S: i64 = 900;
/// A sensor speaks at least this often.
const SILENT_S: i64 = 26 * 3600;
const OVER_S: i64 = 300;
const KEEP_S: i64 = 600;
const KEPT: &str = "heard";
const ALL: u32 = u32::MAX;
const SWITCH: u8 = esp3::VARIABLE;
/// The senders Breezone can be, from the base of the transceiver.
const SENDERS: u32 = 127;
const PILOT: [&str; 6] = ["off", "comfort", "eco", "frost", "comfort_1", "comfort_2"];

#[derive(Default, Clone)]
struct Emitter {
    profile: Option<Profile>,
    name: Option<String>,
    /// By part: what it says, when.
    parts: BTreeMap<String, Part>,
    times: u32,
    at: i64,
    asked: i64,
}

#[derive(Default, Clone)]
struct Part {
    kind: String,
    of: String,
    label: String,
    state: State,
}

impl Emitter {
    fn to_json(&self) -> Value {
        let parts: serde_json::Map<String, Value> = self.parts.iter().map(|(k, p)| (k.clone(), json!({"kind": p.kind, "of": p.of, "label": p.label, "state": p.state}))).collect();
        json!({"profile": self.profile.map(profile::text), "parts": parts, "at": self.at})
    }

    fn from_json(v: &Value) -> Emitter {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let part = |p: &Value| Part {
            kind: text(&p["kind"]),
            of: text(&p["of"]),
            label: text(&p["label"]),
            state: p["state"].as_object().cloned().unwrap_or_default().into_iter().collect(),
        };
        Emitter {
            profile: v["profile"].as_str().and_then(profile::parse),
            name: None,
            parts: v["parts"].as_object().into_iter().flatten().map(|(k, p)| (k.clone(), part(p))).collect(),
            times: 2,
            at: v["at"].as_i64().unwrap_or(0),
            asked: 0,
        }
    }

    fn module(&self) -> bool {
        self.profile.is_some_and(|p| p.0 == SWITCH && matches!(p.1, 1 | 5))
    }

    fn put(&mut self, part: &str, kind: &str, of: &str, label: &str, state: State) {
        let p = self.parts.entry(part.to_string()).or_default();
        (p.kind, p.of, p.label) = (kind.into(), of.into(), label.into());
        p.state.extend(state);
    }
}

/// A receiver that learns a switch Breezone plays.
struct Receiver {
    name: String,
    shutter: bool,
    /// From the base of the transceiver.
    sender: u32,
}

impl Receiver {
    fn reference(&self) -> String {
        format!("out-{}", self.sender)
    }
}

pub struct Enocean {
    url: String,
    receivers: Vec<Receiver>,
    socket: Cell<Option<u32>>,
    reader: RefCell<esp3::Reader>,
    base: Cell<Option<u32>>,
    checked: Cell<i64>,
    emitters: RefCell<BTreeMap<u32, Emitter>>,
    asked: RefCell<BTreeMap<String, State>>,
    kept: Cell<i64>,
}

fn one(field: &str, v: Value) -> State {
    State::from_iter([(field.to_string(), v)])
}

/// The same name always gives the same sender, unless another one has it.
fn receivers(config: &Value) -> Vec<Receiver> {
    let mut out: Vec<Receiver> = vec![];
    for (field, shutter) in [("switches", false), ("shutters", true)] {
        for name in config[field].as_str().unwrap_or_default().split([',', ';', '\n']).map(str::trim).filter(|n| !n.is_empty()) {
            let hash = name.to_lowercase().bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
            let free = (0..SENDERS).map(|i| 1 + (hash.wrapping_add(i)) % SENDERS).find(|s| out.iter().all(|r| r.sender != *s));
            if let Some(sender) = free.filter(|_| out.iter().all(|r| r.name != name)) {
                out.push(Receiver { name: name.into(), shutter, sender });
            }
        }
    }
    out
}

/// The sensors declared: number, profile, name.
fn declared(config: &Value) -> Result<Vec<(u32, Profile, String)>> {
    let line = |l: &str| {
        let mut f = l.splitn(3, [',', ';', '\t']).map(str::trim);
        let id = u32::from_str_radix(&f.next()?.replace([':', ' '], ""), 16).ok()?;
        let p = profile::parse(f.next()?)?;
        Some((id, p, f.next().filter(|n| !n.is_empty()).map_or_else(|| profile::name(p).to_string(), str::to_string)))
    };
    let lines = config["devices"].as_str().unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty());
    lines.map(|l| line(l).ok_or_else(|| Error::Invalid(format!("line « {l} »: write a number, a profile, then a name")))).collect()
}

impl Enocean {
    fn drop_socket(&self) {
        if let Some(s) = self.socket.take() {
            host::unsubscribe(s);
        }
        self.reader.take();
    }

    fn keep(&self) {
        let emitters: serde_json::Map<String, Value> = self.emitters.borrow().iter().filter(|(_, e)| e.times > 1).map(|(k, e)| (format!("{k:08X}"), e.to_json())).collect();
        host::store_set(KEPT, Some(json!({"emitters": emitters, "asked": *self.asked.borrow()}).to_string().as_bytes()));
        self.kept.set(host::now());
    }

    /// Whether something shown changed.
    fn hear(&self, t: &Telegram) -> Result<bool> {
        // What Breezone itself says, repeated.
        if self.base.get().is_some_and(|b| t.sender.wrapping_sub(b) <= SENDERS) {
            return Ok(false);
        }
        let now = host::now();
        let (mut press, mut fresh, mut paired) = (None, false, false);
        {
            let mut all = self.emitters.borrow_mut();
            let known = all.contains_key(&t.sender);
            if !known && !matches!(t.rorg, esp3::RPS | esp3::ONE_BYTE | esp3::FOUR_BYTES | esp3::TEACH) {
                return Ok(false);
            }
            let e = all.entry(t.sender).or_default();
            e.times = e.times.saturating_add(1);
            // A module asks to be paired: which channels, which profile.
            if let (esp3::TEACH, [flags, _, _, _, kind, func, rorg]) = (t.rorg, &t.payload[..]) {
                if flags & 0x30 != 0x10 {
                    (e.profile, e.times, e.asked) = (Some((*rorg, *func, *kind)), 2, 0);
                    (paired, fresh) = (flags & 0x40 == 0, true);
                }
            } else if let Some(p) = profile::taught(t) {
                (e.profile, e.times, fresh) = (Some(p), 2, true);
            } else {
                let guess = match (t.rorg, &t.payload[..]) {
                    (esp3::RPS, [d]) if t.status & 0x30 == 0x20 && *d >= 0xc0 => Some(profile::HANDLE),
                    (esp3::RPS, _) if t.status & 0x10 != 0 => Some(profile::ROCKER),
                    (esp3::ONE_BYTE, _) => Some(profile::CONTACT),
                    _ => None,
                };
                e.profile = e.profile.or(guess);
            }
            let Some(p) = e.profile else { return Ok(false) };
            fresh |= e.times == 2;
            let parts = e.parts.len();
            if p == profile::ROCKER {
                e.put("", "button", "button@1", "", one("buttons", json!(4)));
                for b in profile::pressed(t).unwrap_or_default() {
                    let n = b as u32 + 1;
                    e.put(
                        "",
                        "button",
                        "button@1",
                        "",
                        State::from_iter([("last_button".to_string(), json!(n)), ("last_press".to_string(), json!("single")), ("last_at".to_string(), json!(now))]),
                    );
                    press = (e.times > 1).then_some(n);
                }
            } else if p.0 == SWITCH && t.rorg == SWITCH {
                Self::answered(e, p, &t.payload);
            } else {
                for s in profile::read(p, t) {
                    e.put(s.part, s.kind, s.of, s.label, s.state);
                }
            }
            e.at = now;
            fresh |= e.parts.len() != parts;
        }
        if paired {
            self.accept(t)?;
        }
        if let Some(n) = press {
            host::pressed(&format!("{:08X}", t.sender), n, "single");
        }
        if fresh || now - self.kept.get() > KEEP_S {
            self.keep();
        }
        Ok(true)
    }

    /// What a module says of its outputs.
    fn answered(e: &mut Emitter, p: Profile, d: &[u8]) {
        let name = |channel: u8| if channel == 0 { String::new() } else { format!("{channel}") };
        match (p.1, d) {
            (1, [c, io, v, ..]) if c & 0x0f == 4 => {
                let (channel, v) = (io & 0x1f, v & 0x7f);
                if channel < 30 && v <= 100 {
                    let label = if channel == 0 { String::new() } else { format!("sortie {}", channel + 1) };
                    // The dimmers of the family.
                    let (kind, of, state) = if matches!(p.2, 2 | 3 | 5 | 9) {
                        let mut s = one("on", json!(v > 0));
                        if v > 0 {
                            s.insert("brightness".into(), json!(v));
                        }
                        ("light", "light@1", s)
                    } else {
                        ("switch.relay", "switch.relay@1", one("on", json!(v > 0)))
                    };
                    e.put(&name(channel), kind, of, &label, state);
                }
            }
            (1, [c, io, m @ ..]) if c & 0x0f == 7 && m.len() == 4 => {
                let v = f64::from(u32::from_be_bytes([m[0], m[1], m[2], m[3]]));
                let suffix = |k: &str| if io & 0x1f == 0 { k.to_string() } else { format!("{k}{}", io & 0x1f) };
                let energy = |kwh: f64| ("energy", "energy.meter@1", "énergie", one("energy_in", json!((kwh * 1000.0).round() / 1000.0)));
                let power = |w: f64| ("power", "energy.power@1", "puissance", one("power", json!(w)));
                let (part, of, label, state) = match io >> 5 {
                    0 => energy(v / 3_600_000.0),
                    1 => energy(v / 1000.0),
                    2 => energy(v),
                    3 => power(v),
                    4 => power(v * 1000.0),
                    _ => return,
                };
                e.put(&suffix(part), "energy.meter", of, label, state);
            }
            (1, [c, mode, ..]) if c & 0x0f == 10 => {
                if let Some(m) = PILOT.get(usize::from(mode & 7)) {
                    e.put("", "climate.heater", "climate.heater@1", "", State::from_iter([("mode".to_string(), json!(m)), ("modes".to_string(), json!(PILOT))]));
                }
            }
            (5, [position, _, _, c]) if c & 0x0f == 4 => {
                let mut s = one("stoppable", json!(true));
                // 127: it does not know yet.
                match position & 0x7f {
                    p @ 0..=100 => s.insert("position".into(), json!(100 - p)),
                    _ => s.insert("position".into(), json!(50)),
                };
                e.put("", "shutter", "cover.position@1", "", s);
            }
            _ => {}
        }
    }

    /// Answers a module that asks to be paired.
    fn accept(&self, t: &Telegram) -> Result<()> {
        let mut answer = t.payload.clone();
        // Both ways, accepted.
        answer[0] = 0x91;
        self.say(t.rorg, &answer, 0, 0, t.sender)
    }

    fn say(&self, rorg: u8, payload: &[u8], sender: u32, status: u8, to: u32) -> Result<()> {
        let (Some(s), Some(base)) = (self.socket.get(), self.base.get()) else { return Err(Self::silent()) };
        self.put(s, &esp3::radio(rorg, payload, base + sender, status, to))
    }

    /// A connection that fails is dropped: the next reading opens another.
    fn put(&self, s: u32, packet: &[u8]) -> Result<()> {
        host::send(s, packet).inspect_err(|_| self.drop_socket())
    }

    fn silent() -> Error {
        Error::Unreachable("the EnOcean stick does not answer: check its serial bridge (57600 baud)".into())
    }

    /// Asks the transceiver itself.
    fn ask(&self, s: u32, command: u8) -> Result<Vec<u8>> {
        self.put(s, &esp3::build(esp3::COMMAND, &[command], &[]))?;
        let until = host::now() + ANSWER_S;
        while host::now() <= until {
            let Ok(data) = host::receive(s, ANSWER_S as u32 * 1000) else { break };
            let mut answer = None;
            let packets = self.reader.borrow_mut().feed(&data);
            for p in packets {
                match p.telegram() {
                    Some(t) => {
                        self.hear(&t)?;
                    }
                    None if p.kind == esp3::RESPONSE && p.data.len() >= 5 => answer = Some(p.data),
                    None => {}
                }
            }
            if let Some(a) = answer {
                return Ok(a);
            }
        }
        self.drop_socket();
        Err(Self::silent())
    }

    fn connect(&self) -> Result<()> {
        let s = match self.socket.get() {
            Some(_) if host::now() - self.checked.get() < CHECK_S => return Ok(()),
            Some(s) => s,
            None => {
                let s = host::subscribe(&self.url)?;
                self.socket.set(Some(s));
                s
            }
        };
        let a = self.ask(s, esp3::READ_BASE)?;
        self.base.set(Some(u32::from_be_bytes([a[1], a[2], a[3], a[4]])));
        self.checked.set(host::now());
        Ok(())
    }

    /// Asks the modules what they are at.
    fn query(&self) -> Result<()> {
        let now = host::now();
        let due: Vec<(u32, Profile)> = {
            let mut all = self.emitters.borrow_mut();
            let due = all.iter_mut().filter(|(_, e)| e.module() && now - e.asked > ASK_S);
            due.map(|(id, e)| {
                e.asked = now;
                (*id, e.profile.unwrap_or_default())
            })
            .collect()
        };
        for (id, p) in due {
            let questions: &[&[u8]] = match (p.1, p.2) {
                (1, 0x0c) => &[&[9]],
                // Its outputs, its energy, its power.
                (1, _) => &[&[3, 0x1e], &[6, 0x1e], &[6, 0x3e]],
                _ => &[&[3]],
            };
            for q in questions {
                self.say(SWITCH, q, 0, 0, id)?;
                host::wait(60);
            }
        }
        Ok(())
    }

    /// Presses a button of the switch a receiver knows.
    fn press(&self, sender: u32, up: bool) -> Result<()> {
        self.say(esp3::RPS, &[if up { 0x70 } else { 0x50 }], sender, 0x30, ALL)?;
        host::wait(120);
        self.say(esp3::RPS, &[0], sender, 0x20, ALL)
    }

    /// Commands a paired module; its answer gives the new state.
    fn command(&self, id: u32, part: &str, trait_name: &str, action: &str, params: &State) -> Result<bool> {
        let channel: u8 = if part.is_empty() { 0 } else { part.parse().map_err(|_| Error::Unsupported(part.into()))? };
        let on = params.get("on").and_then(Value::as_bool);
        let level = params.get("brightness").and_then(Value::as_f64).map(|b| b.clamp(1.0, 100.0) as u8);
        let payload = match (trait_name, action) {
            ("switch.relay", "set") => vec![1, channel, if on.ok_or_else(|| Error::Invalid("on is required".into()))? { 100 } else { 0 }],
            ("light", "set") => vec![1, channel, if on == Some(false) { 0 } else { level.unwrap_or(100) }],
            ("climate.heater", "set") => {
                let mode = params.get("mode").and_then(Value::as_str).and_then(|m| PILOT.iter().position(|p| *p == m));
                vec![8, mode.ok_or_else(|| Error::Invalid("the pilot wire does not know this mode".into()))? as u8]
            }
            ("cover.position", "set") => {
                let to = params.get("position").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("position is required".into()))?;
                vec![100 - to.clamp(0.0, 100.0).round() as u8, 127, 0, 1]
            }
            ("cover.position", "stop") => vec![2],
            _ => return Ok(false),
        };
        self.say(SWITCH, &payload, 0, 0, id)?;
        if let Some(e) = self.emitters.borrow_mut().get_mut(&id) {
            // Asked again at the next reading, if it does not tell by itself.
            e.asked = 0;
        }
        Ok(true)
    }
}

impl Driver for Enocean {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let port = match config["port"].as_str().map(str::trim) {
            None | Some("") => DEFAULT_PORT,
            Some(p) => p.parse().ok().filter(|p| (1..=65_535).contains(p)).ok_or_else(|| Error::Invalid("invalid port".into()))?,
        };
        let kept: Value = host::store_get(KEPT).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let entries = |k: &str| kept[k].as_object().cloned().unwrap_or_default().into_iter();
        let mut emitters: BTreeMap<u32, Emitter> = entries("emitters").filter_map(|(k, v)| Some((u32::from_str_radix(&k, 16).ok()?, Emitter::from_json(&v)))).collect();
        for (id, p, name) in declared(&config)? {
            let e = emitters.entry(id).or_default();
            if e.profile != Some(p) {
                e.parts.clear();
            }
            (e.profile, e.name, e.times) = (Some(p), Some(name), 2);
        }
        Ok(Enocean {
            url: format!("tcp://{}:{port}", home_box::address(&config, None)?),
            receivers: receivers(&config),
            socket: Cell::default(),
            reader: RefCell::default(),
            base: Cell::default(),
            checked: Cell::default(),
            emitters: RefCell::new(emitters),
            asked: RefCell::new(entries("asked").filter_map(|(k, v)| Some((k, v.as_object()?.clone().into_iter().collect()))).collect()),
            kept: Cell::new(host::now()),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.connect()?;
        let mut devices: Vec<DeviceInfo> = vec![];
        for r in &self.receivers {
            let (kind, of) = if r.shutter { ("shutter", "cover.position@1") } else { ("switch.relay", "switch.relay@1") };
            devices.push(device(r.reference(), kind, &[of], r.name.clone()));
            devices.push(device(format!("{}/pair", r.reference()), "other", &["generic.button@1"], format!("{} – associer", r.name)));
        }
        for (id, e) in self.emitters.borrow().iter().filter(|(_, e)| e.times > 1) {
            let Some(p) = e.profile else { continue };
            let base = e.name.clone().unwrap_or_else(|| format!("{} {id:08X}", profile::name(p)));
            for (part, d) in &e.parts {
                let reference = if part.is_empty() { format!("{id:08X}") } else { format!("{id:08X}/{part}") };
                let name = if d.label.is_empty() { base.clone() } else { format!("{base} – {}", d.label) };
                devices.push(device(reference, &d.kind, &[&d.of], name));
            }
        }
        Ok(Described { model: "EnOcean".into(), firmware: None, identity: self.base.get().map(|b| format!("enocean-{b:08X}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.connect()?;
        self.query()?;
        let now = host::now();
        let mut out = vec![];
        for r in &self.receivers {
            let reference = r.reference();
            let mut s = self.asked.borrow().get(&reference).cloned().unwrap_or_default();
            if s.is_empty() {
                s = if r.shutter { one("position", json!(50)) } else { one("on", json!(false)) };
            }
            out.push((format!("{reference}/pair"), State::new()));
            out.push((reference, s));
        }
        for (id, e) in self.emitters.borrow().iter().filter(|(_, e)| e.times > 1) {
            for (part, d) in &e.parts {
                let silent = now - e.at > SILENT_S;
                // The switches, the contacts and the detectors only speak when something happens.
                if silent && matches!(d.of.as_str(), "environment.sensor@1" | "energy.power@1") {
                    continue;
                }
                let mut s = d.state.clone();
                if d.of == "sensor.motion@1" && now - e.at > OVER_S {
                    s.insert("motion".into(), json!(false));
                }
                if d.of == "button@1" {
                    s.insert("labels".into(), json!(profile::BUTTONS));
                }
                out.push((if part.is_empty() { format!("{id:08X}") } else { format!("{id:08X}/{part}") }, s));
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let unknown = || Error::Unsupported(format!("{reference}: {trait_name}.{action}"));
        self.connect()?;
        let (base, part) = reference.split_once('/').unwrap_or((reference, ""));
        if let Some(r) = self.receivers.iter().find(|r| r.reference() == base) {
            let state = match (part, r.shutter, trait_name, action) {
                ("pair", _, "generic.button", "press") => return self.press(r.sender, true),
                ("", true, "cover.position", "set") => {
                    let up = params.get("position").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("position is required".into()))? >= 50.0;
                    self.press(r.sender, up)?;
                    one("position", json!(if up { 100 } else { 0 }))
                }
                ("", false, "switch.relay", "set") => {
                    let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is required".into()))?;
                    self.press(r.sender, on)?;
                    one("on", json!(on))
                }
                _ => return Err(unknown()),
            };
            self.asked.borrow_mut().insert(base.to_string(), state);
            self.keep();
            host::changed();
            return Ok(());
        }
        let id = u32::from_str_radix(base, 16).ok().filter(|id| self.emitters.borrow().get(id).is_some_and(Emitter::module)).ok_or_else(unknown)?;
        if !self.command(id, part, trait_name, action, params)? {
            return Err(unknown());
        }
        // What was asked shows at once.
        if let Some(d) = self.emitters.borrow_mut().get_mut(&id).and_then(|e| e.parts.get_mut(part)) {
            d.state.extend(params.iter().filter(|(k, _)| matches!(k.as_str(), "on" | "brightness" | "mode")).map(|(k, v)| (k.clone(), v.clone())));
        }
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.socket.get() != Some(subscription) {
            return Ok(());
        }
        let packets = self.reader.borrow_mut().feed(data);
        let mut changed = false;
        for t in packets.iter().filter_map(esp3::Packet::telegram) {
            changed |= self.hear(&t)?;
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

module!(Enocean);
