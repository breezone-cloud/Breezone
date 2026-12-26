//! Ring doorbells, cameras, chimes and intercoms, through the account of the Ring app: they have no
//! open local interface. The API is the one of the app, as `python-ring-doorbell` and
//! `ring-client-api` read it:
//!
//!   POST  /clients_api/session                                    → makes this device known
//!   PATCH /clients_api/device                                     → where the events are sent
//!   GET   /clients_api/ring_devices                               → every device and its state
//!   GET   /clients_api/doorbots/{id}/history?limit=…              → [{created_at, kind: ding|motion}]
//!   PUT   /clients_api/doorbots/{id}/floodlight_light_on|off, siren_on|off
//!   PATCH /devices/v1/devices/{id}/settings                       {motion_settings}
//!   PUT   /clients_api/chimes/{id}?chime[settings][volume]=…
//!   PUT   /commands/v1/devices/{id}/device_rpc                    {unlock_door}: the intercom
//!   GET   app-snaps.ring.com/snapshots/next/{id}                  → a picture
//!
//! The rings and the motions come by notification (`breezone-module-fcm`); the history is read only when these do
//! not come. The live video (`live`) and what is behind a hub, the alarm and the outdoor lights
//! (`hub`), go by WebSockets of their own.

mod api;
mod hub;
mod live;
#[cfg(test)]
mod tests;
mod unit;

use api::{call, ACCOUNT, API, SNAPSHOTS};
use breezone_module_fcm::{App, Listener};
use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Picture, Result, Service, State, Value};
use hub::Hubs;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use unit::{Event, Kind, Unit};

/// The devices are read again this often, and the history when the events do not come.
const LIST_EVERY_S: i64 = 55;
/// Ring forgets a device that does not show itself.
const SESSION_S: i64 = 12 * 3600;
/// A ring told later than this is no longer one: nobody is at the door.
const RING_FRESH_S: i64 = 60;
const SIREN_S: u32 = 30;
/// How long a picture is waited for.
const PICTURE_MS: u32 = 10_000;

fn time(v: &Value) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(v.as_str()?).ok().map(|t| t.timestamp())
}

/// The usable id of a picture: Ring sometimes gives one made of zeros.
fn picture_id(v: &Value) -> Option<String> {
    let id = v.as_str()?.split(':').next()?;
    id.chars().any(|c| c != '0' && c != '-').then(|| id.to_string())
}

/// What a notification tells of: the device, and what it saw.
fn event_of(n: &Value) -> Option<(String, Event)> {
    // Its parts are JSON in a text.
    let part = |k: &str| match &n["data"][k] {
        Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
        v => v.clone(),
    };
    let (about, data) = (part("android_config"), part("data"));
    let ring = match about["category"].as_str()? {
        "com.ring.pn.live-event.ding" | "com.ring.pn.live-event.intercom" => true,
        "com.ring.pn.live-event.motion" => false,
        _ => return None,
    };
    let ding = &data["event"]["ding"];
    let id = data["device"]["id"].as_i64()?.to_string();
    Some((id, Event::new(time(&ding["created_at"])?, ring, [&ding["detection_type"], &ding["subtype"]], picture_id(&part("img")["snapshot_uuid"]))))
}

/// The devices of the account, and its homes that have a hub.
fn devices() -> Result<(Vec<Unit>, Vec<String>)> {
    let v = call("GET", "/clients_api/ring_devices", None)?;
    if !v.is_object() {
        return Err(Error::Unreachable("Ring: unexpected answer".into()));
    }
    Ok((Unit::all(&v), hub::locations(&v)))
}

/// The Ring app, to Google.
const APP: App = App { name: "Ring", project: "ring-17770", id: "1:876313859327:android:e10ec6ddb3c81f39", key: "AIzaSyCv-hdFBmmdBBJadNy-TFwB-xN_H5m3Bk8" };

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account(ACCOUNT)?;
        let field = |k: &str| a[k].as_str().filter(|v| !v.trim().is_empty());
        match (field("email"), field("password")) {
            (Some(email), Some(password)) => api::sign_in(&a, email.trim(), password)?,
            _ if field("hardware_id").is_some() => {}
            _ => return Err(Error::Invalid("Ring: the e-mail and the password of the account are required".into())),
        }
        api::session()?;
        let names: Vec<String> = devices()?.0.into_iter().map(|u| u.name).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

pub struct Ring {
    units: RefCell<Vec<Unit>>,
    read_at: Cell<i64>,
    /// Since when Ring knows this device, and for which account (its hardware id).
    session: RefCell<Option<(i64, String)>>,
    /// Ring sends its events to our address.
    told: Cell<bool>,
    /// The history was read once: the events of before are known.
    caught_up: Cell<bool>,
    last: RefCell<HashMap<String, Event>>,
    rung: RefCell<HashMap<String, i64>>,
    push: RefCell<Listener>,
    hubs: RefCell<Hubs>,
    homes: RefCell<Vec<String>>,
}

impl Ring {
    fn session(&self) -> Result<()> {
        let now = host::now();
        let hardware = api::hardware_id()?;
        let kept = self.session.borrow().clone();
        if kept.as_ref().is_some_and(|(at, h)| now - at < SESSION_S && *h == hardware) {
            return Ok(());
        }
        // Another account: nothing of the former one is told.
        if host::store_get("push_for").is_some_and(|h| h != hardware.as_bytes()) || kept.is_some_and(|(_, h)| h != hardware) {
            self.push.borrow_mut().forget();
            self.units.borrow_mut().clear();
            self.hubs.borrow_mut().close();
            self.last.borrow_mut().clear();
            self.rung.borrow_mut().clear();
            self.caught_up.set(false);
        }
        host::store_set("push_for", Some(hardware.as_bytes()));
        api::session()?;
        self.told.set(false);
        *self.session.borrow_mut() = Some((now, hardware));
        Ok(())
    }

    fn list(&self) -> Result<()> {
        self.session()?;
        let (units, homes) = match devices() {
            // Ring ended the session before its time.
            Err(Error::Unreachable(m)) if m.ends_with("HTTP 404") => {
                *self.session.borrow_mut() = None;
                self.session()?;
                devices()?
            }
            other => other?,
        };
        *self.units.borrow_mut() = units;
        *self.homes.borrow_mut() = homes;
        self.read_at.set(host::now());
        Ok(())
    }

    /// Asks Ring for the events of each device, sent to our address.
    fn tell(&self) {
        let mut push = self.push.borrow_mut();
        if self.told.get() {
            return;
        }
        let Some(token) = push.token() else { return };
        if let Err(e) = api::notify(&token) {
            host::log("warn", &format!("Ring does not send its events: {e:?}"));
            return;
        }
        for u in self.units.borrow().iter().filter(|u| u.kind != Kind::Chime) {
            for what in ["subscribe", "motions_subscribe"].iter().take(if u.films() { 2 } else { 1 }) {
                if let Err(e) = call("POST", &format!("/clients_api/doorbots/{}/{what}", u.id), None) {
                    host::log("debug", &format!("{what}: {e:?}"));
                }
            }
        }
        self.told.set(true);
    }

    fn note(&self, id: &str, e: Event, press: bool) {
        // Only a device of this account.
        if !self.units.borrow().iter().any(|u| u.id == id) {
            return;
        }
        if e.ring {
            let mut rung = self.rung.borrow_mut();
            // The same ring may come both ways, with a time a little apart.
            if rung.get(id).is_none_or(|at| e.at > at + 2) {
                rung.insert(id.to_string(), e.at);
                if press && host::now() - e.at < RING_FRESH_S {
                    host::pressed(id, 1, "single");
                }
            }
        }
        let mut last = self.last.borrow_mut();
        if last.get(id).is_none_or(|l| e.at >= l.at) {
            last.insert(id.to_string(), e);
        }
    }

    fn history(&self) {
        let ids: Vec<String> = self.units.borrow().iter().filter(|u| u.kind != Kind::Chime).map(|u| u.id.clone()).collect();
        let mut whole = true;
        for id in ids {
            match call("GET", &format!("/clients_api/doorbots/{id}/history?limit=5"), None) {
                Ok(list) => {
                    for h in list.as_array().into_iter().flatten().rev() {
                        let ring = match h["kind"].as_str() {
                            Some("ding") => true,
                            Some("motion") => false,
                            _ => continue,
                        };
                        if let Some(at) = time(&h["created_at"]) {
                            self.note(&id, Event::new(at, ring, [&h["cv_properties"]["detection_type"], &Value::Null], None), self.caught_up.get());
                        }
                    }
                }
                Err(e) => {
                    whole = false;
                    host::log("debug", &format!("history: {e:?}"));
                }
            }
        }
        if whole {
            self.caught_up.set(true);
        }
    }

    fn unit(&self, reference: &str) -> Result<(Unit, String)> {
        if self.units.borrow().is_empty() {
            self.list()?;
        }
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        let unit = self.units.borrow().iter().find(|u| u.id == id).cloned();
        Ok((unit.ok_or_else(|| Error::Invalid(format!("{reference}: not a device of this account")))?, part.to_string()))
    }

    /// Tells what an order changed before Ring does.
    fn changed(&self, id: &str, f: impl FnOnce(&mut Value)) {
        if let Some(u) = self.units.borrow_mut().iter_mut().find(|u| u.id == id) {
            f(&mut u.data);
        }
        host::changed();
    }
}

impl Driver for Ring {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Ring {
            units: RefCell::default(),
            read_at: Cell::default(),
            session: RefCell::default(),
            told: Cell::default(),
            caught_up: Cell::default(),
            last: RefCell::default(),
            rung: RefCell::default(),
            push: RefCell::new(Listener::new(&APP)),
            hubs: RefCell::default(),
            homes: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.list()?;
        self.hubs.borrow_mut().keep(&self.homes.borrow());
        let mut devices: Vec<_> = self.units.borrow().iter().flat_map(Unit::devices).collect();
        devices.extend(self.hubs.borrow().devices());
        Ok(Described { model: "Ring".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let now = host::now();
        if now - self.read_at.get() >= LIST_EVERY_S || self.units.borrow().is_empty() {
            self.list()?;
            if !self.caught_up.get() || !self.push.borrow().listening() || !self.told.get() {
                self.history();
            }
        }
        if !self.units.borrow().is_empty() {
            self.tell();
            self.push.borrow_mut().keep();
        }
        self.hubs.borrow_mut().keep(&self.homes.borrow());
        let last = self.last.borrow();
        let mut states: Vec<_> = self.units.borrow().iter().flat_map(|u| u.states(last.get(&u.id), self.read_at.get(), now)).collect();
        states.extend(self.hubs.borrow().states());
        Ok(states)
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.hubs.borrow_mut().heard(subscription, data) {
            host::changed();
            return Ok(());
        }
        let heard = self.push.borrow_mut().heard(subscription, data);
        let events: Vec<_> = heard.iter().filter_map(event_of).collect();
        if !events.is_empty() {
            for (id, e) in events {
                self.note(&id, e, true);
            }
            host::changed();
        }
        Ok(())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if reference.starts_with(hub::PREFIX) {
            return self.hubs.borrow_mut().act(reference, trait_name, action, params);
        }
        let (unit, part) = self.unit(reference)?;
        let id = &unit.id;
        let on = || params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` is required".into()));
        let word = |on: bool| if on { "on" } else { "off" };
        match (unit.kind, part.as_str(), trait_name, action) {
            (_, "light", "light", "set") if unit.has("light") => {
                let on = on()?;
                call("PUT", &format!("/clients_api/doorbots/{id}/floodlight_light_{}", word(on)), None)?;
                self.changed(id, |d| d["led_status"] = json!(word(on)));
            }
            (_, "siren", "generic.switch", "set") if unit.has("siren") => {
                let on = on()?;
                let duration = if on { format!("?duration={SIREN_S}") } else { String::new() };
                call("PUT", &format!("/clients_api/doorbots/{id}/siren_{}{duration}", word(on)), None)?;
                self.changed(id, |d| d["siren_status"] = json!({"seconds_remaining": if on { SIREN_S } else { 0 }}));
            }
            (_, "detection", "generic.switch", "set") if unit.has("detection") => {
                let on = on()?;
                call("PATCH", &format!("/devices/v1/devices/{id}/settings"), Some(&json!({"motion_settings": {"motion_detection_enabled": on}})))?;
                self.changed(id, |d| d["settings"]["motion_detection_enabled"] = json!(on));
            }
            (Kind::Chime, "", "generic.number", "set") => {
                let v = params.get("value").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("`value` is required".into()))?.round().clamp(0.0, 11.0) as i64;
                call("PUT", &format!("/clients_api/chimes/{id}?chime%5Bdescription%5D={}&chime%5Bsettings%5D%5Bvolume%5D={v}", api::encode(&unit.name)), None)?;
                self.changed(id, |d| d["settings"]["volume"] = json!(v));
            }
            // The door locks again by itself.
            (Kind::Intercom, "", "lock", "set") if params.get("locked").and_then(Value::as_bool) == Some(true) => {}
            (Kind::Intercom, "", "lock", "set" | "open") => {
                let request = json!({"id": api::uuid()?, "jsonrpc": "2.0", "method": "unlock_door", "params": {"door_id": 0, "user_id": -1}});
                let v = call("PUT", &format!("/commands/v1/devices/{id}/device_rpc"), Some(&json!({"command_name": "device_rpc", "request": request})))?;
                if v["result"]["code"].as_i64() != Some(0) {
                    return Err(Error::Unreachable(format!("{}: the door did not open", unit.name)));
                }
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        Ok(())
    }

    fn picture(&self, reference: &str) -> Result<Picture> {
        let (unit, part) = self.unit(reference)?;
        if !unit.films() || !part.is_empty() {
            return Err(Error::Unsupported("picture".into()));
        }
        let name = &unit.name;
        let get = |query: &str| -> Result<Vec<u8>> {
            let a = api::send("GET", &format!("{SNAPSHOTS}/snapshots/next/{}{query}", unit.id), None, PICTURE_MS + 5000)?;
            match a.status {
                200..=299 if !a.body.is_empty() => Ok(a.body),
                s => Err(Error::Unreachable(format!("{name}: no picture (HTTP {s})"))),
            }
        };
        let event = self.last.borrow().get(&unit.id).and_then(|e| e.picture.clone());
        let data = if let (true, Some(id)) = (unit.on_battery(), event) {
            get(&format!("?uuid={}", api::encode(&id)))?
        } else if !unit.online() {
            return Err(Error::Unreachable(format!("{name}: offline")));
        } else if unit.watches() == Some(false) {
            return Err(Error::Unreachable(format!("{name}: no picture while its motion detection is off")));
        } else if unit.on_battery() {
            get(&format!("?max-wait-ms={PICTURE_MS}"))?
        } else {
            get(&format!("?after-ms={}&max-wait-ms={PICTURE_MS}&extras=force", (host::now() - 10) * 1000))?
        };
        Ok(Picture { media_type: "image/jpeg".into(), data })
    }

    fn close(&self) {
        self.push.borrow_mut().close();
        self.hubs.borrow_mut().close();
    }

    fn live_stream(_config: Value, _secret: Option<Value>, reference: &str) -> Result<Value> {
        if reference.is_empty() || !reference.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Error::Unsupported(format!("{reference}: no live video")));
        }
        Ok(json!({"webrtc": true, "stun": live::STUN}))
    }

    fn live_session(_config: Value, _secret: Option<Value>, reference: &str, step: &str, input: &str) -> Result<Value> {
        live::step(reference, step, input)
    }

    /// What tells the hardware apart, not where it is nor whose it is.
    fn diagnostic(&self) -> Result<Value> {
        let units: Vec<Value> = self
            .units
            .borrow()
            .iter()
            .map(|u| {
                let d = &u.data;
                json!({"kind": d["kind"], "firmware": d["firmware_version"], "online": u.online(), "battery": u.battery(), "light": u.has("light"), "siren": u.has("siren"), "power_mode": d["settings"]["power_mode"]})
            })
            .collect();
        Ok(json!({"api": API, "listening": self.push.borrow().listening(), "told": self.told.get(), "units": units, "hubs": self.hubs.borrow().diagnostic()}))
    }
}

module!(driver: Ring, service: Account);
