//! KNX, through an IP interface or router of the installation (KNXnet/IP tunnel over UDP, port
//! 3671). What each group address does is not on the bus: the user gives the devices, a line
//! each, or the export of ETS ([`plan`]). The states follow the bus, whoever drives.

mod frame;
mod plan;
#[cfg(test)]
mod tests;
mod value;

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, Scene, State, Value};
use frame::{Data, What};
use plan::{Kind, Quantity, Thing};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};

const PORT: u16 = 3671;
/// An interface ends a tunnel without a heartbeat for two minutes, whatever else goes through it.
const ALIVE_S: i64 = 50;
/// The bus carries some twenty telegrams a second.
const ASKED_AT_ONCE: usize = 30;

/// A tunnel: its channel, and the numbers of the next packets of each side.
#[derive(Clone, Copy)]
struct Tunnel {
    socket: u32,
    channel: u8,
    sent: u8,
    heard: u8,
}

pub struct Knx {
    host: String,
    things: Vec<Thing>,
    tunnel: Cell<Option<Tunnel>>,
    /// The last heartbeat it answered.
    alive: Cell<i64>,
    /// The last value of each address.
    values: RefCell<BTreeMap<u16, Data>>,
    /// The addresses to read, after a connection.
    unread: RefCell<VecDeque<u16>>,
    presses: RefCell<BTreeMap<String, (u32, i64)>>,
}

impl Knx {
    fn drop_tunnel(&self) {
        if let Some(t) = self.tunnel.take() {
            let _ = host::send(t.socket, &frame::about(frame::DISCONNECT, t.channel));
            host::unsubscribe(t.socket);
        }
    }

    /// The answer to a question on a socket, what else comes left to [`Self::hear`].
    fn answer(&self, socket: u32, service: u16) -> Result<Vec<u8>> {
        let until = host::now() + 5;
        while host::now() <= until {
            let Ok(p) = host::receive(socket, 3_000) else { break };
            match frame::open(&p) {
                Some((s, body)) if s == service => return Ok(body.to_vec()),
                _ => {
                    self.hear(&p);
                }
            }
        }
        Err(Error::Unreachable("the KNX interface does not answer".into()))
    }

    fn connect(&self) -> Result<()> {
        if let Some(t) = self.tunnel.get() {
            if host::now() - self.alive.get() < ALIVE_S {
                return Ok(());
            }
            let answered = host::send(t.socket, &frame::about(frame::ALIVE, t.channel)).and_then(|()| self.answer(t.socket, frame::IS_ALIVE));
            if answered.is_ok_and(|b| b.get(1) == Some(&0)) {
                self.alive.set(host::now());
                return Ok(());
            }
            self.drop_tunnel();
        }
        let socket = host::udp(&format!("udp://{}:{PORT}", self.host))?;
        let opened = host::send(socket, &frame::connect()).and_then(|()| self.answer(socket, frame::CONNECTED)).and_then(|b| match b[..] {
            [channel, 0, ..] => Ok(channel),
            [_, 0x24, ..] => Err(Error::Unreachable("the KNX interface has no free connection: close ETS, or another program which uses it".into())),
            _ => Err(Error::Unreachable("the KNX interface refuses the connection: it has to accept a tunnel without KNX IP Secure".into())),
        });
        match opened {
            Ok(channel) => {
                self.tunnel.set(Some(Tunnel { socket, channel, sent: 0, heard: 0 }));
                self.alive.set(host::now());
                self.unread.replace(self.listened());
                Ok(())
            }
            Err(e) => {
                host::unsubscribe(socket);
                Err(e)
            }
        }
    }

    /// The addresses whose value says the state of something: those of the states, or of the
    /// commands without one.
    fn listened(&self) -> VecDeque<u16> {
        let mut out = VecDeque::new();
        for t in &self.things {
            for (command, state) in states(t.kind) {
                if let Some(p) = t.point(*state).or_else(|| t.point(*command)) {
                    if !out.contains(&p.address) {
                        out.push_back(p.address);
                    }
                }
            }
        }
        out
    }

    /// Takes a packet; whether something shown changed.
    fn hear(&self, p: &[u8]) -> bool {
        let (Some((service, body)), Some(mut t)) = (frame::open(p), self.tunnel.get()) else { return false };
        match service {
            frame::DISCONNECT if body.first() == Some(&t.channel) => {
                let _ = host::send(t.socket, &frame::pack(frame::DISCONNECTED, &[t.channel, 0]));
                host::unsubscribe(t.socket);
                self.tunnel.set(None);
                false
            }
            frame::TUNNEL if body.len() > 4 && body[1] == t.channel => {
                let number = body[2];
                // One already heard was not acknowledged in time: it is again, and that is all.
                if number == t.heard || number == t.heard.wrapping_sub(1) {
                    let _ = host::send(t.socket, &frame::ack(t.channel, number));
                }
                if number != t.heard {
                    return false;
                }
                t.heard = t.heard.wrapping_add(1);
                self.tunnel.set(Some(t));
                frame::telegram(&body[4..]).is_some_and(|g| self.told(g))
            }
            _ => false,
        }
    }

    fn told(&self, g: frame::Telegram) -> bool {
        if g.what == What::Read {
            return false;
        }
        let mut changed = false;
        if g.what == What::Write && !g.ours {
            for t in self.things.iter().filter(|t| t.kind == Kind::Button && t.point(0).is_some_and(|p| p.address == g.to)) {
                let button = if g.data == Data::Small(0) { 2 } else { 1 };
                let reference = t.reference();
                host::pressed(&reference, button, "single");
                self.presses.borrow_mut().insert(reference, (button, host::now()));
                changed = true;
            }
        }
        if self.things.iter().any(|t| t.points.iter().flatten().any(|p| p.address == g.to)) {
            changed |= self.values.borrow_mut().insert(g.to, g.data.clone()) != Some(g.data);
        }
        changed
    }

    /// Sends a telegram, once more when the interface does not acknowledge it.
    fn send(&self, to: u16, what: What, data: &Data) -> Result<()> {
        self.connect()?;
        for _ in 0..2 {
            let Some(t) = self.tunnel.get() else { break };
            if host::send(t.socket, &frame::tunnel(t.channel, t.sent, to, what, data)).is_err() {
                break;
            }
            let until = host::now() + 2;
            while host::now() <= until {
                let Ok(p) = host::receive(t.socket, 1_000) else { break };
                match frame::open(&p) {
                    Some((frame::TUNNEL_ACK, b)) if b.len() >= 4 && b[1] == t.channel && b[2] == t.sent => {
                        // What came meanwhile moved the other number.
                        if let Some(mut now) = self.tunnel.get() {
                            now.sent = t.sent.wrapping_add(1);
                            self.tunnel.set(Some(now));
                        }
                        return Ok(());
                    }
                    _ => {
                        self.hear(&p);
                    }
                }
            }
        }
        self.drop_tunnel();
        Err(Error::Unreachable("the KNX interface does not answer".into()))
    }

    fn write(&self, t: &Thing, at: usize, data: &Data) -> Result<()> {
        let p = t.point(at).ok_or_else(|| Error::Invalid("this device has no group address for this".into()))?;
        self.send(p.address, What::Write, data)
    }

    /// The value of a command or of its state, when the bus told one.
    fn value(&self, t: &Thing, command: usize, state: usize, likely: u16) -> Option<f64> {
        let values = self.values.borrow();
        let of = |at: usize| t.point(at).and_then(|p| value::read(values.get(&p.address)?, p.dpt, likely));
        of(state).or_else(|| of(command))
    }

    fn device(&self, t: &Thing) -> DeviceInfo {
        let (kind, traits): (&str, &[&str]) = match t.kind {
            Kind::Light => ("light", &["light@1"]),
            Kind::Relay => ("switch.relay", &["switch.relay@1"]),
            Kind::Cover(kind) => (kind, &["cover.position@1"]),
            Kind::Thermostat => ("climate.zone", &["climate.zone@1"]),
            Kind::Number => ("other", &["generic.number@1"]),
            Kind::Measure(Quantity::Power) => ("energy.meter", &["energy.power@1"]),
            Kind::Measure(Quantity::Energy | Quantity::Other) | Kind::Detector("other") => ("sensor", &["generic.sensor@1"]),
            Kind::Measure(_) => ("sensor", &["environment.sensor@1"]),
            Kind::Detector("motion") => ("sensor.motion", &["sensor.motion@1"]),
            Kind::Detector("smoke") => ("sensor.smoke", &["sensor.smoke@1"]),
            Kind::Detector("leak") => ("sensor.leak", &["sensor.leak@1"]),
            Kind::Detector(_) => ("sensor.contact", &["sensor.contact@1"]),
            Kind::Scene(_) => ("other", &["generic.button@1"]),
            Kind::Button => ("button", &["button@1"]),
        };
        device(t.reference(), kind, traits, t.name.clone())
    }

    /// `None`: a measure the bus has not told yet.
    fn state(&self, t: &Thing) -> Option<State> {
        let mut s = State::new();
        let mut put = |k: &str, v: Value| s.insert(k.to_string(), v);
        match t.kind {
            Kind::Light => {
                let level = self.value(t, 2, 3, 5);
                let on = self.value(t, 0, 1, 1).map_or_else(|| level.is_some_and(|l| l > 0.0), |v| v != 0.0);
                put("on", json!(on));
                if let Some(l) = level.filter(|l| *l > 0.0) {
                    put("brightness", json!(l as i64));
                }
            }
            Kind::Relay => {
                put("on", json!(self.value(t, 0, 1, 1) == Some(1.0)));
            }
            Kind::Cover(_) => {
                // KNX counts what is closed. Without a position: where it was last sent.
                let moved = || {
                    let values = self.values.borrow();
                    let data = values.get(&t.point(0)?.address)?;
                    Some(if *data == Data::Small(0) { 100 } else { 0 })
                };
                let position = self.value(t, 2, 3, 5).map(|p| 100 - p as i64).or_else(moved);
                put("position", json!(position.unwrap_or(50)));
                put("stoppable", json!(t.point(1).is_some()));
            }
            Kind::Thermostat => {
                let (set, room) = (self.value(t, 0, 1, 9), self.value(t, 2, 2, 9));
                put("on", json!(true));
                put("demand", json!(matches!((set, room), (Some(s), Some(r)) if r < s)));
                put("setpoint", json!(set));
                put("room_temp", json!(room));
            }
            Kind::Number => {
                put("value", json!(self.value(t, 0, 1, 9)?));
                put("unit", json!("°C"));
                put("min", json!(5));
                put("max", json!(35));
                put("step", json!(0.5));
            }
            Kind::Measure(q) => {
                let dpt = t.point(0)?.dpt;
                let likely = match q {
                    Quantity::Power => 14,
                    Quantity::Energy => 13,
                    Quantity::Other => 5,
                    _ => 9,
                };
                let v = self.value(t, 0, 0, likely)?;
                let short = matches!(self.values.borrow().get(&t.point(0)?.address), Some(Data::Bytes(b)) if b.len() == 2);
                let round = |v: f64| (v * 1000.0).round() / 1000.0;
                match q {
                    Quantity::Temperature => put("temperature", json!(v)),
                    Quantity::Humidity => put("humidity", json!(v)),
                    Quantity::Illuminance => put("illuminance", json!(v)),
                    Quantity::Co2 => put("co2", json!(v)),
                    // In pascals.
                    Quantity::Pressure => put("pressure", json!(round(v / 100.0))),
                    // In two bytes, it is in kilowatts.
                    Quantity::Power => put("power", json!(round(if short { v * 1000.0 } else { v }))),
                    Quantity::Energy => {
                        put("unit", json!("kWh"));
                        put("value", json!(round(if dpt.is_some_and(|d| d.1 == 10) { v / 1000.0 } else { v })))
                    }
                    Quantity::Other => {
                        let unit = match dpt.map(|d| (d.0, d.1)) {
                            Some((5, 1)) => "%",
                            Some((5, 3)) => "°",
                            Some((9, 5)) => "m/s",
                            Some((9, 20)) => "mV",
                            Some((7, 12) | (9, 21)) => "mA",
                            Some((14, 19)) => "A",
                            Some((14, 27)) => "V",
                            _ => "",
                        };
                        if !unit.is_empty() {
                            put("unit", json!(unit));
                        }
                        put("value", json!(v))
                    }
                };
            }
            Kind::Detector(what) => {
                let on = self.value(t, 0, 0, 1)? != 0.0;
                match what {
                    "contact" => put("open", json!(on)),
                    "motion" => put("motion", json!(on)),
                    "smoke" => put("smoke", json!(on)),
                    "leak" => put("leak", json!(on)),
                    _ => {
                        put("text", json!(if on { "Oui" } else { "Non" }));
                        put("code", json!(if on { "yes" } else { "no" }))
                    }
                };
            }
            Kind::Scene(_) => {}
            Kind::Button => {
                put("buttons", json!(2));
                put("labels", json!(["ON", "OFF"]));
                if let Some((button, at)) = self.presses.borrow().get(&t.reference()) {
                    put("last_button", json!(button));
                    put("last_press", json!("single"));
                    put("last_at", json!(at));
                }
            }
        }
        s.retain(|_, v| !v.is_null());
        Some(s)
    }
}

/// Where the values of a kind are: the place of the command, and the one of its state.
fn states(kind: Kind) -> &'static [(usize, usize)] {
    match kind {
        Kind::Light => &[(0, 1), (2, 3)],
        Kind::Relay | Kind::Number => &[(0, 1)],
        // The way it was last sent is not kept by the bus.
        Kind::Cover(_) => &[(2, 3)],
        Kind::Thermostat => &[(0, 1), (2, 2)],
        Kind::Measure(_) | Kind::Detector(_) => &[(0, 0)],
        Kind::Scene(_) | Kind::Button => &[],
    }
}

impl Driver for Knx {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Knx {
            host: home_box::address(&config, None)?,
            things: plan::read(config["devices"].as_str().unwrap_or_default()).map_err(Error::Invalid)?,
            tunnel: Cell::new(None),
            alive: Cell::new(0),
            values: RefCell::default(),
            unread: RefCell::default(),
            presses: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.connect()?;
        let about = self.tunnel.get().and_then(|t| {
            host::send(t.socket, &frame::describe()).ok()?;
            frame::description(&self.answer(t.socket, frame::DESCRIPTION).ok()?)
        });
        let (name, serial) = about.unzip();
        Ok(Described {
            model: name.filter(|n| !n.is_empty()).map_or_else(|| "KNX".into(), |n| format!("KNX · {n}")),
            firmware: None,
            identity: serial.map(|s| format!("knx-{s}")),
            devices: self.things.iter().map(|t| self.device(t)).collect(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.connect()?;
        for _ in 0..ASKED_AT_ONCE {
            let Some(a) = self.unread.borrow_mut().pop_front() else { break };
            self.send(a, What::Read, &Data::Small(0))?;
        }
        Ok(self.things.iter().filter_map(|t| Some((t.reference(), self.state(t)?))).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let unknown = || Error::Unsupported(format!("{reference}: {trait_name}.{action}"));
        let t = self.things.iter().find(|t| t.reference() == reference).ok_or_else(unknown)?;
        let on = params.get("on").and_then(Value::as_bool);
        let number = |k: &str| params.get(k).and_then(Value::as_f64);
        let bit = |b: bool| Data::Small(u8::from(b));
        match (t.kind, trait_name, action) {
            (Kind::Light, "light", "set") => match (on, number("brightness")) {
                (Some(false), _) | (_, None) => self.write(t, 0, &bit(on != Some(false))),
                (_, Some(b)) if t.point(2).is_some() => self.write(t, 2, &value::percent(b.max(1.0))),
                _ => self.write(t, 0, &bit(true)),
            },
            (Kind::Relay, "switch.relay", "set") => self.write(t, 0, &bit(on.ok_or_else(|| Error::Invalid("on is required".into()))?)),
            (Kind::Cover(_), "cover.position", "set") => {
                let to = number("position").ok_or_else(|| Error::Invalid("position is required".into()))?;
                if t.point(2).is_some() && (t.point(0).is_none() || to > 0.0 && to < 100.0) {
                    self.write(t, 2, &value::percent(100.0 - to))
                } else {
                    self.write(t, 0, &bit(to < 50.0))
                }
            }
            // « Start or stop » stops with 0; a step and a stop of their own, with 1.
            (Kind::Cover(_), "cover.position", "stop") => self.write(t, 1, &bit(t.point(1).and_then(|p| p.dpt) != Some(value::Dpt(1, 10)))),
            (Kind::Thermostat, "climate.zone", "set") => match number("setpoint").or_else(|| number("heat_setpoint")) {
                Some(v) => self.write(t, 0, &value::float(v)),
                None => Err(Error::Invalid("only the setpoint of this thermostat can be changed".into())),
            },
            (Kind::Number, "generic.number", "set") => self.write(t, 0, &value::float(number("value").ok_or_else(|| Error::Invalid("value is required".into()))?)),
            (Kind::Scene(n), "generic.button", "press") => self.write(t, 0, &Data::Bytes(vec![n - 1])),
            _ => Err(unknown()),
        }?;
        // The bus tells what it did; an actuator without a state address says nothing more.
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.tunnel.get().is_some_and(|t| t.socket == subscription) && self.hear(data) {
            host::changed();
        }
        Ok(())
    }

    fn scenes(&self) -> Result<Vec<Scene>> {
        let scene = |t: &Thing| matches!(t.kind, Kind::Scene(_)).then(|| Scene { id: t.reference(), name: t.name.clone(), room: None, references: vec![] });
        Ok(self.things.iter().filter_map(scene).collect())
    }

    fn activate_scene(&self, id: &str) -> Result<()> {
        self.act(id, "generic.button", "press", &State::new())
    }

    fn diagnostic(&self) -> Result<Value> {
        let values = self.values.borrow();
        Ok(json!({
            "connected": self.tunnel.get().is_some(),
            "devices": self.things.iter().map(|t| format!("{:?} {:?}", t.kind, t.points)).collect::<Vec<_>>(),
            "values": values.iter().map(|(a, d)| (plan::written(*a, '/'), format!("{d:?}"))).collect::<BTreeMap<_, _>>(),
        }))
    }

    fn close(&self) {
        self.drop_tunnel();
    }

    fn identify(_host: &str, announced: Option<&Value>) -> Option<Found> {
        let hex = announced?["udp"]["reply"].as_str()?;
        let reply: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()).collect::<Option<_>>()?;
        let (service, body) = frame::open(&reply)?;
        let (name, serial) = frame::description(body).filter(|_| service == frame::DESCRIPTION)?;
        Some(Found { model: format!("KNX · {name}").trim_end_matches([' ', '·']).into(), device_id: Some(format!("knx-{serial}")), ..Found::default() })
    }
}

module!(Knx);
