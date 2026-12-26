//! The VELUX KLF 200 gateway: the io-homecontrol products paired with it (VELUX windows, shutters
//! and blinds, Somfy io shutters, gates and lights), on the local network: TLS, port 51200, a
//! certificate of its own.
//!
//!   3000 password → 3001             0202 → 0203, one 0204 for each product, 0205
//!   0240 the changes are told → 0241 0211 a product moves
//!   0300 command → 0301              0312 limits (the rain) → 0313, 0314
//!   040C → 040D, 040E the programs   0412 runs one → 0413
//!
//! It keeps two connections at most, ends one which says nothing for 15 minutes, and stops
//! answering until it is restarted when connections are dropped too often: one is kept open.

mod frame;
mod node;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, Scene, State, Value};
use frame::{pack, Reader};
use node::{Kind, Node, FULL};
use std::cell::{Cell, RefCell};

const PORT: u16 = 51_200;
const TIMEOUT_MS: u32 = 10_000;
/// The list is read again this often, which also keeps the connection open.
const LIST_S: i64 = 300;

const ERROR: u16 = 0x0000;
const GET_VERSION: u16 = 0x0008;
const LIST: u16 = 0x0202;
const LIST_ITEM: u16 = 0x0204;
const LIST_END: u16 = 0x0205;
const LISTED: u16 = 0x0203;
const MOVED: u16 = 0x0211;
const MONITOR: u16 = 0x0240;
const COMMAND: u16 = 0x0300;
const LIMITS: u16 = 0x0312;
const LIMIT: u16 = 0x0314;
const SCENES: u16 = 0x040c;
const SCENES_ITEM: u16 = 0x040e;
const RUN_SCENE: u16 = 0x0412;
const PASSWORD: u16 = 0x3000;

/// The values of a position which are none.
const CURRENT: u16 = 0xd200;
const IGNORE: u16 = 0xd400;

pub struct Klf200 {
    host: String,
    password: String,
    socket: Cell<Option<u32>>,
    reader: RefCell<Reader>,
    nodes: RefCell<Vec<Node>>,
    listed: Cell<i64>,
    session: Cell<u16>,
}

fn unexpected() -> Error {
    Error::Unreachable("KLF 200: unexpected answer".into())
}

impl Klf200 {
    fn drop_socket(&self) {
        if let Some(s) = self.socket.take() {
            host::unsubscribe(s);
        }
        self.reader.take();
        self.listed.set(0);
    }

    /// What it says on its own, at any time.
    fn told(&self, command: u16, p: &[u8]) -> bool {
        if command != MOVED {
            return false;
        }
        let mut nodes = self.nodes.borrow_mut();
        if let Some(n) = p.first().and_then(|id| nodes.iter_mut().find(|n| n.id == *id)) {
            n.moved(p);
        }
        true
    }

    /// Sends a request and gives the answers to `on`, until it returns true.
    fn ask(&self, socket: u32, command: u16, payload: &[u8], mut on: impl FnMut(u16, &[u8]) -> Result<bool>) -> Result<()> {
        host::send(socket, &pack(command, payload))?;
        let until = host::now() + i64::from(TIMEOUT_MS / 1000);
        while host::now() <= until {
            let data = host::receive(socket, TIMEOUT_MS)?;
            let frames = self.reader.borrow_mut().feed(&data);
            let mut done = false;
            for (c, p) in frames {
                if done || self.told(c, &p) {
                    self.told(c, &p);
                } else if c == ERROR {
                    return Err(match p.first() {
                        Some(7) => Error::Unreachable("the KLF 200 is busy, try again in a moment".into()),
                        Some(12) => Error::Unreachable("the KLF 200 asks for its password again".into()),
                        code => Error::Invalid(format!("KLF 200: error {}", code.copied().unwrap_or_default())),
                    });
                } else {
                    done = on(c, &p)?;
                }
            }
            if done {
                return Ok(());
            }
        }
        Err(Error::Unreachable("the KLF 200 does not answer".into()))
    }

    /// The payload of the answer to a request, whose number follows its own.
    fn call(&self, socket: u32, command: u16, payload: &[u8]) -> Result<Vec<u8>> {
        let mut out = vec![];
        self.ask(socket, command, payload, |c, p| {
            out = p.to_vec();
            Ok(c == command + 1)
        })?;
        Ok(out)
    }

    fn connect(&self) -> Result<u32> {
        if let Some(s) = self.socket.get() {
            return Ok(s);
        }
        let s = host::subscribe(&format!("tls://{}:{PORT}", self.host))
            .map_err(|_| Error::Unreachable("the KLF 200 does not answer: check its network cable, then restart it (it stops listening at times)".into()))?;
        self.socket.set(Some(s));
        self.reader.take();
        let mut password = self.password.as_bytes().to_vec();
        password.resize(32, 0);
        if self.call(s, PASSWORD, &password)?.first() != Some(&0) {
            self.drop_socket();
            return Err(Error::Invalid("the KLF 200 refuses the password: it is the one of its Wi-Fi, written under the box".into()));
        }
        self.call(s, MONITOR, &[])?;
        Ok(s)
    }

    /// With the connection, which is dropped when it no longer works.
    fn with<T>(&self, f: impl Fn(u32) -> Result<T>) -> Result<T> {
        let out = self.connect().and_then(&f);
        if matches!(out, Err(Error::Unreachable(_))) {
            self.drop_socket();
        }
        out
    }

    fn session(&self) -> [u8; 2] {
        self.session.set(self.session.get().wrapping_add(1));
        self.session.get().to_be_bytes()
    }

    fn list(&self, s: u32) -> Result<()> {
        let mut found: Vec<Node> = vec![];
        self.ask(s, LIST, &[], |c, p| {
            if c == LIST_ITEM {
                found.extend(Node::read(p));
            }
            // An empty table is refused, and nothing follows.
            Ok(c == LIST_END || c == LISTED && p.first() == Some(&1))
        })?;
        found.sort_by_key(|n| n.id);
        for n in &mut found {
            if n.rain_sensor {
                n.raining = self.raining(s, n.id)?;
            }
            n.slats = self.nodes.borrow().iter().find(|o| o.id == n.id).and_then(|o| o.slats);
        }
        self.nodes.replace(found);
        self.listed.set(host::now());
        Ok(())
    }

    /// Under the rain, the window limits how far it opens.
    fn raining(&self, s: u32, id: u8) -> Result<Option<bool>> {
        let mut p = self.session().to_vec();
        p.extend([1, id]);
        p.resize(23, 0);
        p.extend([0, 0]);
        let mut out = None;
        let asked = self.ask(s, LIMITS, &p, |c, p| {
            if c == LIMITS + 1 {
                return Ok(p.get(2) == Some(&0));
            }
            if c == LIMIT && p.len() >= 6 && p[2] == id {
                let least = u16::from_be_bytes([p[4], p[5]]);
                out = (least <= FULL).then(|| f64::from(least) / 512.0 >= 88.0);
                return Ok(true);
            }
            Ok(false)
        });
        // A window out of reach does not hide the others.
        match asked {
            Err(Error::Unreachable(e)) if self.socket.get().is_none() => Err(Error::Unreachable(e)),
            _ => Ok(out),
        }
    }

    fn refresh(&self) -> Result<()> {
        if self.socket.get().is_some() && host::now() - self.listed.get() < LIST_S {
            return Ok(());
        }
        self.with(|s| self.list(s))
    }

    /// The main parameter of a product, and its slats (the third of the others).
    fn command(&self, id: u8, main: u16, slats: Option<u16>) -> Result<()> {
        self.with(|s| {
            let mut p = self.session().to_vec();
            // Asked by a person, with the priority of one; the main parameter leads.
            p.extend([1, 3, 0, if slats.is_some() { 0x20 } else { 0 }, 0]);
            p.extend(main.to_be_bytes());
            p.extend([0; 4]);
            p.extend(slats.unwrap_or_default().to_be_bytes());
            p.extend([0; 26]);
            p.extend([1, id]);
            p.resize(66, 0);
            match self.call(s, COMMAND, &p)?.get(2) {
                Some(1) => Ok(()),
                Some(_) => Err(Error::Invalid("the KLF 200 refuses this command".into())),
                None => Err(unexpected()),
            }
        })
    }

    fn parts(&self) -> Vec<(breezone_module_sdk::DeviceInfo, State)> {
        self.nodes.borrow().iter().flat_map(Node::parts).collect()
    }
}

fn number(params: &State, k: &str) -> Result<f64> {
    params.get(k).and_then(Value::as_f64).ok_or_else(|| Error::Invalid(format!("{k} is required")))
}

impl Driver for Klf200 {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let password = secret.as_ref().and_then(|s| s["password"].as_str()).map(str::trim).unwrap_or_default();
        if password.is_empty() || password.len() > 32 {
            return Err(Error::Invalid("the password of the KLF 200 is required: the one of its Wi-Fi, written under the box".into()));
        }
        Ok(Klf200 {
            host: home_box::address(&config, None)?,
            password: password.into(),
            socket: Cell::new(None),
            reader: RefCell::default(),
            nodes: RefCell::default(),
            listed: Cell::new(0),
            session: Cell::new(0),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.with(|s| self.list(s))?;
        let v = self.with(|s| self.call(s, GET_VERSION, &[]))?;
        let firmware = (v.len() >= 6).then(|| v[..6].iter().map(u8::to_string).collect::<Vec<_>>().join("."));
        Ok(Described { model: "VELUX KLF 200".into(), firmware, identity: None, devices: self.parts().into_iter().map(|(d, _)| d).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(self.parts().into_iter().map(|(d, s)| (d.reference, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.refresh()?;
        let (base, part) = reference.split_once('/').unwrap_or((reference, ""));
        let unknown = || Error::Unsupported(format!("{reference}: {trait_name}.{action}"));
        let id: u8 = base.strip_prefix("node").and_then(|n| n.parse().ok()).ok_or_else(unknown)?;
        let kind = self.nodes.borrow().iter().find(|n| n.id == id).map(|n| n.kind);
        let kind = kind.ok_or_else(|| Error::Invalid("this product is no longer paired with the KLF 200".into()))?;
        let on = params.get("on").and_then(Value::as_bool);
        let mut slats = None;
        let main = match (kind, part, trait_name, action) {
            (Kind::Cover(..), "", "cover.position", "set") => {
                let main = node::raw(number(params, "position")?);
                // Fully open, the slats are gathered: they have to lie flat.
                if let Kind::Cover(_, true) = kind {
                    slats = Some(if main == 0 { 0 } else { IGNORE });
                }
                main
            }
            (Kind::Cover(..), "", "cover.position", "stop") => CURRENT,
            (Kind::Cover(_, true), "slats", "generic.number", "set") => {
                let v = number(params, "value")?;
                self.command(id, IGNORE, Some(node::raw(v)))?;
                if let Some(n) = self.nodes.borrow_mut().iter_mut().find(|n| n.id == id) {
                    n.slats = Some(v.round().clamp(0.0, 100.0) as u8);
                }
                host::changed();
                return Ok(());
            }
            (Kind::Dimmer, "", "light", "set") => match (on, params.get("brightness").and_then(Value::as_f64)) {
                (Some(false), _) => FULL,
                (_, Some(b)) => node::raw(b),
                _ => 0,
            },
            (Kind::Light, "", "light", "set") | (Kind::Switch, "", "switch.relay", "set") if on.is_some() => {
                if on == Some(true) {
                    0
                } else {
                    FULL
                }
            }
            _ => return Err(unknown()),
        };
        self.command(id, main, slats)?;
        if main <= FULL {
            if let Some(n) = self.nodes.borrow_mut().iter_mut().find(|n| n.id == id) {
                n.sent(main);
            }
        }
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.socket.get() != Some(subscription) {
            return Ok(());
        }
        let frames = self.reader.borrow_mut().feed(data);
        let mut changed = false;
        for (c, p) in frames {
            changed |= self.told(c, &p);
        }
        if changed {
            host::changed();
        }
        Ok(())
    }

    fn scenes(&self) -> Result<Vec<Scene>> {
        self.with(|s| {
            let mut out = vec![];
            self.ask(s, SCENES, &[], |c, p| {
                if c == SCENES + 1 {
                    return Ok(p.first() == Some(&0));
                }
                if c != SCENES_ITEM || p.is_empty() {
                    return Ok(false);
                }
                for item in p[1..].chunks(65).filter(|i| i.len() == 65).take(p[0].into()) {
                    out.push(Scene { id: item[0].to_string(), name: node::name(&item[1..]), room: None, references: vec![] });
                }
                Ok(p.last() == Some(&0))
            })?;
            out.retain(|s| !s.name.is_empty());
            Ok(out)
        })
    }

    fn activate_scene(&self, id: &str) -> Result<()> {
        let id: u8 = id.parse().map_err(|_| Error::Invalid("invalid scene".into()))?;
        self.with(|s| {
            let mut p = self.session().to_vec();
            p.extend([1, 3, id, 0]);
            match self.call(s, RUN_SCENE, &p)?.first() {
                Some(0) => Ok(()),
                _ => Err(Error::Invalid("the KLF 200 refuses this command".into())),
            }
        })
    }

    fn diagnostic(&self) -> Result<Value> {
        Ok(json!({"products": self.nodes.borrow().iter().map(|n| format!("{n:?}")).collect::<Vec<_>>()}))
    }

    fn close(&self) {
        self.drop_socket();
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        // Its port is its own; without its password, it answers any request by an error in its form.
        if announced.is_some() {
            return None;
        }
        let s = host::subscribe(&format!("tls://{host_}:{PORT}")).ok()?;
        let answered = host::send(s, &pack(GET_VERSION, &[])).ok().and_then(|()| host::receive(s, 3_000).ok()).is_some_and(|d| !Reader::default().feed(&d).is_empty());
        host::unsubscribe(s);
        answered.then(|| Found { model: "VELUX KLF 200".into(), note: Some("mot de passe : celui de son Wi-Fi, écrit sous le boîtier".into()), ..Found::default() })
    }
}

module!(Klf200);
