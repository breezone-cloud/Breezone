//! eufy Security, through the account of its application: the devices and their settings are read
//! from Eufy's servers, the events come by notification (`breezone-module-fcm`), and the mode of a
//! base is changed on the local network, as Eufy's servers do not relay it.

mod base;
mod cloud;
mod crypt;
#[cfg(test)]
mod tests;
mod unit;

use breezone_module_fcm::{App, Listener};
use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Picture, Result, Service, State, Value};
use cloud::EUFY;
use cloud_account::{choice, devices, states, text, unsupported, Shown};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use unit::{Event, Kind, Station, Unit, MODES};

/// The settings are read this often, and less while the events come by themselves.
const LIST_S: i64 = 55;
const LISTENING_S: i64 = 170;
/// A ring told later than this is no longer one: nobody is at the door.
const RING_FRESH_S: i64 = 120;
/// Eufy refused to send its events: asked again this much later.
const TELL_AGAIN_S: i64 = 900;

const SET_ARMING: u16 = 1224;
const SET_PAYLOAD: u16 = 1350;

/// The eufy Security application, to Google.
const APP: App = App { name: "Eufy", project: "batterycam-3250a", id: "1:348804314802:android:440a6773b3620da7", key: "AIzaSyCSz1uxGrHXsEktm7O3_wv-uLGpC9BvXR8" };

/// The fields of a notification in one object: some are inside others, as JSON, in base64 or not.
fn flat(v: &Value, depth: u8, out: &mut State) {
    use base64::Engine;
    let parsed = v.as_str().and_then(|s| {
        let plain = base64::engine::general_purpose::STANDARD.decode(s).ok().and_then(|b| serde_json::from_slice::<Value>(b.split(|b| *b == 0).next()?).ok());
        plain.or_else(|| serde_json::from_str(s).ok())
    });
    let Some(o) = parsed.as_ref().unwrap_or(v).as_object().filter(|_| depth < 5) else { return };
    for (k, v) in o {
        if matches!(k.as_str(), "data" | "payload" | "message" | "notification" | "doorbell") {
            flat(v, depth + 1, out);
        } else {
            out.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
}

fn read_all() -> Result<(Vec<Station>, Vec<Unit>)> {
    let stations = cloud::list("station_list")?.iter().filter_map(Station::new).collect();
    let units = cloud::list("device_list")?.iter().filter_map(Unit::new).collect();
    Ok((stations, units))
}

pub struct Eufy {
    stations: RefCell<Vec<Station>>,
    units: RefCell<Vec<Unit>>,
    listed_at: Cell<i64>,
    /// The account the devices are of.
    of: RefCell<Option<String>>,
    told: Cell<bool>,
    tell_at: Cell<i64>,
    last: RefCell<HashMap<String, Event>>,
    push: RefCell<Listener>,
}

impl Eufy {
    /// Another account: nothing of the former one is told.
    fn owned(&self) -> Result<()> {
        let user = text(&host::account(EUFY.kind)?, "user_id").unwrap_or_default();
        let kept = self.of.borrow().clone();
        if kept.as_ref() == Some(&user) {
            return Ok(());
        }
        if kept.is_some() || host::store_get("push_for").is_some_and(|u| u != user.as_bytes()) {
            self.push.borrow_mut().forget();
            self.last.borrow_mut().clear();
        }
        host::store_set("push_for", Some(user.as_bytes()));
        self.told.set(false);
        self.tell_at.set(0);
        *self.of.borrow_mut() = Some(user);
        Ok(())
    }

    fn refresh(&self) -> Result<()> {
        let now = host::now();
        let every = if self.push.borrow().listening() { LISTENING_S } else { LIST_S };
        if self.stations.borrow().is_empty() || now - self.listed_at.get() >= every {
            let (stations, units) = read_all()?;
            self.owned()?;
            if stations.is_empty() && units.is_empty() {
                return Err(EUFY.empty());
            }
            (*self.stations.borrow_mut(), *self.units.borrow_mut()) = (stations, units);
            self.listed_at.set(now);
        }
        Ok(())
    }

    /// Asks Eufy for its events, sent to our address.
    fn tell(&self) {
        let now = host::now();
        if self.told.get() || now < self.tell_at.get() {
            return;
        }
        let Some(token) = self.push.borrow_mut().token() else { return };
        match cloud::notify(&token) {
            Ok(()) => self.told.set(true),
            Err(e) => {
                self.tell_at.set(now + TELL_AGAIN_S);
                host::log("warn", &format!("Eufy does not send its events: {e:?}"));
            }
        }
    }

    /// What a notification tells.
    fn note(&self, f: &State) {
        let word = |k: &str| f.get(k).and_then(|v| v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string()))).filter(|t| !t.is_empty());
        let number = |k: &str| word(k)?.parse::<i64>().ok();
        let Some(event) = number("a").or_else(|| number("event_type")) else { return };
        let base = word("station_sn").unwrap_or_default();
        let sn = word("device_sn").unwrap_or_else(|| base.clone());
        let now = host::now();
        if event == unit::MODE_SWITCH {
            if let (Some(s), Some(mode)) = (self.stations.borrow_mut().iter_mut().find(|s| s.sn == base), number("arming")) {
                s.mode = Some(mode);
            }
            return;
        }
        // Only a device of this account.
        let mut units = self.units.borrow_mut();
        let Some(u) = units.iter_mut().find(|u| u.sn == sn) else { return };
        let at = number("event_time").map(|t| if t > 100_000_000_000 { t / 1000 } else { t }).filter(|t| (1..=now).contains(t)).unwrap_or(now);
        match u.kind {
            Kind::Contact if event == unit::DOOR_SENSOR => {
                if let Some(e) = word("e") {
                    u.open = Some(e == "1");
                }
            }
            Kind::Lock => u.locked = unit::locked_by(event).or(u.locked),
            Kind::Camera | Kind::Doorbell | Kind::Motion => {
                let Some(ring) = unit::seen(u.kind, event) else { return };
                let mut last = self.last.borrow_mut();
                let picture = word("pic_url").filter(|p| p.starts_with("https://"));
                // The same event comes twice: without its picture, then with it.
                if let Some(l) = last.get_mut(&sn).filter(|l| l.at == at && l.ring == ring) {
                    l.picture = picture.or(l.picture.take());
                    return;
                }
                if ring && now - at < RING_FRESH_S {
                    host::pressed(&sn, 1, "single");
                }
                let picture = picture.or_else(|| last.remove(&sn)?.picture);
                last.insert(sn, Event { at, ring, until: now + unit::MOTION_FOR_S, picture });
            }
            Kind::Contact => {}
        }
    }

    fn shown(&self) -> Vec<Shown> {
        let (last, now) = (self.last.borrow(), host::now());
        let mut out: Vec<Shown> = self.stations.borrow().iter().filter_map(Station::shown).collect();
        out.extend(self.units.borrow().iter().flat_map(|u| u.shown(last.get(&u.sn), now)));
        out
    }

    fn arm(&self, sn: &str, mode: i64) -> Result<()> {
        let s = self.stations.borrow().iter().find(|s| s.sn == sn).cloned().ok_or_else(|| Error::Invalid(format!("{sn}: not a device of this account")))?;
        let base = base::Base { serial: &s.sn, did: &s.did, ip: s.ip };
        let pem = |id| cloud::cipher(id, &s.admin);
        if s.newer() {
            let order = json!({"account_id": s.admin, "cmd": SET_ARMING, "mValue3": 0, "payload": {"mode_type": mode, "user_name": s.nick}});
            base::command(&base, SET_PAYLOAD, order.to_string().as_bytes(), pem)?;
        } else {
            let mut order = (mode as u32).to_le_bytes().to_vec();
            order.extend(s.admin.as_bytes());
            order.resize(4 + s.admin.len().div_ceil(128).max(1) * 128, 0);
            base::command(&base, SET_ARMING, &order, pem)?;
        }
        if let Some(s) = self.stations.borrow_mut().iter_mut().find(|s| s.sn == sn) {
            s.mode = Some(mode);
        }
        // Its servers take a moment to know.
        self.listed_at.set(host::now());
        host::changed();
        Ok(())
    }
}

impl Driver for Eufy {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Eufy {
            stations: RefCell::default(),
            units: RefCell::default(),
            listed_at: Cell::default(),
            of: RefCell::default(),
            told: Cell::default(),
            tell_at: Cell::default(),
            last: RefCell::default(),
            push: RefCell::new(Listener::new(&APP)),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let identity = self.of.borrow().as_ref().map(|u| format!("eufy-{u}"));
        Ok(Described { model: "eufy Security".into(), firmware: None, identity, devices: devices(&self.shown()) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        self.tell();
        self.push.borrow_mut().keep();
        Ok(states(self.shown()))
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let heard = self.push.borrow_mut().heard(subscription, data);
        for n in &heard {
            let mut fields = State::new();
            flat(n, 0, &mut fields);
            self.note(&fields);
        }
        if !heard.is_empty() {
            host::changed();
        }
        Ok(())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.stations.borrow().is_empty() {
            self.refresh()?;
        }
        match (reference.split_once('/'), action) {
            (Some((sn, "mode")), "set") => {
                let words = MODES.map(|(_, w)| w);
                self.arm(sn, MODES[choice(params, &words)?].0)
            }
            _ => Err(unsupported(reference, trait_name, action)),
        }
    }

    /// The last picture Eufy has: nothing wakes the camera.
    fn picture(&self, reference: &str) -> Result<Picture> {
        let units = self.units.borrow();
        let u = units.iter().find(|u| u.sn == reference && u.films()).ok_or_else(|| Error::Unsupported("picture".into()))?;
        let last = self.last.borrow().get(&u.sn).and_then(|e| e.picture.clone());
        let url = last.or_else(|| u.cover.clone()).ok_or_else(|| Error::Unreachable(format!("{}: no picture yet", u.name)))?;
        let did = self.stations.borrow().iter().find(|s| s.sn == u.station).map(|s| s.did.clone()).unwrap_or_default();
        let data = crypt::picture(&did, cloud::picture(&url)?).ok_or_else(|| Error::Unreachable(format!("{}: its pictures are encrypted for the application only", u.name)))?;
        Ok(Picture { media_type: "image/jpeg".into(), data })
    }

    fn close(&self) {
        self.push.borrow_mut().close();
    }

    /// What tells the hardware apart, not where it is nor whose it is.
    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        let stations: Vec<Value> = self.stations.borrow().iter().map(Station::diagnostic).collect();
        let units: Vec<Value> = self.units.borrow().iter().map(Unit::diagnostic).collect();
        Ok(json!({"listening": self.push.borrow().listening(), "told": self.told.get(), "bases": stations, "devices": units}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        cloud::connect()?;
        let (stations, units) = read_all()?;
        let mut names: Vec<String> = units.iter().map(|u| u.name.clone()).collect();
        names.extend(stations.iter().filter(|s| units.iter().all(|u| u.sn != s.sn)).map(|s| s.name.clone()));
        EUFY.tell(&names)
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Eufy, service: Account);
