//! Ring Alarm and the outdoor lights of Ring (Beams): behind a hub, told by a WebSocket for each
//! home that has one:
//!
//!   GET prd-api-us.prd.rings.solutions/api/v1/clap/tickets?locationID=…&requestedTransport=ws
//!                                                     → {host, ticket, assets: [{uuid, kind}]}
//!   wss://{host}/ws?authcode={ticket}&ack=false
//!     → {channel: "message", msg: {msg: "DeviceInfoDocGetList", dst: hub}}   ← every device
//!     ← {channel: "DataUpdate", msg: {datatype: "DeviceInfoDocType", body}}  as it changes
//!     → {…, msg: {msg: "DeviceInfoSet", dst: hub, body: [{zid, command | device}]}}
//!
//! Breezone arms and disarms; it never calls the police nor the firemen.

use crate::api::{self, API};
use breezone_module_sdk::{device, host, json, serde_json, DeviceInfo, Error, Result, State, Value};
use std::collections::BTreeMap;

const LIST: &str = "DeviceInfoDocGetList";
/// How long the devices of a hub are waited for at first.
const LIST_MS: u32 = 8000;
/// The hub is asked something this often: a link that no longer speaks shows.
const ASK_EVERY_S: i64 = 60;
const SILENCE_S: i64 = 150;
/// A link that fails is not opened again before this long.
const RETRY_S: i64 = 60;
/// How long the alarm takes to change its mode.
const MODE_S: i64 = 6;
/// The longest Ring lets a light on, in seconds.
const LIGHT_S: i64 = 32_767;

pub const PREFIX: &str = "hub/";
const MODES: [(&str, &str); 3] = [("Désactivée", "none"), ("Domicile", "some"), ("Absent", "all")];

/// A state, once known, and its device.
type Part = (DeviceInfo, Option<State>);

fn state(v: Value) -> State {
    v.as_object().cloned().unwrap_or_default()
}

fn yes_no(yes: bool) -> State {
    state(json!({"code": if yes { "yes" } else { "no" }, "text": if yes { "Oui" } else { "Non" }}))
}

fn faulted(v: &Value) -> bool {
    v["faulted"] == true
}

fn active(v: &Value) -> bool {
    v["alarmStatus"] == "active"
}

/// How a light or a plug is switched.
#[derive(Clone, Copy, PartialEq)]
enum Switched {
    /// By its own field: what Z-Wave brings.
    Field,
    /// By a mode, for a while: the lights of Ring.
    Mode,
    /// A group of those, by the API.
    Group,
}

/// A device of a hub.
struct Unit {
    hub: String,
    data: Value,
}

impl Unit {
    fn kind(&self) -> &str {
        self.data["deviceType"].as_str().unwrap_or_default()
    }

    fn name(&self) -> &str {
        self.data["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Ring")
    }

    fn hidden(&self) -> bool {
        self.data["tags"].as_array().is_some_and(|t| t.iter().any(|t| t == "hidden"))
    }

    fn online(&self) -> bool {
        self.data["commStatus"] != "error"
    }

    fn battery(&self) -> Option<f64> {
        if self.data["batteryStatus"] == "none" {
            return None;
        }
        // Z-Wave stops at 99.
        self.data["batteryLevel"].as_f64().map(|b| if b >= 99.0 { 100.0 } else { b.max(0.0) })
    }

    /// Whether it is an alarm that is armed: a home with lights only has a panel too.
    fn arms(&self) -> bool {
        self.data["supportedAlarmTypes"].as_array().is_none_or(|t| t.iter().any(|t| t == "burglar-alarm"))
    }

    fn switched(&self) -> Option<Switched> {
        match self.kind() {
            "switch" | "switch.multilevel" | "switch.multilevel.bulb" if self.data["categoryId"] != 17 => Some(Switched::Field),
            "switch.beams" | "switch.multilevel.beams" | "switch.transformer.beams" => Some(Switched::Mode),
            "group.light-group.beams" if self.data["groupId"].is_string() => Some(Switched::Group),
            _ => None,
        }
    }

    fn dims(&self) -> bool {
        self.kind().starts_with("switch.multilevel") && self.data["level"].is_number()
    }

    /// Its devices for Breezone, the first one its own; none for what does nothing here (a hub, a keypad).
    fn parts(&self, zid: &str) -> Vec<Part> {
        let (d, name) = (&self.data, self.name());
        let sensor = |contract: &str, v: Value| (device(format!("{PREFIX}{zid}"), "sensor", &[contract], name), Some(state(v)));
        let also = |part: &str, label: &str, yes: bool| (device(format!("{PREFIX}{zid}/{part}"), "sensor", &["generic.sensor@1"], format!("{name} · {label}")), Some(yes_no(yes)));
        let mut tells_battery = true;
        let mut out = match self.kind() {
            "security-panel" if self.arms() => {
                tells_battery = false;
                let mode = MODES.iter().find(|(_, m)| d["mode"] == *m).map(|(label, _)| *label);
                let options: Vec<&str> = MODES.iter().map(|(label, _)| *label).collect();
                let ringing = d["alarmInfo"]["state"].as_str().is_some_and(|s| s != "entry-delay");
                let part = |part: &str, kind: &str, contract: &str, label: &str| device(format!("{PREFIX}{zid}{part}"), kind, &[contract], label);
                vec![
                    (part("", "select", "generic.select@1", "Alarme Ring"), mode.map(|m| state(json!({"value": m, "options": options})))),
                    (part("/ringing", "sensor", "generic.sensor@1", "Alarme Ring · déclenchée"), Some(yes_no(ringing))),
                    (part("/siren", "generic.switch", "generic.switch@1", "Alarme Ring · sirène"), Some(state(json!({"on": d["siren"]["state"] == "on"})))),
                ]
            }
            "sensor.contact" | "sensor.zone" | "sensor.tilt" => vec![sensor("sensor.contact@1", json!({"open": faulted(d)}))],
            "sensor.motion" => vec![sensor("sensor.motion@1", json!({"motion": faulted(d)}))],
            "motion-sensor.beams" => vec![sensor("sensor.motion@1", json!({"motion": d["motionStatus"] == "faulted"}))],
            "sensor.glassbreak" => vec![sensor("sensor.vibration@1", json!({"vibration": faulted(d)}))],
            "sensor.water" => vec![sensor("sensor.leak@1", json!({"leak": faulted(d)}))],
            "sensor.flood-freeze" => vec![sensor("sensor.leak@1", json!({"leak": faulted(&d["flood"])})), also("freeze", "gel", faulted(&d["freeze"]))],
            "sensor.freeze" => {
                tells_battery = false;
                vec![sensor("generic.sensor@1", Value::Object(yes_no(faulted(d))))]
            }
            "sensor.temperature" => match d["celsius"].as_f64() {
                Some(t) => vec![sensor("environment.sensor@1", json!({"temperature": t}))],
                None => vec![],
            },
            "alarm.smoke" => vec![sensor("sensor.smoke@1", json!({"smoke": active(d)}))],
            "alarm.co" => {
                tells_battery = false;
                vec![sensor("generic.sensor@1", Value::Object(yes_no(active(d))))]
            }
            "listener.smoke-co" => vec![sensor("sensor.smoke@1", json!({"smoke": active(&d["smoke"])})), also("co", "monoxyde de carbone", active(&d["co"]))],
            "comp.bluejay.sensor_bluejay_wsc" => {
                let of = |k: &str| active(&d["components"][k]);
                vec![sensor("sensor.smoke@1", json!({"smoke": of("alarm.smoke")})), also("co", "monoxyde de carbone", of("alarm.co"))]
            }
            kind if kind == "lock" || kind.starts_with("lock.") => {
                let s = match d["locked"].as_str() {
                    Some(s @ ("locked" | "unlocked" | "jammed")) => Some(state(json!({"locked": s == "locked", "status": s}))),
                    _ => None,
                };
                vec![(device(format!("{PREFIX}{zid}"), "lock", &["lock@1"], name), s)]
            }
            _ => match self.switched() {
                Some(how) => {
                    // A plug, unless Ring files it among the lights.
                    let plug = matches!(self.kind(), "switch" | "switch.beams") && d["categoryId"] != 2;
                    let mut s = state(json!({"on": d["on"] == true}));
                    if let Some(level) = d["level"].as_f64().filter(|_| self.dims() && !plug) {
                        s.insert("brightness".into(), json!((level * 100.0).round().clamp(0.0, 100.0) as i64));
                    }
                    let (kind, contract) = if plug { ("switch.relay", "switch.relay@1") } else { ("light", "light@1") };
                    tells_battery = false;
                    let mut parts = vec![(device(format!("{PREFIX}{zid}"), kind, &[contract], name), Some(s))];
                    if let Some(b) = self.battery().filter(|_| how == Switched::Mode) {
                        let info = device(format!("{PREFIX}{zid}/battery"), "generic.sensor", &["generic.sensor@1"], format!("{name} · batterie"));
                        parts.push((info, Some(state(json!({"value": b, "unit": "%"})))));
                    }
                    parts
                }
                None => vec![],
            },
        };
        if let (true, Some(b), Some((_, Some(s)))) = (tells_battery, self.battery(), out.first_mut()) {
            s.insert("battery".into(), json!(b));
        }
        if !self.online() {
            out.iter_mut().for_each(|(_, s)| *s = None);
        }
        out
    }
}

/// The link of a home.
struct Link {
    location: String,
    subscription: Option<u32>,
    /// The hubs whose devices are still awaited.
    awaited: Vec<String>,
    hubs: Vec<String>,
    offline: Vec<String>,
    failed: bool,
    tried_at: i64,
    asked_at: i64,
    heard_at: i64,
    seq: u64,
    units: BTreeMap<String, Unit>,
}

/// General fields, then those of the device.
fn flat(v: &Value) -> serde_json::Map<String, Value> {
    [&v["general"]["v2"], &v["device"]["v1"]].into_iter().filter_map(Value::as_object).flat_map(|o| o.clone()).collect()
}

impl Link {
    fn new(location: String) -> Self {
        Link {
            location,
            subscription: None,
            awaited: vec![],
            hubs: vec![],
            offline: vec![],
            failed: false,
            tried_at: i64::MIN,
            asked_at: 0,
            heard_at: 0,
            seq: 0,
            units: BTreeMap::new(),
        }
    }

    fn open(&mut self) -> Result<()> {
        self.close();
        let now = host::now();
        self.tried_at = now;
        let query = format!("clap/tickets?locationID={}&enableExtendedEmergencyCellUsage=true&requestedTransport=ws", api::encode(&self.location));
        let v = api::ticket(&query, "GET")?;
        let assets = v["assets"].as_array().into_iter().flatten();
        self.hubs = assets
            .filter(|a| a["kind"].as_str().is_some_and(|k| k.starts_with("base_station") || k.starts_with("beams_bridge")))
            .filter_map(|a| a["uuid"].as_str())
            .map(str::to_string)
            .collect();
        let (Some(at), Some(ticket)) = (v["host"].as_str(), v["ticket"].as_str()) else {
            return Err(Error::Unreachable("Ring: unexpected answer for the alarm".into()));
        };
        if self.hubs.is_empty() {
            return Ok(());
        }
        self.subscription = Some(host::subscribe(&format!("wss://{at}/ws?authcode={}&ack=false", api::encode(ticket)))?);
        (self.asked_at, self.heard_at) = (now, now);
        self.offline.clear();
        self.awaited = self.hubs.clone();
        for hub in self.hubs.clone() {
            self.say(json!({"msg": LIST, "dst": hub}))?;
        }
        Ok(())
    }

    fn say(&mut self, mut msg: Value) -> Result<()> {
        let s = self.subscription.ok_or_else(|| Error::Unreachable("Ring: the alarm is not connected".into()))?;
        self.seq += 1;
        msg["seq"] = json!(self.seq);
        host::send(s, json!({"channel": "message", "msg": msg}).to_string().as_bytes())
    }

    /// Opens the link when it has to be, or makes sure it still speaks.
    fn keep(&mut self) {
        let now = host::now();
        if self.subscription.is_some() {
            let silent = now - self.heard_at > SILENCE_S;
            let asked = if silent || now - self.asked_at < ASK_EVERY_S {
                Ok(())
            } else {
                self.asked_at = now;
                self.hubs.first().cloned().map_or(Ok(()), |hub| self.say(json!({"msg": "RoomGetList", "dst": hub})))
            };
            if !silent && asked.is_ok() {
                return;
            }
            self.close();
        }
        if now.saturating_sub(self.tried_at) >= RETRY_S {
            match self.open() {
                Ok(()) => self.failed = false,
                Err(e) => {
                    self.close();
                    host::log(if self.failed { "debug" } else { "warn" }, &format!("Ring alarm: {e:?}"));
                    self.failed = true;
                }
            }
        }
    }

    /// The devices of a link just opened, waited for.
    fn settle(&mut self) {
        let until = host::now() + i64::from(LIST_MS / 1000);
        while let (Some(s), false) = (self.subscription, self.awaited.is_empty() || host::now() >= until) {
            let left = (until - host::now()).max(1) as u32 * 1000;
            let Ok(data) = host::receive(s, left) else { break };
            self.heard(&data);
        }
        // A hub that says nothing holds one reading, not all of them.
        self.awaited.clear();
    }

    /// Whether what came changes something.
    fn heard(&mut self, data: &[u8]) -> bool {
        self.heard_at = host::now();
        let Ok(v) = serde_json::from_slice::<Value>(data) else { return false };
        let msg = &v["msg"];
        let body = || msg["body"].as_array().into_iter().flatten();
        if msg["datatype"] == "HubDisconnectionEventType" {
            // Asked to connect again.
            self.close();
            self.tried_at = i64::MIN;
            return true;
        }
        if msg["msg"] == LIST && msg["body"].is_array() {
            let hub = msg["src"].as_str().unwrap_or_default().to_string();
            self.awaited.retain(|h| *h != hub);
            self.units.retain(|_, u| u.hub != hub);
            for data in body().map(flat) {
                if let Some(zid) = data.get("zid").and_then(Value::as_str).map(str::to_string) {
                    self.units.insert(zid, Unit { hub: hub.clone(), data: Value::Object(data) });
                }
            }
            return true;
        }
        if v["channel"] != "DataUpdate" {
            return false;
        }
        if msg["msg"] == "SessionInfo" {
            let mut back = vec![];
            for s in body() {
                let Some(hub) = s["assetUuid"].as_str().filter(|h| self.hubs.iter().any(|x| x == h)) else { continue };
                let was = self.offline.iter().any(|h| h == hub);
                match (s["connectionStatus"] == "online", was) {
                    (true, true) => {
                        self.offline.retain(|h| h != hub);
                        back.push(hub.to_string());
                    }
                    (false, false) => self.offline.push(hub.to_string()),
                    _ => {}
                }
            }
            // What changed while it was away.
            for hub in back {
                let _ = self.say(json!({"msg": LIST, "dst": hub}));
            }
            return true;
        }
        if msg["datatype"] != "DeviceInfoDocType" {
            return false;
        }
        let mut changed = false;
        for update in body().map(flat) {
            let zid = update.get("zid").and_then(Value::as_str);
            if let Some(kept) = zid.and_then(|z| self.units.get_mut(z)).and_then(|u| u.data.as_object_mut()) {
                kept.extend(update);
                changed = true;
            }
        }
        changed
    }

    fn close(&mut self) {
        if let Some(s) = self.subscription.take() {
            host::unsubscribe(s);
        }
        self.awaited.clear();
    }

    fn set(&mut self, zid: &str, what: Value) -> Result<()> {
        let hub = self.units.get(zid).map(|u| u.hub.clone()).unwrap_or_default();
        let mut body = what;
        body["zid"] = json!(zid);
        self.say(json!({"msg": "DeviceInfoSet", "datatype": "DeviceInfoSetType", "dst": hub, "body": [body]}))
    }

    fn command(&mut self, zid: &str, command: &str, data: Value) -> Result<()> {
        self.set(zid, json!({"command": {"v1": [{"commandType": command, "data": data}]}}))
    }

    /// Shows what an order changed before Ring says it.
    fn shows(&mut self, zid: &str, fields: Value) {
        if let (Some(Value::Object(kept)), Value::Object(fields)) = (self.units.get_mut(zid).map(|u| &mut u.data), fields) {
            kept.extend(fields);
        }
        host::changed();
    }

    /// Arms or disarms, and waits for the alarm to say so: Ring refuses in silence when a door is open.
    fn arm(&mut self, zid: &str, label: &str) -> Result<()> {
        let mode = MODES.iter().find(|(l, _)| *l == label).map(|(_, m)| *m).ok_or_else(|| Error::Invalid(format!("{label}: not a mode of the alarm")))?;
        self.command(zid, "security-panel.switch-mode", json!({"mode": mode}))?;
        let until = host::now() + MODE_S;
        while let Some(s) = self.subscription {
            if self.units.get(zid).is_some_and(|u| u.data["mode"] == mode) {
                host::changed();
                return Ok(());
            }
            let left = until - host::now();
            let Some(data) = (left > 0).then(|| host::receive(s, left as u32 * 1000).ok()).flatten() else { break };
            self.heard(&data);
        }
        Err(Error::Unreachable("the alarm did not change its mode: a door or a window may be open".into()))
    }

    fn act(&mut self, zid: &str, part: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let unsupported = || Error::Unsupported(format!("{PREFIX}{zid}/{part}: {trait_name}.{action}"));
        let unit = self.units.get(zid).ok_or_else(unsupported)?;
        let (kind, how, dims) = (unit.kind().to_string(), unit.switched(), unit.dims());
        let on = params.get("on").and_then(Value::as_bool);
        match (kind.as_str(), part, trait_name, action) {
            ("security-panel", "", "generic.select", "set") => {
                let label = params.get("value").and_then(Value::as_str).ok_or_else(|| Error::Invalid("`value` is required".into()))?;
                self.arm(zid, label)
            }
            ("security-panel", "siren", "generic.switch", "set") => {
                let on = on.ok_or_else(|| Error::Invalid("`on` is required".into()))?;
                self.command(zid, if on { "security-panel.sound-siren" } else { "security-panel.silence-siren" }, json!({}))?;
                self.shows(zid, json!({"siren": {"state": if on { "on" } else { "off" }}}));
                Ok(())
            }
            (k, "", "lock", "set") if k == "lock" || k.starts_with("lock.") => {
                let locked = params.get("locked").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`locked` is required".into()))?;
                // What it did is told by the lock itself.
                self.command(zid, if locked { "lock.lock" } else { "lock.unlock" }, json!({}))
            }
            (_, "", "light" | "switch.relay", "set") => {
                let how = how.ok_or_else(unsupported)?;
                let level = params.get("brightness").and_then(Value::as_f64).filter(|_| dims).map(|b| (b / 100.0).clamp(0.01, 1.0));
                if let Some(level) = level.filter(|_| on != Some(false)) {
                    self.set(zid, json!({"device": {"v1": {"level": level}}}))?;
                    self.shows(zid, json!({"level": level}));
                }
                let Some(on) = on.or(level.map(|_| true)) else { return Err(Error::Invalid("`on` is required".into())) };
                match how {
                    Switched::Field => self.set(zid, json!({"device": {"v1": {"on": on}}}))?,
                    Switched::Mode if on => self.command(zid, "light-mode.set", json!({"lightMode": "on", "duration": LIGHT_S}))?,
                    Switched::Mode => self.command(zid, "light-mode.set", json!({"lightMode": "default"}))?,
                    Switched::Group => {
                        let group = self.units.get(zid).and_then(|u| u.data["groupId"].as_str()).unwrap_or_default().to_string();
                        let url = format!("{API}/groups/v1/locations/{}/groups/{}/devices", api::encode(&self.location), api::encode(&group));
                        let a = api::send("POST", &url, Some(&json!({"lights_on": {"duration_seconds": LIGHT_S, "enabled": on}})), 15_000)?;
                        if !(200..300).contains(&a.status) {
                            return Err(Error::Unreachable(format!("Ring: HTTP {}", a.status)));
                        }
                    }
                }
                self.shows(zid, json!({"on": on}));
                Ok(())
            }
            _ => Err(unsupported()),
        }
    }
}

/// The hubs of the account.
#[derive(Default)]
pub struct Hubs(Vec<Link>);

/// The homes of the account that have a hub.
pub fn locations(list: &Value) -> Vec<String> {
    let mut out: Vec<String> =
        ["base_stations", "beams_bridges"].iter().flat_map(|k| list[*k].as_array().into_iter().flatten()).filter_map(|h| h["location_id"].as_str()).map(str::to_string).collect();
    out.sort();
    out.dedup();
    out
}

impl Hubs {
    /// Keeps a link to each of these homes.
    pub fn keep(&mut self, locations: &[String]) {
        self.0.retain_mut(|l| {
            let kept = locations.contains(&l.location);
            if !kept {
                l.close();
            }
            kept
        });
        for location in locations {
            if !self.0.iter().any(|l| l.location == *location) {
                self.0.push(Link::new(location.clone()));
            }
        }
        for link in &mut self.0 {
            link.keep();
            link.settle();
        }
    }

    pub fn heard(&mut self, subscription: u32, data: &[u8]) -> bool {
        self.0.iter_mut().find(|l| l.subscription == Some(subscription)).is_some_and(|l| l.heard(data))
    }

    fn parts(&self) -> impl Iterator<Item = Part> + '_ {
        self.0.iter().flat_map(|l| {
            // Nothing is known of what no longer speaks.
            let gone = move |u: &Unit| l.subscription.is_none() || l.offline.contains(&u.hub);
            l.units.iter().filter(|(_, u)| !u.hidden()).flat_map(move |(zid, u)| {
                let gone = gone(u);
                u.parts(zid).into_iter().map(move |(d, s)| (d, s.filter(|_| !gone)))
            })
        })
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        self.parts().map(|(d, _)| d).collect()
    }

    pub fn states(&self) -> Vec<(String, State)> {
        self.parts().filter_map(|(d, s)| Some((d.reference, s?))).collect()
    }

    pub fn act(&mut self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let path = reference.strip_prefix(PREFIX).unwrap_or(reference);
        let (zid, part) = path.split_once('/').unwrap_or((path, ""));
        let link = self.0.iter_mut().find(|l| l.units.contains_key(zid)).ok_or_else(|| Error::Invalid(format!("{reference}: not a device of this account")))?;
        link.act(zid, part, trait_name, action, params)
    }

    pub fn close(&mut self) {
        self.0.iter_mut().for_each(Link::close);
        self.0.clear();
    }

    /// The kinds of devices, not their names nor their homes.
    pub fn diagnostic(&self) -> Value {
        self.0
            .iter()
            .map(|l| json!({"open": l.subscription.is_some(), "hubs": l.hubs.len(), "offline": l.offline.len(), "devices": l.units.values().map(Unit::kind).collect::<Vec<_>>()}))
            .collect()
    }
}
