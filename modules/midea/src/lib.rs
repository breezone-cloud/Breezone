//! Midea air conditioners and the brands built on the same Wi-Fi module (Comfee, Inventor,
//! Kaisai, Qlima, some Carrier, Toshiba and Electrolux…), on the local network, as `msmart-ng`
//! (Home Assistant) speaks to them.
//!
//! The first modules (« V2 ») answer whoever asks. The recent ones (« V3 ») want a key only
//! Midea's cloud gives: Breezone asks it once with the user's own account and keeps it.

pub mod cloud;
pub mod packet;
pub mod state;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, module, Described, Driver, Error, Found, Result, State, Value};
use cloud::Key;
use serde_json::json;
use std::cell::{Cell, RefCell};

use breezone_module_sdk::serde_json;

const SEARCH_PORTS: [u16; 2] = [6445, 20086];
const AIR_CONDITIONER: u8 = 0xac;
const SEARCH_MS: u32 = 1500;
const ANSWER_MS: u32 = 3000;
/// A unit may tell other things before it answers.
const HEARD: usize = 8;
/// A session is worth twelve hours to the unit.
const SESSION_S: i64 = 11 * 3600;
/// The unit takes nothing right after a handshake.
const SETTLE_MS: u32 = 1000;
/// Before asking the cloud again: too many refusals would lock the account.
const RETRY_S: i64 = 1800;
/// What a unit takes, in °C.
const MIN_C: f64 = 16.0;
const MAX_C: f64 = 30.0;

pub const REFUSED: &str = "Midea: the account gives no key for this unit (wrong e-mail or password, or unit not in this account)";
pub const ACCOUNT: &str = "Midea: this recent unit needs the e-mail and password of the MSmartHome or NetHome Plus account, once, to get its key";
const OTHER: &str = "Midea: this device is not an air conditioner";

struct Link {
    subscription: u32,
    session: Option<[u8; 32]>,
    until: i64,
    count: u16,
    buffer: Vec<u8>,
}

impl Drop for Link {
    fn drop(&mut self) {
        host::unsubscribe(self.subscription);
    }
}

impl Link {
    fn counted(&mut self) -> u16 {
        self.count = (self.count + 1) & 0xfff;
        self.count
    }

    fn next(&mut self, v3: bool) -> Result<Vec<u8>> {
        loop {
            if let Some(p) = packet::cut(&mut self.buffer, v3) {
                return Ok(p);
            }
            self.buffer.extend(host::receive(self.subscription, ANSWER_MS)?);
        }
    }
}

pub struct Midea {
    host: String,
    account: Option<(String, String)>,
    unit: RefCell<Option<packet::Unit>>,
    link: RefCell<Option<Link>>,
    count: Cell<u8>,
    /// The cloud refused: why, and when to ask again.
    refused: RefCell<Option<(i64, Error)>>,
}

fn bytes(text: &str) -> Vec<u8> {
    hex::decode(text).unwrap_or_default()
}

fn search(address: &str) -> Option<packet::Unit> {
    SEARCH_PORTS.into_iter().find_map(|port| {
        let sub = host::udp(&format!("udp://{address}:{port}")).ok()?;
        let found = (|| {
            host::send(sub, &bytes(packet::HELLO)).ok()?;
            packet::unit(&host::receive(sub, SEARCH_MS).ok()?)
        })();
        host::unsubscribe(sub);
        found
    })
}

pub fn mode_of(code: u8) -> &'static str {
    match code {
        2 => "cooling",
        3 | 6 => "dry",
        4 => "heating",
        5 => "fan",
        _ => "auto",
    }
}

fn code_of(mode: &str) -> Option<u8> {
    Some(match mode {
        "auto" => 1,
        "cooling" => 2,
        "dry" => 3,
        "heating" => 4,
        "fan" => 5,
        _ => return None,
    })
}

fn stamp() -> [u8; 8] {
    let [y, mo, d, h, mi, s] = cloud::clock(host::now());
    [0, s, mi, h, d, mo, y % 100, y / 100].map(|v| u8::try_from(v).unwrap_or_default())
}

impl Midea {
    fn new(address: &str, account: Option<(String, String)>) -> Self {
        Midea { host: address.to_string(), account, unit: RefCell::default(), link: RefCell::default(), count: Cell::default(), refused: RefCell::default() }
    }

    fn unit(&self) -> Result<packet::Unit> {
        if let Some(u) = self.unit.borrow().clone() {
            return Ok(u);
        }
        let u = search(&self.host).ok_or_else(|| Error::Unreachable(format!("no Midea unit answers at {}", self.host)))?;
        if u.kind != AIR_CONDITIONER {
            return Err(Error::Unsupported(OTHER.into()));
        }
        *self.unit.borrow_mut() = Some(u.clone());
        Ok(u)
    }

    fn connect(&self, u: &packet::Unit) -> Result<Link> {
        let subscription = host::subscribe(&format!("tcp://{}:{}", self.host, u.port))?;
        Ok(Link { subscription, session: None, until: i64::MAX, count: 0, buffer: vec![] })
    }

    /// A connection opened with `key`; `None` when the unit refuses it.
    fn shake(&self, u: &packet::Unit, key: &Key) -> Result<Option<Link>> {
        let mut link = self.connect(u)?;
        let count = link.counted();
        host::send(link.subscription, &packet::handshake(count, &key.token)?)?;
        let Some(session) = packet::session_key(&link.next(true)?, &key.key) else { return Ok(None) };
        link.session = Some(session);
        link.until = host::now() + SESSION_S;
        host::wait(SETTLE_MS);
        Ok(Some(link))
    }

    fn open_v3(&self, u: &packet::Unit) -> Result<Link> {
        if let Some(key) = cloud::kept(u.id) {
            if let Some(link) = self.shake(u, &key)? {
                return Ok(link);
            }
        }
        if let Some((until, why)) = &*self.refused.borrow() {
            if host::now() < *until {
                return Err(why.clone());
            }
        }
        let (email, password) = self.account.as_ref().ok_or_else(|| Error::Invalid(ACCOUNT.into()))?;
        let refused = |why: Error| {
            *self.refused.borrow_mut() = Some((host::now() + RETRY_S, why.clone()));
            why
        };
        let keys = cloud::fetch(email, password, u.id).map_err(|e| if matches!(e, Error::Invalid(_)) { refused(e) } else { e })?;
        for key in keys {
            if let Some(link) = self.shake(u, &key)? {
                cloud::keep(u.id, &key);
                return Ok(link);
            }
        }
        Err(refused(Error::Invalid(REFUSED.into())))
    }

    /// Sends a frame and waits for the state the unit answers with.
    fn tell(&self, link: &mut Link, u: &packet::Unit, frame: &[u8]) -> Result<state::Unit> {
        let packet = packet::wrap(u.id, frame, stamp())?;
        let count = link.counted();
        let data = match &link.session {
            Some(s) => packet::seal(count, s, &packet)?,
            None => packet,
        };
        host::send(link.subscription, &data)?;
        for _ in 0..HEARD {
            let mut p = link.next(u.v3)?;
            if let Some(s) = &link.session {
                p = packet::open(&p, s)?;
            }
            if let Some(s) = packet::unwrap(&p).ok().and_then(|f| state::read(&f)) {
                return Ok(s);
            }
        }
        Err(Error::Invalid("Midea: the unit does not tell its state".into()))
    }

    /// The same, on the connection kept, opened again once when it is lost.
    fn call(&self, frame: &[u8]) -> Result<state::Unit> {
        let kept = self.link.borrow_mut().take().filter(|l| host::now() < l.until);
        let u = self.unit()?;
        if let Some(mut link) = kept {
            if let Ok(s) = self.tell(&mut link, &u, frame) {
                *self.link.borrow_mut() = Some(link);
                return Ok(s);
            }
        }
        let done = (if u.v3 { self.open_v3(&u) } else { self.connect(&u) }).and_then(|mut link| Ok((self.tell(&mut link, &u, frame)?, link)));
        match done {
            Ok((s, link)) => {
                *self.link.borrow_mut() = Some(link);
                Ok(s)
            }
            Err(e) => {
                // Another unit may have taken its address.
                *self.unit.borrow_mut() = None;
                Err(e)
            }
        }
    }

    fn counted(&self) -> u8 {
        self.count.set(self.count.get().wrapping_add(1));
        self.count.get()
    }

    fn state(&self) -> Result<state::Unit> {
        self.call(&state::ask(self.counted()))
    }
}

impl Driver for Midea {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let text = |v: &Value| v.as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
        let address = text(&config["host"]).ok_or_else(|| Error::Invalid("the address of the Midea unit is required".into()))?;
        let password = secret.as_ref().and_then(|s| s["password"].as_str()).filter(|p| !p.is_empty()).map(str::to_string);
        Ok(Midea::new(&address, text(&config["email"]).zip(password)))
    }

    fn describe(&self) -> Result<Described> {
        // The key is asked for here: an account refused is told when the unit is added.
        self.state()?;
        let u = self.unit()?;
        Ok(Described {
            model: "Midea".into(),
            firmware: None,
            identity: Some(format!("midea-{}", u.id)),
            devices: vec![device("unit", "climate.zone", &["climate.zone@1"], "Climatiseur Midea")],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let s = self.state()?;
        let mut st = State::new();
        st.insert("on".into(), json!(s.on));
        st.insert("mode".into(), json!(if s.on { mode_of(s.mode) } else { "stop" }));
        st.insert("setpoint".into(), json!(s.setpoint));
        if let Some(t) = s.room {
            st.insert("room_temp".into(), json!(t));
        }
        match s.fan {
            v @ 1..=100 => _ = st.insert("speed".into(), json!(v)),
            state::AUTO_FAN => _ = st.insert("speed".into(), json!(0)),
            _ => {}
        }
        st.insert("demand".into(), json!(s.on));
        Ok(vec![("unit".into(), st)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (reference, trait_name, action) != ("unit", "climate.zone", "set") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let before = self.state()?;
        let mut s = before.clone();
        match (params.get("on").and_then(Value::as_bool), params.get("mode").and_then(Value::as_str)) {
            (_, Some("stop")) | (Some(false), None) => s.on = false,
            (on, Some(m)) => {
                s.mode = code_of(m).ok_or_else(|| Error::Unsupported(format!("Midea: no mode {m}")))?;
                s.on = on != Some(false);
            }
            (Some(true), None) => s.on = true,
            (None, None) => {}
        }
        if let Some(t) = params.get("setpoint").and_then(Value::as_f64) {
            s.setpoint = ((t * 2.0).round() / 2.0).clamp(MIN_C, MAX_C);
        }
        if let Some(v) = params.get("speed").and_then(Value::as_f64) {
            // Its five speeds: every unit takes them, not all the values between.
            s.fan = if v <= 0.0 { state::AUTO_FAN } else { ((v / 20.0).ceil().clamp(1.0, 5.0) * 20.0) as u8 };
        }
        if s == before && params.is_empty() {
            return Err(Error::Invalid("nothing to change".into()));
        }
        self.call(&state::set(&s, self.counted()))?;
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let u = self.unit()?;
        let s = self.state()?;
        Ok(json!({"kind": format!("{:#04x}", u.kind), "protocol": if u.v3 { 3 } else { 2 }, "state": format!("{s:?}")}))
    }

    fn identify(address: &str, announced: Option<&Value>) -> Option<Found> {
        let u = match announced.and_then(|a| a.get("udp")?.get("reply")?.as_str()) {
            Some(reply) => packet::unit(&bytes(reply))?,
            None => search(address)?,
        };
        Some(Found { model: "Midea".into(), device_id: Some(u.id.to_string()), unsupported: u.kind != AIR_CONDITIONER, ..Found::default() })
    }

    fn close(&self) {
        *self.link.borrow_mut() = None;
    }
}

module!(Midea);
