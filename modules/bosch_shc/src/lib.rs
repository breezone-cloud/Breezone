//! Bosch Smart Home, through its controller (SHC I and II) on the local network.
//!
//!   POST :8443/smarthome/clients   → Breezone registers its certificate, the button of the
//!                                    controller pressed, with the password of the system
//!   GET  :8444/smarthome/devices, /services, /rooms, /scenarios, /intrusion/states/system
//!   PUT  :8444/smarthome/devices/{id}/services/{service}/state
//!   POST :8444/remote/json-rpc     → `RE/longPoll`: what changes, as it changes
//!
//! Port 8444 knows its clients by the certificate they show.

mod home;
mod http;
#[cfg(test)]
mod tests;

use base64::Engine;
use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Found, HardwareRoom, Result, Scene, State, Value};
use home::Device;
use http::Connection;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

const TIMEOUT_MS: u32 = 10_000;
const CLIENT: &str = "oss_breezone";
const KEPT: &str = "identity";
const LIST_S: i64 = 900;
/// The controller holds a poll this long.
const POLL_S: i64 = 30;
const ALARM: &str = "alarm";
const DISARMED: &str = "Désactivée";
const PROFILES: [&str; 3] = ["Protection complète", "Protection partielle", "Protection personnalisée"];
const PRESS: &str = "hold the button on the front of the Bosch controller until its light flashes, then send again";

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.len() <= 253 && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

fn information(host_: &str) -> Result<Value> {
    let a = host::request_insecure("GET", &format!("https://{host_}:8446/smarthome/public/information"), &[], None, 5000)?;
    let v = a.json().unwrap_or(Value::Null);
    if a.status != 200 || !v["shcIpAddress"].is_string() {
        return Err(Error::Invalid("this address is not a Bosch Smart Home controller".into()));
    }
    Ok(v)
}

fn mac(info: &Value) -> Option<String> {
    info["macAddress"].as_str().map(|m| m.replace('-', ":").to_lowercase()).filter(|m| !m.is_empty())
}

pub struct Bosch {
    host: String,
    password: String,
    calls: RefCell<Option<Connection>>,
    poll: RefCell<Option<Connection>>,
    /// The name of the poll, and when it was asked.
    asked: RefCell<(String, i64)>,
    devices: RefCell<Vec<Device>>,
    rooms: RefCell<BTreeMap<String, String>>,
    intrusion: RefCell<Value>,
    listed_at: Cell<i64>,
}

impl Bosch {
    /// The certificate the controller knows, registered with it when there is none.
    fn identity(&self) -> Result<(String, String)> {
        let kept: Option<Value> = host::store_get(KEPT).and_then(|b| serde_json::from_slice(&b).ok());
        if let Some((c, k)) = kept.as_ref().and_then(|v| Some((v["certificate"].as_str()?, v["key"].as_str()?))) {
            return Ok((c.into(), k.into()));
        }
        information(&self.host)?;
        let (certificate, key) = host::tls_identity("Breezone")?;
        let flat = certificate
            .replace('\n', "")
            .replace("-----BEGIN CERTIFICATE-----", "-----BEGIN CERTIFICATE-----\r")
            .replace("-----END CERTIFICATE-----", "\r-----END CERTIFICATE-----");
        // Its own name for each certificate: another Breezone of the home is another client.
        let id = format!("{CLIENT}_{:08x}", flat.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193)));
        let body = json!({"@type": "client", "id": id, "name": "oss_breezone_Binding", "primaryRole": "ROLE_RESTRICTED_CLIENT", "certificate": flat}).to_string();
        let password = base64::engine::general_purpose::STANDARD.encode(&self.password);
        let headers = [("Content-Type", "application/json"), ("Systempassword", password.as_str())];
        // Closed to everyone while its button was not pressed.
        let a = host::request_insecure("POST", &format!("https://{}:8443/smarthome/clients", self.host), &headers, Some(body.as_bytes()), TIMEOUT_MS)
            .map_err(|_| Error::Invalid(PRESS.into()))?;
        match a.status {
            200..=299 => {}
            401 | 403 => return Err(Error::Invalid("the Bosch controller refuses the system password".into())),
            _ => return Err(Error::Invalid(PRESS.into())),
        }
        host::store_set(KEPT, Some(json!({"certificate": certificate, "key": key}).to_string().as_bytes()));
        Ok((certificate, key))
    }

    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        if self.calls.borrow().is_none() {
            *self.calls.borrow_mut() = Some(Connection::new(&self.host, &self.identity()?));
        }
        let body = body.map(Value::to_string);
        let a = self.calls.borrow_mut().as_mut().expect("opened above").ask(method, path, body.as_deref())?;
        match a.status {
            200..=299 => Ok(serde_json::from_slice(&a.body).unwrap_or(Value::Null)),
            401 | 403 => {
                // Removed from its application: registered again.
                host::store_set(KEPT, None);
                self.forget();
                Err(Error::Invalid("the Bosch controller no longer knows Breezone: hold its button until its light flashes".into()))
            }
            s => Err(Error::Unreachable(format!("Bosch controller: HTTP {s}"))),
        }
    }

    fn forget(&self) {
        for c in [self.calls.take(), self.poll.take()].iter_mut().flatten() {
            c.close();
        }
    }

    fn get(&self, path: &str) -> Result<Value> {
        self.call("GET", &format!("/smarthome{path}"), None)
    }

    fn list(&self) -> Result<()> {
        let rooms = self.get("/rooms")?;
        *self.rooms.borrow_mut() = rooms.as_array().into_iter().flatten().filter_map(|r| Some((r["id"].as_str()?.to_string(), r["name"].as_str()?.to_string()))).collect();
        let devices = self.get("/devices")?;
        let services = self.get("/services")?;
        let mut all: Vec<Device> = vec![];
        for d in devices.as_array().into_iter().flatten().filter(|d| d["deleted"] != true) {
            let Some(id) = d["id"].as_str() else { continue };
            let room = d["roomId"].as_str().and_then(|r| self.rooms.borrow().get(r).cloned());
            let model = d["deviceModel"].as_str().unwrap_or_default().to_string();
            // The heating of a room is named after a number.
            let name = match (model.as_str(), &room) {
                ("ROOM_CLIMATE_CONTROL", Some(r)) => format!("Chauffage {r}"),
                _ => d["name"].as_str().map(str::trim).filter(|n| !n.is_empty() && *n != "-").unwrap_or(&model).to_string(),
            };
            all.push(Device { id: id.into(), name, model, room, services: BTreeMap::new() });
        }
        for s in services.as_array().into_iter().flatten() {
            Self::apply(&mut all, s);
        }
        *self.devices.borrow_mut() = all;
        self.listed_at.set(host::now());
        Ok(())
    }

    /// Takes the state of a service; its device and it when it changed.
    fn apply(all: &mut [Device], s: &Value) -> Option<(String, String)> {
        let (id, service) = (s["deviceId"].as_str()?, s["id"].as_str()?);
        let d = all.iter_mut().find(|d| d.id == id)?;
        let mut state = s["state"].clone();
        if service == "BatteryLevel" {
            let entries = s["faults"]["entries"].as_array();
            let low = entries.into_iter().flatten().any(|f| f["type"].as_str().is_some_and(|t| t.contains("LOW")));
            state = json!({"low": low});
        }
        if !state.is_object() {
            return None;
        }
        (d.services.insert(service.into(), state.clone()) != Some(state)).then(|| (id.into(), service.into()))
    }

    fn rpc(method: &str, params: &Value) -> String {
        json!([{"jsonrpc": "2.0", "method": method, "params": params}]).to_string()
    }

    /// Starts to follow what changes. Without it, everything is still read from time to time.
    fn follow(&self) -> Result<()> {
        let now = host::now();
        if self.poll.borrow().is_some() && now - self.asked.borrow().1 < 3 * POLL_S {
            return Ok(());
        }
        let identity = self.identity()?;
        if let Some(mut old) = self.poll.take() {
            old.close();
        }
        let mut c = Connection::new(&self.host, &identity);
        let a = c.ask("POST", "/remote/json-rpc", Some(&Self::rpc("RE/subscribe", &json!(["com/bosch/sh/remote/*", null]))))?;
        let v: Value = serde_json::from_slice(&a.body).unwrap_or_default();
        let id = v[0]["result"].as_str().ok_or_else(|| Error::Unreachable("the Bosch controller does not tell its changes".into()))?;
        *self.asked.borrow_mut() = (id.into(), now);
        c.send("POST", "/remote/json-rpc", Some(&Self::rpc("RE/longPoll", &json!([id, POLL_S]))))?;
        *self.poll.borrow_mut() = Some(c);
        Ok(())
    }

    fn refresh(&self) -> Result<()> {
        let followed = self.poll.borrow().is_some();
        if self.devices.borrow().is_empty() || host::now() - self.listed_at.get() > LIST_S || !followed {
            self.list()?;
        }
        if !followed || self.intrusion.borrow().is_null() {
            *self.intrusion.borrow_mut() = self.get("/intrusion/states/system").unwrap_or(json!({}));
        }
        if let Err(e) = self.follow() {
            host::log("info", &format!("{e:?}"));
        }
        Ok(())
    }

    fn alarm(&self) -> Option<Vec<(String, State)>> {
        let v = self.intrusion.borrow();
        let armed = v["armingState"]["state"].as_str()?;
        let profile = v["activeConfigurationProfile"]["profileId"].as_str().and_then(|p| p.parse::<usize>().ok()).and_then(|p| PROFILES.get(p)).unwrap_or(&PROFILES[0]);
        let said = if armed == "SYSTEM_DISARMED" { DISARMED } else { profile };
        let ringing = v["alarmState"]["value"].as_str().is_some_and(|a| !matches!(a, "ALARM_OFF" | "UNKNOWN"));
        let of = |v: Value| v.as_object().cloned().unwrap_or_default().into_iter().collect();
        let options = [&[DISARMED], &PROFILES[..]].concat();
        Some(vec![
            (ALARM.into(), of(json!({"value": said, "options": options}))),
            (format!("{ALARM}/ringing"), of(json!({"code": if ringing { "yes" } else { "no" }, "text": if ringing { "Oui" } else { "Non" }}))),
        ])
    }

    fn reference(id: &str, part: &str) -> String {
        if part.is_empty() {
            id.to_string()
        } else {
            format!("{id}/{part}")
        }
    }
}

impl Driver for Bosch {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).filter(|h| valid_host(h)).ok_or_else(|| Error::Invalid("invalid address".into()))?;
        let password = secret.as_ref().and_then(|s| s["password"].as_str()).unwrap_or_default().to_string();
        Ok(Bosch {
            host: host_.into(),
            password,
            calls: RefCell::default(),
            poll: RefCell::default(),
            asked: RefCell::default(),
            devices: RefCell::default(),
            rooms: RefCell::default(),
            intrusion: RefCell::default(),
            listed_at: Cell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.list()?;
        self.refresh()?;
        let info = information(&self.host).unwrap_or(Value::Null);
        let mut devices = vec![];
        for d in self.devices.borrow().iter() {
            for p in d.parts(host::now()) {
                let name = if p.label.is_empty() { d.name.clone() } else { format!("{} – {}", d.name, p.label) };
                devices.push(device(Self::reference(&d.id, p.part), p.kind, &[p.of], name));
            }
        }
        if self.alarm().is_some() {
            devices.push(device(ALARM, "select", &["generic.select@1"], "Alarme Bosch"));
            devices.push(device(format!("{ALARM}/ringing"), "sensor", &["generic.sensor@1"], "Alarme Bosch – déclenchée"));
        }
        let firmware = ["swInstalledVersion"].iter().find_map(|k| info["softwareUpdateState"][*k].as_str()).map(str::to_string);
        Ok(Described { model: "Bosch Smart Home Controller".into(), firmware, identity: mac(&info).map(|m| format!("bosch-shc-{m}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        let now = host::now();
        let mut out: Vec<(String, State)> = self.devices.borrow().iter().flat_map(|d| d.parts(now).into_iter().map(|p| (Self::reference(&d.id, p.part), p.state))).collect();
        out.extend(self.alarm().into_iter().flatten());
        Ok(out)
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let answer = {
            let mut poll = self.poll.borrow_mut();
            let Some(c) = poll.as_mut().filter(|c| c.socket == Some(subscription)) else { return Ok(()) };
            c.buffer.extend(data);
            http::take(&mut c.buffer)
        };
        let Some(answer) = answer else { return Ok(()) };
        let v: Value = serde_json::from_slice(&answer.body).unwrap_or_default();
        let Some(news) = v[0]["result"].as_array() else {
            // The controller forgot this poll: asked anew at the next reading.
            if let Some(mut c) = self.poll.take() {
                c.close();
            }
            return Ok(());
        };
        let mut changed = false;
        for n in news {
            match n["@type"].as_str() {
                Some("DeviceServiceData") => {
                    let applied = Self::apply(&mut self.devices.borrow_mut(), n);
                    changed |= applied.is_some();
                    if let Some((id, _)) = applied.filter(|(_, s)| s == "Keypad") {
                        if let Some((button, how, _)) = home::pressed(&n["state"]) {
                            host::pressed(&id, button, how);
                        }
                    }
                }
                Some("systemState" | "armingState" | "alarmState" | "activeConfigurationProfile") => {
                    self.intrusion.take();
                    changed = true;
                }
                // Something added, removed or renamed.
                Some("device" | "room") => self.listed_at.set(0),
                _ => {}
            }
        }
        let id = self.asked.borrow().0.clone();
        self.asked.borrow_mut().1 = host::now();
        if let Some(c) = self.poll.borrow_mut().as_mut() {
            c.send("POST", "/remote/json-rpc", Some(&Self::rpc("RE/longPoll", &json!([id, POLL_S]))))?;
        }
        if changed {
            host::changed();
        }
        Ok(())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (reference, trait_name, action) == (ALARM, "generic.select", "set") {
            let said = params.get("value").and_then(Value::as_str).unwrap_or_default();
            if said == DISARMED {
                self.call("POST", "/smarthome/intrusion/actions/disarm", None)?;
            } else {
                let profile = PROFILES.iter().position(|p| *p == said).ok_or_else(|| Error::Invalid(format!("{said}: no such choice")))?;
                self.call("POST", "/smarthome/intrusion/actions/arm", Some(&json!({"@type": "armRequest", "profileId": profile.to_string()})))?;
            }
            self.intrusion.take();
            host::changed();
            return Ok(());
        }
        if self.devices.borrow().is_empty() {
            self.list()?;
        }
        let (id, part) = {
            let all = self.devices.borrow();
            let d = all.iter().find(|d| reference == d.id || reference.strip_prefix(&d.id).is_some_and(|r| r.starts_with('/')));
            let d = d.ok_or_else(|| Error::Invalid(format!("{reference}: unknown device")))?;
            (d.id.clone(), reference[d.id.len()..].trim_start_matches('/').to_string())
        };
        let writes = self.devices.borrow().iter().find(|d| d.id == id).map(|d| d.command(&part, action, params)).transpose()?.unwrap_or_default();
        for (service, mut state) in writes {
            let kind = self.devices.borrow().iter().find(|d| d.id == id).map(|d| d.services[service]["@type"].clone()).unwrap_or_default();
            state["@type"] = kind;
            // The identifiers have colons and signs of their own.
            let path = id.replace('%', "%25").replace('#', "%23").replace(' ', "%20");
            self.call("PUT", &format!("/smarthome/devices/{path}/services/{service}/state"), Some(&state))?;
            if let Some(known) = self.devices.borrow_mut().iter_mut().find(|d| d.id == id).and_then(|d| d.services.get_mut(service)).and_then(Value::as_object_mut) {
                known.extend(state.as_object().cloned().unwrap_or_default());
            }
        }
        host::changed();
        Ok(())
    }

    fn rooms(&self) -> Result<Vec<HardwareRoom>> {
        if self.devices.borrow().is_empty() {
            self.list()?;
        }
        let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for d in self.devices.borrow().iter() {
            if let Some(room) = &d.room {
                out.entry(room.clone()).or_default().extend(d.parts(0).iter().map(|p| Self::reference(&d.id, p.part)));
            }
        }
        Ok(out.into_iter().filter(|(_, r)| !r.is_empty()).map(|(name, references)| HardwareRoom { name, references }).collect())
    }

    fn scenes(&self) -> Result<Vec<Scene>> {
        let v = self.get("/scenarios")?;
        Ok(v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|s| Some(Scene { id: s["id"].as_str()?.into(), name: s["name"].as_str()?.into(), room: None, references: vec![] }))
            .collect())
    }

    fn activate_scene(&self, id: &str) -> Result<()> {
        if !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
            return Err(Error::Invalid(format!("{id}: unknown scene")));
        }
        self.call("POST", &format!("/smarthome/scenarios/{id}/triggers"), None).map(|_| ())
    }

    fn close(&self) {
        self.forget();
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let info = information(host_).ok()?;
        let mac = mac(&info);
        Some(Found {
            model: "Bosch Smart Home Controller".into(),
            note: Some("maintenez son bouton jusqu'à ce que son voyant clignote pour l'ajouter".into()),
            device_id: mac.as_ref().map(|m| format!("bosch-shc-{m}")),
            mac,
            ..Found::default()
        })
    }
}

module!(Bosch);
