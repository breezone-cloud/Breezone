//! Amazon Echo speakers, through the account of the Alexa app: they have no local interface. The
//! API is the one of the app and of its site, as `aioamazondevices` reads it:
//!
//!   GET  /api/devices-v2/device                                   → {devices: [{serialNumber, deviceType, deviceFamily, …}]}
//!   GET  /api/np/list-media-sessions?deviceSerialNumber=…         → {mediaSessionList: […]}, those of every device
//!   GET  /api/devices/deviceType/dsn/audio/v1/allDeviceVolumes    → {volumes: [{dsn, speakerVolume, speakerMuted}]}
//!   GET  /api/dnd/device-status-list, PUT /api/dnd/status
//!   POST /api/np/command?deviceSerialNumber=…                     {type: "PlayCommand"…}
//!   POST /api/behaviors/preview                                   a routine run once: speech, request, volume
//!   POST /nexus/v1/graphql                                        the sensors
//!
//! Amazon pushes its events over HTTP/2 only, which a module does not have: all is read again.

mod api;
mod page;
mod signin;
#[cfg(test)]
mod tests;
mod unit;

use api::{call, endpoints, ACCOUNT};
use breezone_module_fcm::encode;
use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use unit::{Kind, Player, Unit};

const READ_EVERY_S: i64 = 55;
const LIST_EVERY_S: i64 = 900;
/// After an order, Amazon tells what it changed this much later.
const SETTLE_S: i64 = 10;
/// Beyond, Alexa refuses to say it.
const MAX_TEXT: usize = 1000;
/// The volume given back to a speaker muted before Breezone knew it.
const UNMUTED: i64 = 30;

const NOTHING: &str = "Nothing to resume on this speaker: ask Alexa for some music";

const DEVICES: &str = "query getDevicesBaseData { listEndpoints(listEndpointsInput: {includeHouseholdDevices: true}) { endpoints {
  endpointId: id
  friendlyNameObject { value { text } }
  serialNumber { value { text } }
  legacyIdentifiers { dmsIdentifier { deviceType { value { text } } } }
} } }";

const SENSORS: &str = "query getEndpointFeatures($endpointIds: [String]!) {
  listEndpoints(listEndpointsInput: {latencyTolerance: LOW, endpointIds: $endpointIds, includeHouseholdDevices: true}) { endpoints {
    endpointId: id
    features { name instance properties {
      name
      error { type message }
      ... on Illuminance { illuminanceValue { value } }
      ... on Reachability { reachabilityStatusValue }
      ... on DetectionState { detectionStateValue }
      ... on TemperatureSensor { value { value scale } }
      ... on RangeValue { rangeValue { value } }
    } }
  } }
}";

pub struct Account;

fn devices() -> Result<Vec<Unit>> {
    let list = call("GET", "/api/devices-v2/device", None)?;
    if !list["devices"].is_array() {
        return Err(Error::Unreachable("Amazon: unexpected answer (devices)".into()));
    }
    // Only for the sensors: the speakers do without.
    let known = endpoints("getDevicesBaseData", DEVICES, json!({})).unwrap_or_else(|e| {
        host::log("warn", &format!("sensors: {e:?}"));
        vec![]
    });
    Ok(Unit::all(&list, &known))
}

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account(ACCOUNT)?;
        match (api::field(&a, "email"), a["password"].as_str().filter(|p| !p.is_empty())) {
            (Some(email), Some(password)) => signin::sign_in(&email, password)?,
            _ if api::field(&a, "customer").is_some() => {}
            _ => return Err(Error::Invalid("Amazon: the e-mail and the password of the account are required".into())),
        }
        let names: Vec<String> = devices()?.into_iter().map(|u| u.name).collect();
        host::account_update(&json!({"shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

#[derive(Default)]
pub struct Alexa {
    units: RefCell<Vec<Unit>>,
    listed_at: Cell<i64>,
    read_at: Cell<i64>,
    /// The account the devices are of (its customer).
    of: RefCell<Option<String>>,
    players: RefCell<HashMap<String, Player>>,
    quiet: RefCell<HashSet<String>>,
    /// The volumes before Breezone muted: Amazon has no order to mute.
    before: RefCell<HashMap<String, i64>>,
}

/// The players from what Amazon tells: a session names every device it plays on.
fn players(volumes: &Value, sessions: &Value) -> HashMap<String, Player> {
    let mut out: HashMap<String, Player> = HashMap::new();
    for v in volumes["volumes"].as_array().into_iter().flatten() {
        let Some(serial) = v["dsn"].as_str() else { continue };
        let volume = v["speakerVolume"].as_i64();
        out.insert(serial.into(), Player { volume, muted: v["speakerMuted"] == true || volume == Some(0), now: None });
    }
    for s in sessions["mediaSessionList"].as_array().into_iter().flatten() {
        let now = &s["nowPlayingData"];
        let mut on: Vec<&str> = vec![];
        for e in s["endpointList"].as_array().into_iter().flatten() {
            on.extend(e["id"]["deviceSerialNumber"].as_str());
            on.extend(e["memberList"].as_array().into_iter().flatten().filter_map(|m| m["deviceSerialNumber"].as_str()));
        }
        for serial in on {
            let p = out.entry(serial.into()).or_default();
            // On its own and in a group: the one that plays wins.
            if !p.playing() {
                p.now = Some(now.clone());
            }
        }
    }
    out
}

/// What is said or asked: one line, not too long.
fn sentence(params: &State) -> Result<String> {
    let text: String = params.get("text").and_then(Value::as_str).unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Err(Error::Invalid("`text` is required".into()));
    }
    Ok(text.chars().take(MAX_TEXT).collect())
}

impl Alexa {
    /// Another account: nothing of the former one is told.
    fn owned(&self) -> Result<()> {
        let customer = api::session()?.customer;
        if self.of.borrow().as_ref() != Some(&customer) {
            self.units.borrow_mut().clear();
            self.players.borrow_mut().clear();
            self.quiet.borrow_mut().clear();
            self.before.borrow_mut().clear();
            self.read_at.set(0);
            *self.of.borrow_mut() = Some(customer);
        }
        Ok(())
    }

    fn list(&self) -> Result<()> {
        let mut list = devices()?;
        for u in &mut list {
            if let Some(old) = self.units.borrow().iter().find(|o| o.serial == u.serial) {
                u.features = old.features.clone();
                // The sensors were out of reach: those known stay.
                u.endpoint = u.endpoint.take().or_else(|| old.endpoint.clone());
            }
        }
        *self.units.borrow_mut() = list;
        self.listed_at.set(host::now());
        self.sensors();
        Ok(())
    }

    fn quiet(&self) {
        match call("GET", "/api/dnd/device-status-list", None) {
            Ok(v) => {
                let on = v["doNotDisturbDeviceStatusList"].as_array().into_iter().flatten().filter(|d| d["enabled"] == true);
                *self.quiet.borrow_mut() = on.filter_map(|d| Some(d["deviceSerialNumber"].as_str()?.to_string())).collect();
            }
            Err(e) => host::log("debug", &format!("do not disturb: {e:?}")),
        }
    }

    fn sensors(&self) {
        let ids: Vec<String> = self.units.borrow().iter().filter_map(|u| u.endpoint.clone()).collect();
        if ids.is_empty() {
            return;
        }
        match endpoints("getEndpointFeatures", SENSORS, json!({"endpointIds": ids})) {
            Ok(told) => {
                for u in self.units.borrow_mut().iter_mut() {
                    if let Some(e) = told.iter().find(|e| u.endpoint.is_some() && e["endpointId"].as_str() == u.endpoint.as_deref()) {
                        u.features = e["features"].clone();
                    }
                }
            }
            Err(e) => host::log("debug", &format!("sensors: {e:?}")),
        }
    }

    fn play(&self) -> Result<()> {
        // Any player answers for all of them.
        let Some(path) = self.units.borrow().iter().find(|u| u.kind != Kind::Monitor).map(|u| Self::at("/api/np/list-media-sessions", u)) else {
            return Ok(());
        };
        let sessions = call("GET", &path, None)?;
        let volumes = call("GET", "/api/devices/deviceType/dsn/audio/v1/allDeviceVolumes", None)?;
        let mut now = players(&volumes, &sessions);
        self.average(&mut now);
        *self.players.borrow_mut() = now;
        Ok(())
    }

    fn at(path: &str, u: &Unit) -> String {
        format!("{path}?deviceSerialNumber={}&deviceType={}", encode(&u.serial), encode(&u.model))
    }

    fn unit(&self, reference: &str) -> Result<(Unit, String)> {
        self.owned()?;
        if self.units.borrow().is_empty() {
            self.list()?;
            self.play()?;
        }
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        let unit = self.units.borrow().iter().find(|u| u.reference() == id).cloned();
        Ok((unit.ok_or_else(|| Error::Invalid(format!("{reference}: not a device of this account")))?, part.to_string()))
    }

    /// The speakers behind one: itself, or the members of a group.
    fn behind(&self, unit: &Unit) -> Vec<Unit> {
        match &unit.kind {
            Kind::Group(members) => self.units.borrow().iter().filter(|u| u.kind == Kind::Echo && members.contains(&u.serial)).cloned().collect(),
            _ => vec![unit.clone()],
        }
    }

    /// Runs an operation of the routines on these speakers, all at once.
    fn run(units: &[Unit], operation: &str, payload: impl Fn(&Unit, &str) -> Value) -> Result<()> {
        if units.is_empty() {
            return Err(Error::Invalid("this group has no speaker of this account".into()));
        }
        let s = api::session()?;
        let nodes: Vec<Value> = units
            .iter()
            .map(|u| {
                let mut p = payload(u, &s.customer);
                p["deviceType"] = json!(u.model);
                p["deviceSerialNumber"] = json!(u.serial);
                p["locale"] = json!(s.language());
                p["customerId"] = json!(s.customer);
                json!({"@type": "com.amazon.alexa.behaviors.model.OpaquePayloadOperationNode", "type": operation, "operationPayload": p})
            })
            .collect();
        let sequence = json!({
            "@type": "com.amazon.alexa.behaviors.model.Sequence",
            "startNode": {"@type": "com.amazon.alexa.behaviors.model.ParallelNode", "nodesToExecute": nodes},
        });
        call("POST", "/api/behaviors/preview", Some(&json!({"behaviorId": "PREVIEW", "sequenceJson": sequence.to_string(), "status": "ENABLED"}))).map(|_| ())
    }

    /// Gives each speaker its volume.
    fn set_volumes(&self, wanted: &[(Unit, i64)]) -> Result<()> {
        let units: Vec<Unit> = wanted.iter().map(|(u, _)| u.clone()).collect();
        let of = |u: &Unit| wanted.iter().find(|(w, _)| w.serial == u.serial).map_or(0, |(_, v)| *v);
        Self::run(&units, "Alexa.DeviceControls.Volume", |u, _| json!({"value": of(u).to_string()}))?;
        let mut players = self.players.borrow_mut();
        for (u, volume) in wanted {
            let p = players.entry(u.serial.clone()).or_default();
            p.volume = Some(*volume);
            p.muted = *volume == 0;
        }
        self.average(&mut players);
        Ok(())
    }

    /// A group has the volume of its members, on average.
    fn average(&self, players: &mut HashMap<String, Player>) {
        for u in self.units.borrow().iter() {
            let Kind::Group(members) = &u.kind else { continue };
            let of: Vec<(i64, bool)> = members.iter().filter_map(|m| players.get(m)).filter_map(|p| Some((p.volume?, p.muted))).collect();
            let p = players.entry(u.serial.clone()).or_default();
            if !of.is_empty() {
                p.volume = Some(of.iter().map(|(v, _)| v).sum::<i64>() / of.len() as i64);
                p.muted = of.iter().all(|(_, m)| *m);
            }
        }
    }

    /// Mutes, or gives each speaker its own volume back, those of a group included.
    fn mute(&self, unit: &Unit, muted: bool) -> Result<()> {
        let known = |u: &Unit| self.players.borrow().get(&u.serial).cloned().unwrap_or_default();
        let mut wanted = vec![];
        for u in self.behind(unit) {
            let p = known(&u);
            let heard = p.volume.filter(|v| *v > 0);
            if muted {
                if let Some(v) = heard {
                    self.before.borrow_mut().insert(u.serial.clone(), v);
                }
                wanted.push((u, 0));
            } else if p.muted {
                let v = self.before.borrow().get(&u.serial).copied().or(heard).unwrap_or(UNMUTED);
                wanted.push((u, v));
            }
        }
        // Nothing muted to give back.
        if wanted.is_empty() && !muted {
            return Ok(());
        }
        self.set_volumes(&wanted)
    }

    fn command(unit: &Unit, command: &Value) -> Result<()> {
        call("POST", &Self::at("/api/np/command", unit), Some(command)).map(|_| ())
    }

    fn player(&self, unit: &Unit, action: &str, params: &State) -> Result<()> {
        match action {
            "set" => {
                let known = self.players.borrow().get(&unit.serial).cloned().unwrap_or_default();
                let mut done = false;
                let volume = params.get("volume").and_then(Value::as_f64).map(|v| (v.round() as i64).clamp(0, 100));
                if let Some(v) = volume {
                    let wanted: Vec<(Unit, i64)> = self.behind(unit).into_iter().map(|u| (u, v)).collect();
                    self.set_volumes(&wanted)?;
                    done = true;
                }
                if let Some(muted) = params.get("muted").and_then(Value::as_bool) {
                    // A volume asked with it is the one wanted, not the one before.
                    if muted || volume.is_none() {
                        self.mute(unit, muted)?;
                    }
                    done = true;
                }
                if let Some(play) = params.get("playing").and_then(Value::as_bool) {
                    if known.now.is_some() {
                        Self::command(unit, &json!({"type": if play { "PlayCommand" } else { "PauseCommand" }}))?;
                    } else if play {
                        return Err(Error::Invalid(NOTHING.into()));
                    }
                    if let Some(now) = self.players.borrow_mut().get_mut(&unit.serial).and_then(|p| p.now.as_mut()) {
                        now["playerState"] = json!(if play { "PLAYING" } else { "PAUSED" });
                    }
                    done = true;
                }
                if !done {
                    return Err(Error::Invalid("nothing to change".into()));
                }
            }
            "next" => Self::command(unit, &json!({"type": "NextCommand"}))?,
            "previous" => Self::command(unit, &json!({"type": "PreviousCommand"}))?,
            "play_mode" => {
                let on = params.get("shuffle").and_then(Value::as_bool).ok_or_else(|| Error::Unsupported("repeat".into()))?;
                Self::command(unit, &json!({"type": "ShuffleCommand", "shuffle": on}))?;
                if let Some(now) = self.players.borrow_mut().get_mut(&unit.serial).and_then(|p| p.now.as_mut()) {
                    now["transport"]["shuffle"] = json!(if on { "SELECTED" } else { "ENABLED" });
                }
            }
            _ => return Err(Error::Unsupported(format!("media.player.{action}"))),
        }
        Ok(())
    }
}

impl Driver for Alexa {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Alexa::default())
    }

    fn describe(&self) -> Result<Described> {
        self.owned()?;
        self.list()?;
        Ok(Described { model: "Amazon Echo".into(), firmware: None, identity: None, devices: self.units.borrow().iter().flat_map(Unit::devices).collect() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.owned()?;
        let now = host::now();
        if now - self.listed_at.get() >= LIST_EVERY_S || self.units.borrow().is_empty() {
            self.list()?;
            self.read_at.set(0);
        }
        if now - self.read_at.get() >= READ_EVERY_S {
            self.play()?;
            self.quiet();
            if self.listed_at.get() != now {
                self.sensors();
            }
            self.read_at.set(now);
        }
        let (players, quiet) = (self.players.borrow(), self.quiet.borrow());
        Ok(self.units.borrow().iter().flat_map(|u| u.states(players.get(&u.serial), quiet.contains(&u.serial))).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (unit, part) = self.unit(reference)?;
        match (&unit.kind, part.as_str(), trait_name, action) {
            (Kind::Echo | Kind::Group(_), "", "media.player", _) => self.player(&unit, action, params)?,
            (Kind::Echo | Kind::Group(_), "", "voice.speech", "say") => {
                let text = sentence(params)?;
                Self::run(&self.behind(&unit), "Alexa.Speak", |u, customer| {
                    json!({
                        "textToSpeak": text,
                        "target": {"customerId": customer, "devices": [{"deviceSerialNumber": u.serial, "deviceTypeId": u.model}]},
                        "skillId": "amzn1.ask.1p.saysomething",
                    })
                })?;
            }
            (Kind::Echo, "", "voice.assistant", "ask") => {
                let text = sentence(params)?;
                Self::run(&[unit], "Alexa.TextCommand", |_, _| json!({"skillId": "amzn1.ask.1p.tellalexa", "text": text}))?;
            }
            (Kind::Echo, "dnd", "generic.switch", "set") => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` is required".into()))?;
                call("PUT", "/api/dnd/status", Some(&json!({"deviceSerialNumber": unit.serial, "deviceType": unit.model, "enabled": on})))?;
                if on {
                    self.quiet.borrow_mut().insert(unit.serial);
                } else {
                    self.quiet.borrow_mut().remove(&unit.serial);
                }
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        self.read_at.set(host::now() - READ_EVERY_S + SETTLE_S);
        host::changed();
        Ok(())
    }

    /// What tells the hardware apart, not where it is nor whose it is.
    fn diagnostic(&self) -> Result<Value> {
        let sensors = |u: &Unit| u.features.as_array().into_iter().flatten().filter_map(|f| f["name"].as_str().map(str::to_string)).collect::<Vec<_>>();
        let units: Vec<Value> = self.units.borrow().iter().map(|u| json!({"family": u.family, "type": u.model, "online": u.online(), "features": sensors(u)})).collect();
        Ok(json!({"units": units}))
    }
}

module!(driver: Alexa, service: Account);
