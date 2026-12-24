//! What hears the sensors: a device of the local network that passes on the advertisements it
//! receives.
//!
//! * An ESP32 running ESPHome with `bluetooth_proxy:`, through its native API: raw advertisements,
//!   once subscribed to (66, then 93). It serves one client at a time, the last to ask.
//! * A Shelly of the second generation or later, through its WebSocket: a script of Breezone
//!   (`relay.js`), put on it the first time, sends the advertisements of the sensors as events.

use crate::advert::{address_of, Address};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_module_esphome_api::{decode, handshake, take_frame, Field, Fields, Link, Msg};
use breezone_module_sdk::{host, json, serde_json, Error, Result, Value};

pub const EVENT: &str = "breezone-bluetooth";
const SCRIPT: &str = include_str!("relay.js");
/// The most a Shelly takes of a script at once.
const CHUNK: usize = 1024;
const ANSWER_MS: u32 = 8_000;
/// The relay is asked this often whether it is still there; silent for longer than `SILENT_S`:
/// the connection is over.
const PING_S: i64 = 30;
const SILENT_S: i64 = 95;
/// The raw advertisements, among what a proxy can do.
const RAW: u64 = 1 << 5;

/// An advertisement as a relay heard it.
#[derive(Debug, Clone, PartialEq)]
pub struct Advert {
    pub address: Address,
    pub data: Vec<u8>,
}

pub struct Shelly {
    subscription: u32,
    script: i64,
    asked: i64,
    last_heard: i64,
    last_ping: i64,
}

pub enum Line {
    EspHome(Box<Link>),
    Shelly(Shelly),
}

/// A connection opened: the line, and the name of the relay.
pub struct Opened {
    pub line: Line,
    pub name: String,
}

/// Opens the line of a relay, whichever it is: a Shelly says so on its web page. An address with
/// a port is that of an ESPHome node.
pub fn open(address: &str, keys: &[String]) -> Result<Opened> {
    if !address.contains(':') {
        if let Ok((200, info)) = host::get_json(&format!("http://{address}/shelly"), 2_000) {
            if info["gen"].as_u64().is_some_and(|g| g >= 2) {
                return open_shelly(address, &info);
            }
            if info["type"].is_string() && info["mac"].is_string() {
                return Err(Error::Unsupported("Bluetooth : ce Shelly de première génération n'a pas de Bluetooth".into()));
            }
        }
    }
    open_esphome(address, keys)
}

// ESPHome ------------------------------------------------------------------------------------

/// Each key in turn, then in clear: the relays may each have their own.
fn open_esphome(address: &str, keys: &[String]) -> Result<Opened> {
    let mut refused = None;
    for key in keys.iter().map(Some).chain([None]) {
        let mut link = Link::open_to(address)?;
        match session(&mut link, key.map(String::as_str)) {
            Ok(name) => return Ok(Opened { line: Line::EspHome(Box::new(link)), name }),
            Err(e) => {
                host::unsubscribe(link.subscription);
                // Another key, or none, may do; anything else will not change.
                if !matches!(e, Error::Invalid(_)) {
                    return Err(e);
                }
                // With keys, « refused » says more than « give its key ».
                refused.get_or_insert(e);
            }
        }
    }
    Err(refused.unwrap_or_else(|| Error::Unreachable("ESPHome: no answer".into())))
}

fn session(link: &mut Link, key: Option<&str>) -> Result<String> {
    if let Some(k) = key {
        handshake(link, k)?;
    }
    link.hello()?;
    let (kind, _) = link.next_message()?;
    if kind != 2 {
        return Err(Error::Unreachable(format!("ESPHome: unexpected answer {kind}")));
    }
    link.send(9, &[])?;
    let node = loop {
        let (kind, msg) = link.next_message()?;
        if kind == 10 {
            break Fields(decode(&msg));
        }
    };
    if node.uint(15) & RAW == 0 {
        return Err(Error::Unsupported("Bluetooth : cet appareil ESPHome ne relaie pas le Bluetooth : ajoutez « bluetooth_proxy: » à sa configuration".into()));
    }
    link.send(66, &Msg::default().varint(1, 1).0)?;
    let friendly = node.string(13);
    Ok(if friendly.is_empty() { node.string(2) } else { friendly })
}

/// The advertisements of a message 93.
fn adverts_of(message: &[u8]) -> impl Iterator<Item = Advert> {
    decode(message).into_iter().filter_map(|(n, f)| {
        let (1, Field::Bytes(one)) = (n, f) else { return None };
        let mut advert = Advert { address: [0; 6], data: vec![] };
        for (n, f) in decode(&one) {
            match (n, f) {
                (1, Field::Varint(a)) => advert.address.copy_from_slice(&a.to_be_bytes()[2..]),
                (4, Field::Bytes(d)) => advert.data = d,
                _ => {}
            }
        }
        Some(advert)
    })
}

// Shelly -------------------------------------------------------------------------------------

fn shelly(e: impl std::fmt::Display) -> Error {
    Error::Unreachable(format!("Shelly: {e}"))
}

impl Shelly {
    /// Asks and waits for the answer; the events that come meanwhile are left out.
    fn call(&mut self, method: &str, params: Value) -> Result<Value> {
        self.asked += 1;
        // The first question with a `src` makes the Shelly send its events here.
        let question = json!({"id": self.asked, "src": EVENT, "method": method, "params": params});
        host::send(self.subscription, question.to_string().as_bytes())?;
        // Bounded: a Shelly with much to tell never falls silent.
        for _ in 0..200 {
            let data = host::receive(self.subscription, ANSWER_MS).map_err(|_| shelly("no answer"))?;
            let Ok(mut answer) = serde_json::from_slice::<Value>(&data) else { continue };
            if answer["id"].as_i64() != Some(self.asked) {
                continue;
            }
            return match answer["error"]["code"].as_i64() {
                None => Ok(answer["result"].take()),
                Some(401) => Err(Error::Invalid("Bluetooth : ce Shelly est protégé par un mot de passe : retirez-le pour qu'il serve de relais".into())),
                Some(404) => Err(Error::Unsupported("Bluetooth : ce Shelly ne peut pas servir de relais (pas de scripts)".into())),
                Some(code) => Err(shelly(format!("{method}: {code} {}", answer["error"]["message"].as_str().unwrap_or_default()))),
            };
        }
        Err(shelly("no answer"))
    }

    /// The script of Breezone on the Shelly: its id, and whether it runs.
    fn script(&mut self) -> Result<Option<(i64, bool)>> {
        let list = self.call("Script.List", json!({}))?;
        let ours = list["scripts"].as_array().into_iter().flatten().find(|s| s["name"] == EVENT);
        Ok(ours.and_then(|s| Some((s["id"].as_i64()?, s["running"] == true))))
    }

    /// Whether the script on the Shelly is this one.
    fn up_to_date(&mut self, id: i64) -> Result<bool> {
        let mut code = String::new();
        // Longer than ours: another one.
        while code.len() <= SCRIPT.len() {
            // No code yet is an error.
            let part = match self.call("Script.GetCode", json!({"id": id, "offset": code.len()})) {
                Ok(p) => p,
                Err(Error::Unreachable(e)) if e.contains("Script.GetCode") => return Ok(false),
                Err(e) => return Err(e),
            };
            let text = part["data"].as_str().unwrap_or_default();
            code.push_str(text);
            if text.is_empty() || part["left"].as_u64().unwrap_or(0) == 0 {
                break;
            }
        }
        Ok(code == SCRIPT)
    }

    /// Puts the script on it and starts it, when it is not there already.
    fn prepare(&mut self) -> Result<()> {
        // The latest firmwares have no such setting: it is on when a script listens.
        if self.call("BLE.GetConfig", json!({}))?["enable"] == false {
            return Err(Error::Invalid("Bluetooth : le Bluetooth de ce Shelly est éteint : activez-le dans ses réglages".into()));
        }
        let (id, running) = match self.script()? {
            Some(s) => s,
            None => (self.call("Script.Create", json!({"name": EVENT}))?["id"].as_i64().ok_or_else(|| shelly("no script"))?, false),
        };
        self.script = id;
        let mut start = !running;
        if !self.up_to_date(id)? {
            if running {
                self.call("Script.Stop", json!({"id": id}))?;
            }
            for (i, part) in SCRIPT.as_bytes().chunks(CHUNK).enumerate() {
                self.call("Script.PutCode", json!({"id": id, "code": String::from_utf8_lossy(part), "append": i > 0}))?;
            }
            start = true;
        }
        if start {
            self.call("Script.Start", json!({"id": id}))?;
        }
        Ok(())
    }
}

fn connect_shelly(address: &str) -> Result<Shelly> {
    let now = host::now();
    Ok(Shelly { subscription: host::subscribe(&format!("ws://{address}/rpc"))?, script: 0, asked: 0, last_heard: now, last_ping: now })
}

fn open_shelly(address: &str, info: &Value) -> Result<Opened> {
    let mut line = connect_shelly(address)?;
    if let Err(e) = line.prepare() {
        host::unsubscribe(line.subscription);
        return Err(e);
    }
    let name = info["name"].as_str().filter(|n| !n.is_empty()).or_else(|| info["id"].as_str()).unwrap_or("Shelly").to_string();
    Ok(Opened { line: Line::Shelly(line), name })
}

/// Takes the script back from a Shelly; nothing to do on an ESPHome node.
pub fn forget(address: &str) -> Result<()> {
    if address.contains(':') || !matches!(host::get_json(&format!("http://{address}/shelly"), 2_000), Ok((200, info)) if info["gen"].as_u64().is_some_and(|g| g >= 2)) {
        return Ok(());
    }
    let mut line = connect_shelly(address)?;
    let done = (|| {
        if let Some((id, running)) = line.script()? {
            if running {
                line.call("Script.Stop", json!({"id": id}))?;
            }
            line.call("Script.Delete", json!({"id": id}))?;
        }
        Ok(())
    })();
    host::unsubscribe(line.subscription);
    done
}

/// The advertisements of an event of the script.
fn events_of(message: &Value) -> Vec<Advert> {
    let events = message["params"]["events"].as_array().into_iter().flatten();
    events
        .filter(|e| e["event"] == EVENT)
        .flat_map(|e| e["data"].as_array().into_iter().flatten())
        .filter_map(|a| {
            let address = address_of(a[0].as_str()?)?;
            let mut data = STANDARD.decode(a[1].as_str()?).ok()?;
            data.extend(STANDARD.decode(a[2].as_str().unwrap_or_default()).unwrap_or_default());
            Some(Advert { address, data })
        })
        .collect()
}

// Both ---------------------------------------------------------------------------------------

impl Line {
    pub fn subscription(&self) -> u32 {
        match self {
            Self::EspHome(l) => l.subscription,
            Self::Shelly(s) => s.subscription,
        }
    }

    /// What came on the line. An error: the line is over.
    pub fn take(&mut self, data: &[u8]) -> Result<Vec<Advert>> {
        let now = host::now();
        match self {
            Self::EspHome(link) => {
                link.buf.extend_from_slice(data);
                let mut out = vec![];
                while let Some(frame) = take_frame(&mut link.buf)? {
                    link.last_heard = now;
                    match link.open(frame)? {
                        (5, _) => {
                            let _ = link.send(6, &[]);
                            return Err(Error::Unreachable("ESPHome: closed by the device".into()));
                        }
                        (7, _) => link.send(8, &[])?,
                        (93, message) => out.extend(adverts_of(&message)),
                        _ => {}
                    }
                }
                Ok(out)
            }
            Self::Shelly(s) => {
                s.last_heard = now;
                let Ok(message) = serde_json::from_slice::<Value>(data) else { return Ok(vec![]) };
                // The answer to the ping: the script was stopped, or removed.
                if message["id"].as_i64() == Some(s.asked) && message["result"]["running"] != true {
                    return Err(shelly("the script stopped"));
                }
                Ok(events_of(&message))
            }
        }
    }

    /// Asks the relay whether it is there, from time to time. An error: the line is over.
    pub fn keep(&mut self) -> Result<()> {
        let now = host::now();
        let (heard, ping) = match self {
            Self::EspHome(l) => (l.last_heard, &mut l.last_ping),
            Self::Shelly(s) => (s.last_heard, &mut s.last_ping),
        };
        if now - heard > SILENT_S {
            return Err(Error::Unreachable("Bluetooth: the relay no longer answers".into()));
        }
        if now - *ping < PING_S {
            return Ok(());
        }
        *ping = now;
        match self {
            Self::EspHome(l) => l.send(7, &[]),
            Self::Shelly(s) => {
                s.asked += 1;
                let question = json!({"id": s.asked, "src": EVENT, "method": "Script.GetStatus", "params": {"id": s.script}});
                host::send(s.subscription, question.to_string().as_bytes())
            }
        }
    }

    pub fn close(mut self) {
        if let Self::EspHome(l) = &mut self {
            let _ = l.send(5, &[]);
        }
        host::unsubscribe(self.subscription());
    }
}
