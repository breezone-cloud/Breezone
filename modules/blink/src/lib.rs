//! Blink cameras and doorbells, through the account of the Blink app: they have no local interface.
//! The API is the one of the app, as `blinkpy` and `homebridge-blink-security` read it:
//!
//!   GET  /api/v3/accounts/{a}/homescreen                          → every device and its state
//!   POST /api/v4/accounts/{a}/media?start_time=…                  → {media: [{created_at, device_id, source}]}
//!   POST /api/v1/accounts/{a}/networks/{n}/state/arm|disarm
//!   POST /network/{n}/camera/{id}/enable|disable|thumbnail        (owls/{id}/config, doorbells/{id}/…)
//!   POST /api/v1/accounts/{a}/networks/{n}/owls/{id}/lights/on|off
//!   POST /api/v1/accounts/{a}/networks/{n}/sirens/{id}/activate, sirens/deactivate
//!   POST /clients/{id}/update                                     → where the events are sent
//!
//! The rings and the motions come by notification (`breezone-module-fcm`), and with the clips, read
//! every minute. The live video is in a format of Blink's own (`immis://`): not given.

mod api;
mod signin;
#[cfg(test)]
mod tests;
mod unit;

use api::{call, ACCOUNT};
use breezone_module_fcm::{encode, App, Listener};
use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Picture, Result, Service, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use unit::{Event, Kind, Known, Unit};

const LIST_EVERY_S: i64 = 55;
/// A motion still shows this long after it is heard of.
const MOTION_FOR_S: i64 = 60;
/// A ring told later than this is no longer one: nobody is at the door.
const RING_FRESH_S: i64 = 120;
/// The clip of a ring already told by a notification is dated up to this much later.
const SAME_RING_S: i64 = 30;
/// How far back the clips are read, the first time then the next.
const PAST_S: i64 = 24 * 3600;
const RECENT_S: i64 = 600;
const SIREN_S: i64 = 30;
/// Blink refused to send its events: asked again this much later.
const TELL_AGAIN_S: i64 = 900;

/// The Blink app, to Google.
const APP: App = App { name: "Blink", project: "blink-6c1ea", id: "1:351117235468:android:14fb3ef63df2a7c2", key: "AIzaSyBcgwrpglzCZJPUNNeQQnpBbJAFlas_XAI" };

pub fn time(v: &Value) -> Option<i64> {
    let s = v.as_str()?;
    // `+0000` as well as `+00:00`.
    chrono::DateTime::parse_from_rfc3339(s).or_else(|_| chrono::DateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f%z")).ok().map(|t| t.timestamp())
}

fn number(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// The fields of a notification in one object: some are inside others, or JSON in a text.
fn flat(v: &Value, depth: u8, out: &mut State) {
    let parsed = v.as_str().and_then(|s| serde_json::from_str::<Value>(s).ok());
    let Some(o) = parsed.as_ref().unwrap_or(v).as_object().filter(|_| depth < 5) else { return };
    for (k, v) in o {
        if matches!(k.as_str(), "data" | "payload" | "message" | "notification") {
            flat(v, depth + 1, out);
        } else {
            out.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
}

/// What a notification tells of.
struct Told {
    camera: i64,
    network: Option<i64>,
    at: Option<i64>,
    ring: bool,
}

fn told(fields: &State) -> Option<Told> {
    let first = |names: &[&str]| names.iter().find_map(|k| fields.get(*k).filter(|v| !v.is_null()));
    let kind = first(&["event_type", "type"])?.as_str()?.to_lowercase();
    let category = fields.get("category").and_then(Value::as_str).unwrap_or_default().to_lowercase();
    let ring = match kind.as_str() {
        "button_press" => true,
        "pir" | "cv_motion" => false,
        "cloud_motion" | "cam2sm_motion" if category == "motion" => false,
        _ => return None,
    };
    let at = fields.get("created_at").and_then(time);
    Some(Told { camera: number(first(&["camera_id", "device_id", "camera"])?)?, network: first(&["network_id", "network"]).and_then(number), at, ring })
}

fn devices() -> Result<Vec<Unit>> {
    let v = call("GET", "/api/v3/accounts/{account}/homescreen", None)?;
    if !v["networks"].is_array() {
        return Err(Error::Unreachable("Blink: unexpected answer".into()));
    }
    Ok(Unit::all(&v))
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account(ACCOUNT)?;
        match (api::field(&a, "email"), a["password"].as_str().filter(|p| !p.is_empty())) {
            (Some(email), Some(password)) => signin::sign_in(&email, password)?,
            _ if api::field(&a, "hardware_id").is_some() => {}
            _ => return Err(Error::Invalid("Blink: the e-mail and the password of the account are required".into())),
        }
        let names: Vec<String> = devices()?.into_iter().filter(|u| u.kind != Kind::System).map(|u| u.name).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

pub struct Blink {
    units: RefCell<Vec<Unit>>,
    read_at: Cell<i64>,
    /// The account the devices are of (its hardware id).
    of: RefCell<Option<String>>,
    /// Blink sends its events to our address.
    told: Cell<bool>,
    tell_at: Cell<i64>,
    /// The clips were read once: the events of before are known.
    caught_up: Cell<bool>,
    last: RefCell<HashMap<String, Event>>,
    rung: RefCell<HashMap<String, i64>>,
    /// What Blink does not say: the floodlights turned on here, until when the sirens sound.
    lights: RefCell<HashMap<String, bool>>,
    sirens: RefCell<HashMap<String, i64>>,
    push: RefCell<Listener>,
}

impl Blink {
    /// Another account: nothing of the former one is told.
    fn owned(&self) -> Result<()> {
        let hardware = api::session(None)?.hardware;
        let kept = self.of.borrow().clone();
        if kept.as_ref() == Some(&hardware) {
            return Ok(());
        }
        if kept.is_some() || host::store_get("push_for").is_some_and(|h| h != hardware.as_bytes()) {
            self.push.borrow_mut().forget();
            self.units.borrow_mut().clear();
            self.last.borrow_mut().clear();
            self.rung.borrow_mut().clear();
            self.lights.borrow_mut().clear();
            self.sirens.borrow_mut().clear();
            self.caught_up.set(false);
        }
        host::store_set("push_for", Some(hardware.as_bytes()));
        self.told.set(false);
        self.tell_at.set(0);
        *self.of.borrow_mut() = Some(hardware);
        Ok(())
    }

    fn list(&self) -> Result<()> {
        self.owned()?;
        *self.units.borrow_mut() = devices()?;
        self.read_at.set(host::now());
        Ok(())
    }

    /// Asks Blink for its events, sent to our address.
    fn tell(&self) {
        let now = host::now();
        if self.told.get() || now < self.tell_at.get() {
            return;
        }
        let Some(token) = self.push.borrow_mut().token() else { return };
        match api::notify(&token) {
            Ok(()) => self.told.set(true),
            Err(e) => {
                self.tell_at.set(now + TELL_AGAIN_S);
                host::log("warn", &format!("Blink does not send its events: {e:?}"));
            }
        }
    }

    /// `pushed`: told by a notification, at once; else read in the clips.
    fn note(&self, t: &Told, pushed: bool) {
        // Only a device of this account.
        let found = self.units.borrow().iter().find(|u| u.films() && u.id == t.camera && t.network.is_none_or(|n| n == u.network)).map(Unit::reference);
        let Some(id) = found else { return };
        let now = host::now();
        let at = t.at.unwrap_or(now);
        let fresh = now - at < RING_FRESH_S;
        if t.ring {
            let mut rung = self.rung.borrow_mut();
            // The same ring comes both ways, its clip dated a little later.
            if rung.get(&id).is_none_or(|last| at > last + if pushed { 2 } else { SAME_RING_S }) {
                rung.insert(id.clone(), at);
                if fresh && (pushed || self.caught_up.get()) {
                    host::pressed(&id, 1, "single");
                }
            }
        }
        let mut last = self.last.borrow_mut();
        if last.get(&id).is_none_or(|l| at > l.at) {
            // A clip is known only once sent: shown from then.
            let from = if fresh { now } else { at };
            last.insert(id, Event { at, ring: t.ring, until: from + MOTION_FOR_S });
        }
    }

    fn clips(&self) {
        let since = host::now() - if self.caught_up.get() { RECENT_S } else { PAST_S };
        let since = chrono::DateTime::from_timestamp(since, 0).map(|t| t.format("%Y-%m-%dT%H:%M:%S+0000").to_string()).unwrap_or_default();
        let list = match call("POST", &format!("/api/v4/accounts/{{account}}/media?start_time={}", encode(&since)), None) {
            Ok(v) => v,
            Err(e) => return host::log("debug", &format!("clips: {e:?}")),
        };
        let mut seen: Vec<Told> = list["media"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| {
                let ring = match m["source"].as_str() {
                    Some("button" | "button_press") => true,
                    // Made on demand, by someone.
                    Some("snapshot" | "liveview" | "live_view") => return None,
                    _ => false,
                };
                Some(Told { camera: number(&m["device_id"])?, network: number(&m["network_id"]), at: Some(time(&m["created_at"])?), ring })
            })
            .collect();
        seen.sort_by_key(|t| t.at);
        for t in &seen {
            self.note(t, false);
        }
        self.caught_up.set(true);
    }

    fn unit(&self, reference: &str) -> Result<(Unit, String)> {
        if self.units.borrow().is_empty() {
            self.list()?;
        }
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        let unit = self.units.borrow().iter().find(|u| u.reference() == id).cloned();
        Ok((unit.ok_or_else(|| Error::Invalid(format!("{reference}: not a device of this account")))?, part.to_string()))
    }

    /// Tells what an order changed before Blink does.
    fn changed(&self, id: &str, key: &str, on: bool) {
        if let Some(u) = self.units.borrow_mut().iter_mut().find(|u| u.reference() == id) {
            u.data[key] = json!(on);
        }
    }
}

impl Driver for Blink {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Blink {
            units: RefCell::default(),
            read_at: Cell::default(),
            of: RefCell::default(),
            told: Cell::default(),
            tell_at: Cell::default(),
            caught_up: Cell::default(),
            last: RefCell::default(),
            rung: RefCell::default(),
            lights: RefCell::default(),
            sirens: RefCell::default(),
            push: RefCell::new(Listener::new(&APP)),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.list()?;
        Ok(Described { model: "Blink".into(), firmware: None, identity: None, devices: self.units.borrow().iter().flat_map(Unit::devices).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let now = host::now();
        if now - self.read_at.get() >= LIST_EVERY_S || self.units.borrow().is_empty() {
            self.list()?;
            self.clips();
        } else if !self.caught_up.get() {
            self.clips();
        }
        if !self.units.borrow().is_empty() {
            self.tell();
            self.push.borrow_mut().keep();
        }
        let (last, lights, sirens) = (self.last.borrow(), self.lights.borrow(), self.sirens.borrow());
        let states = |u: &Unit| {
            let id = u.reference();
            let known = Known { last: last.get(&id), light: lights.get(&id) == Some(&true), siren: sirens.get(&id).is_some_and(|until| now < *until) };
            u.states(&known, now)
        };
        Ok(self.units.borrow().iter().flat_map(states).collect())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let heard = self.push.borrow_mut().heard(subscription, data);
        for n in &heard {
            let mut fields = State::new();
            flat(n, 0, &mut fields);
            match told(&fields) {
                Some(t) => {
                    self.note(&t, true);
                    host::changed();
                }
                None => host::log("debug", &format!("notification of another kind: {:?} {:?}", fields.get("category"), fields.get("event_type"))),
            }
        }
        Ok(())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (unit, part) = self.unit(reference)?;
        let (id, path) = (unit.reference(), unit.path());
        let on = || params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` is required".into()));
        match (unit.kind, part.as_str(), trait_name, action) {
            (Kind::System, "", "generic.switch", "set") => {
                let on = on()?;
                call("POST", &format!("{path}/{}", if on { "arm" } else { "disarm" }), None)?;
                self.changed(&id, "armed", on);
            }
            (Kind::Siren, "", "generic.switch", "set") => {
                let until = if on()? {
                    call("POST", &format!("{path}/activate"), Some(&json!({"duration": SIREN_S})))?;
                    host::now() + SIREN_S
                } else {
                    call("POST", &format!("/api/v1/accounts/{{account}}/networks/{}/sirens/deactivate", unit.network), None)?;
                    0
                };
                self.sirens.borrow_mut().insert(id, until);
            }
            (_, "detection", "generic.switch", "set") if unit.has("detection") => {
                let on = on()?;
                if unit.kind == Kind::Mini {
                    call("POST", &format!("{path}/config"), Some(&json!({"enabled": on})))?;
                } else {
                    call("POST", &format!("{path}/{}", if on { "enable" } else { "disable" }), None)?;
                }
                self.changed(&id, "enabled", on);
            }
            (_, "light", "light", "set") if unit.has("light") => {
                let on = on()?;
                call("POST", &format!("{path}/lights/{}", if on { "on" } else { "off" }), None)?;
                self.lights.borrow_mut().insert(id, on);
            }
            (_, "photo", "generic.button", "press") if unit.has("photo") => {
                call("POST", &format!("{path}/thumbnail"), None)?;
                // The picture takes a few seconds: the devices are listed again at the next reading.
                self.read_at.set(host::now() - LIST_EVERY_S + 10);
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    /// The last picture made: asking for another wakes the camera, and is an order of its own.
    fn picture(&self, reference: &str) -> Result<Picture> {
        let (unit, part) = self.unit(reference)?;
        if !unit.films() || !part.is_empty() {
            return Err(Error::Unsupported("picture".into()));
        }
        let (path, _) = unit.thumbnail().ok_or_else(|| Error::Unreachable(format!("{}: no picture yet", unit.name)))?;
        Ok(Picture { media_type: "image/jpeg".into(), data: api::picture(&path)? })
    }

    fn close(&self) {
        self.push.borrow_mut().close();
    }

    /// What tells the hardware apart, not where it is nor whose it is.
    fn diagnostic(&self) -> Result<Value> {
        let units: Vec<Value> = self
            .units
            .borrow()
            .iter()
            .map(|u| {
                let d = &u.data;
                json!({"family": format!("{:?}", u.kind), "type": d["type"], "firmware": d["fw_version"], "status": d["status"], "battery": d["battery"], "signals": d["signals"]})
            })
            .collect();
        Ok(json!({"listening": self.push.borrow().listening(), "told": self.told.get(), "units": units}))
    }
}

module!(driver: Blink, service: Account);
