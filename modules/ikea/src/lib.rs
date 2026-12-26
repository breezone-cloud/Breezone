//! IKEA through a DIRIGERA hub, on the local network (`https`, port 8443, a certificate of its own).
//!
//!   GET   /v1/oauth/authorize, POST /v1/oauth/token → a token, once the button of the hub is pressed
//!   GET   /v1/devices                   → every device, with its attributes and what it can receive
//!   PATCH /v1/devices/{id}              ← [{"attributes": {…}}], one attribute at a time
//!   GET   /v1/scenes; POST /v1/scenes/{id}/trigger
//!   WSS   /v1                           → the changes, and the presses of the remotes
//!
//! A device in several parts has one id for each: `{id}_1`, `{id}_2`.

mod hub;
#[cfg(test)]
mod tests;
mod unit;

use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Found, HardwareRoom, Paired, Result, Scene, State, Value};
use hub::Hub;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use unit::Press;

/// The list is read again this often: the events tell the rest.
const LIST_S: i64 = 120;
/// Without a word from the events, they are opened again.
const SILENCE_S: i64 = 900;

pub struct Ikea {
    hub: Hub,
    /// The hub the pairing found: another one at this address is not this one.
    id: Option<String>,
    devices: RefCell<Vec<Value>>,
    listed: Cell<i64>,
    events: Cell<Option<u32>>,
    heard: Cell<i64>,
    /// The last press of each remote.
    presses: RefCell<BTreeMap<String, Press>>,
}

fn id_of(devices: &[Value]) -> Option<&Value> {
    devices.iter().find(|d| d["deviceType"] == "gateway")
}

fn text<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v[k].as_str().map(str::trim).filter(|t| !t.is_empty())
}

impl Ikea {
    fn listen(&self, now: i64) {
        if let Some(sub) = self.events.get() {
            let ping = json!({"id": format!("breezone-{now}"), "specversion": "1.1.0", "source": "urn:breezone", "type": "ping", "data": null}).to_string();
            if now - self.heard.get() < SILENCE_S && host::send(sub, ping.as_bytes()).is_ok() {
                return;
            }
            host::unsubscribe(sub);
        }
        self.heard.set(now);
        self.events.set(self.hub.events().map_err(|e| host::log("info", &format!("events: {e:?}"))).ok());
    }

    fn refresh(&self) -> Result<()> {
        let now = host::now();
        self.listen(now);
        if now - self.listed.get() < LIST_S && !self.devices.borrow().is_empty() {
            return Ok(());
        }
        let v = self.hub.call("GET", "/devices", None)?;
        let all = v.as_array().cloned().ok_or_else(|| Error::Unreachable("DIRIGERA: unexpected answer".into()))?;
        if let (Some(want), Some(got)) = (&self.id, id_of(&all).and_then(|g| text(g, "id"))) {
            if want != got {
                return Err(Error::Unreachable("another DIRIGERA hub answers at this address: scan the network again".into()));
            }
        }
        *self.devices.borrow_mut() = all;
        self.listed.set(now);
        Ok(())
    }
}

impl Driver for Ikea {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let token = secret.as_ref().and_then(Value::as_str).filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_graphic()));
        let token = token.ok_or_else(|| Error::Invalid("the DIRIGERA hub is not paired".into()))?;
        Ok(Ikea {
            hub: Hub::new(&home_box::address(&config, None)?, token),
            id: text(&config, "device_id").map(str::to_string),
            devices: RefCell::default(),
            listed: Cell::new(0),
            events: Cell::new(None),
            heard: Cell::new(0),
            presses: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.listed.set(0);
        self.refresh()?;
        let all = self.devices.borrow();
        let gateway = id_of(&all);
        Ok(Described {
            model: "IKEA DIRIGERA".into(),
            firmware: gateway.and_then(|g| text(&g["attributes"], "firmwareVersion")).map(str::to_string),
            identity: gateway.and_then(|g| text(g, "id")).map(str::to_string),
            devices: unit::parts(&all, &self.presses.borrow()).into_iter().map(|p| p.device).collect(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(unit::parts(&self.devices.borrow(), &self.presses.borrow()).into_iter().map(|p| (p.device.reference, p.state)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.refresh()?;
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        let changes = {
            let all = self.devices.borrow();
            let d = all.iter().find(|d| d["id"] == id).ok_or_else(|| Error::Invalid("this device is no longer on the hub".into()))?;
            unit::changes(d, part, action, params).ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?
        };
        for (attribute, v) in changes {
            // The hub refuses some of them together.
            self.hub.call("PATCH", &format!("/devices/{id}"), Some(json!([{"attributes": {attribute: v}}])))?;
            if let Some(d) = self.devices.borrow_mut().iter_mut().find(|d| d["id"] == id) {
                d["attributes"][attribute] = v;
            }
        }
        host::changed();
        Ok(())
    }

    fn on_message(&self, _subscription: u32, data: &[u8]) -> Result<()> {
        self.heard.set(host::now());
        let Ok(event) = serde_json::from_slice::<Value>(data) else { return Ok(()) };
        let said = &event["data"];
        let Some(id) = said["id"].as_str() else { return Ok(()) };
        match event["type"].as_str() {
            Some("deviceStateChanged") => {
                let mut all = self.devices.borrow_mut();
                let Some(d) = all.iter_mut().find(|d| d["id"] == id) else { return Ok(()) };
                if said["isReachable"].is_boolean() {
                    d["isReachable"] = said["isReachable"].clone();
                }
                for (k, v) in said["attributes"].as_object().into_iter().flatten() {
                    d["attributes"][k] = v.clone();
                }
            }
            Some("remotePressEvent") => {
                let Some(kind) = unit::press(&said["clickPattern"]) else { return Ok(()) };
                let (base, button) = unit::split(id);
                self.presses.borrow_mut().insert(base.to_string(), Press { button, kind, at: host::now() });
            }
            Some("deviceAdded" | "deviceRemoved" | "deviceConfigurationChanged") => self.listed.set(0),
            _ => return Ok(()),
        }
        host::changed();
        Ok(())
    }

    fn rooms(&self) -> Result<Vec<HardwareRoom>> {
        self.refresh()?;
        let mut rooms: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for p in unit::parts(&self.devices.borrow(), &self.presses.borrow()) {
            if let Some(room) = p.room {
                rooms.entry(room).or_default().push(p.device.reference);
            }
        }
        Ok(rooms.into_iter().map(|(name, references)| HardwareRoom { name, references }).collect())
    }

    fn scenes(&self) -> Result<Vec<Scene>> {
        let v = self.hub.call("GET", "/scenes", None)?;
        let read = |s: &Value| {
            // The others follow a device, or belong to the hub.
            (s["type"] == "userScene").then_some(())?;
            let references = s["actions"].as_array().into_iter().flatten().filter_map(|a| a["id"].as_str()).map(str::to_string).collect();
            Some(Scene { id: text(s, "id")?.into(), name: text(&s["info"], "name")?.into(), room: None, references })
        };
        Ok(v.as_array().into_iter().flatten().filter_map(read).collect())
    }

    fn activate_scene(&self, id: &str) -> Result<()> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
            return Err(Error::Invalid("invalid scene".into()));
        }
        self.hub.call("POST", &format!("/scenes/{id}/trigger"), None)?;
        self.listed.set(0);
        host::changed();
        Ok(())
    }

    fn close(&self) {
        if let Some(sub) = self.events.take() {
            host::unsubscribe(sub);
        }
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        // Announced by its own service: nothing else to ask a hub that is not paired.
        let txt = &announced?["txt"];
        Some(Found {
            model: "IKEA DIRIGERA".into(),
            host: Some(host_.split(':').next().unwrap_or(host_).into()),
            note: Some("appairage : appuyer sur le bouton sous le hub".into()),
            device_id: text(txt, "uuid").map(str::to_string),
            ..Found::default()
        })
    }

    fn pair(step: &str, input: Value) -> Result<Paired> {
        if step != "link" {
            return Err(Error::Unsupported(format!("unknown step {step}")));
        }
        hub::pair(&home_box::address(&input, None)?, input["lang"].as_str())
    }
}

module!(Ikea);
