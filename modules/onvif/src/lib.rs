//! ONVIF cameras of any brand (profiles S and T), on the local network, as Home Assistant drives
//! them: SOAP over HTTP.
//!
//!   device   GetSystemDateAndTime, GetCapabilities, GetDeviceInformation
//!   media    GetProfiles, GetStreamUri (RTSP), GetSnapshotUri
//!   ptz      GetPresets, GotoPreset: the positions kept in the camera
//!   events   CreatePullPointSubscription, then PullMessages again and again: the camera holds the
//!            question until something happens, on a connection of its own (`events`)
//!
//! A password is proved with the time of the camera, which is often wrong: its offset is measured
//! first. The addresses a camera gives are read for their port and path only, never for their
//! host: behind a router or after a move, many give an old one.

mod events;
mod soap;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Picture, Result, State, Value};
use events::{named, text, Reader};
use roxmltree::Document;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

const TIMEOUT_MS: u32 = 8_000;
/// Of each port tried.
const FIND_MS: u32 = 3_000;
/// Where the service is, for those that say no port: the standard, Tapo, Reolink, others.
const PORTS: [u16; 5] = [80, 2020, 8000, 8080, 8899];
/// How long the camera holds a question.
const HOLD_S: i64 = 30;
/// Past this, the connection is dead.
const SILENT_S: i64 = HOLD_S + 20;
/// A subscription lasts 10 minutes, and is renewed before.
const LEASE: &str = "PT10M";
const RENEW_S: i64 = 8 * 60;
const RETRY_S: i64 = 60;
/// A moment (a line crossed) shows as motion this long.
const MOMENT_S: i64 = 10;
/// A camera that never said an event was over is not believed longer.
const STALE_S: i64 = 300;
/// A refused account is left alone this long: many cameras lock it.
const REFUSED_S: i64 = 1_800;

const DEVICE: &str = "http://www.onvif.org/ver10/device/wsdl";
const MEDIA: &str = "http://www.onvif.org/ver10/media/wsdl";
const PTZ: &str = "http://www.onvif.org/ver20/ptz/wsdl";
const EVENTS: &str = "http://www.onvif.org/ver10/events/wsdl";
const PULL: &str = "http://www.onvif.org/ver10/events/wsdl/PullPointSubscription/PullMessagesRequest";
const SYNC: &str = "http://www.onvif.org/ver10/events/wsdl/PullPointSubscription/SetSynchronizationPointRequest";
const RENEW: &str = "http://docs.oasis-open.org/wsn/bw-2/SubscriptionManager/RenewRequest";
const LEAVE: &str = "http://docs.oasis-open.org/wsn/bw-2/SubscriptionManager/UnsubscribeRequest";
const WSN: &str = "http://docs.oasis-open.org/wsn/b-2";

#[derive(Debug, Clone, PartialEq)]
struct Camera {
    /// The token of its video source: its reference.
    source: String,
    /// The names its events may give for it.
    aliases: Vec<String>,
    name: String,
    /// The profile looked at.
    profile: String,
    width: i64,
    h264: bool,
    presets: Vec<(String, String)>,
}

#[derive(Debug, Clone, Default)]
struct Unit {
    maker: String,
    model: String,
    firmware: Option<String>,
    serial: Option<String>,
    cameras: Vec<Camera>,
    doorbell: bool,
}

#[derive(Debug, Clone, Default)]
struct Seen {
    active: HashMap<&'static str, (i64, bool)>,
    last: Option<(&'static str, i64)>,
}

/// The events followed: their subscription, and the connection a question waits on.
struct Pull {
    at: String,
    renewed_at: i64,
    link: Option<(u32, Reader)>,
    asked_at: i64,
}

pub struct Onvif {
    host: String,
    port: Option<u16>,
    account: Option<(String, String)>,
    /// "http://host:port"
    base: RefCell<Option<String>>,
    /// The path of each service, from its namespace.
    services: RefCell<HashMap<&'static str, String>>,
    offset: Cell<i64>,
    unit: RefCell<Option<Unit>>,
    pull: RefCell<Option<Pull>>,
    tried_at: Cell<i64>,
    refused_at: Cell<Option<i64>>,
    /// The account was taken once: a refusal then is about a right it lacks.
    accepted: Cell<bool>,
    seen: RefCell<HashMap<String, Seen>>,
    /// The position asked last, of each camera.
    position: RefCell<HashMap<String, String>>,
}

fn refused() -> Error {
    Error::Invalid("ONVIF : la caméra refuse l'utilisateur ou le mot de passe (certaines demandent un compte ONVIF à part, à créer dans leurs réglages)".into())
}

/// The port and the path of an address the camera gave.
fn port_and_path(url: &str) -> Option<(Option<u16>, String)> {
    let rest = url.trim().split_once("://")?.1;
    let (authority, path) = rest.find('/').map_or((rest, "/"), |i| rest.split_at(i));
    let authority = authority.rsplit('@').next()?;
    Some((authority.rsplit_once(':').and_then(|(_, p)| p.parse().ok()), path.to_string()))
}

fn parse(xml: &str) -> Result<Document<'_>> {
    Document::parse(xml.trim_start()).map_err(|e| Error::Unreachable(format!("ONVIF: unreadable answer ({e})")))
}

impl Onvif {
    /// An address the camera gave, on the host it is reached at.
    fn here(&self, url: &str, scheme: &str, default: u16) -> Result<String> {
        let (port, path) = port_and_path(url).ok_or_else(|| Error::Unreachable(format!("ONVIF: {url} is not an address")))?;
        Ok(format!("{scheme}://{}:{}{path}", self.host, port.unwrap_or(default)))
    }

    fn account(&self) -> Option<(&str, &str)> {
        self.account.as_ref().map(|(u, p)| (u.as_str(), p.as_str()))
    }

    /// One question to a service; what it answers.
    fn ask(&self, url: &str, body: &str, signed: bool, addressed: Option<&str>) -> Result<String> {
        if signed && self.refused_at.get().is_some_and(|at| host::now() - at < REFUSED_S) {
            return Err(refused());
        }
        let account = self.account().filter(|_| signed);
        let envelope = soap::envelope(body, account, host::now() + self.offset.get(), addressed.map(|a| (url, a)));
        let kind = addressed.map_or("application/soap+xml; charset=utf-8".to_string(), |a| format!("application/soap+xml; charset=utf-8; action=\"{a}\""));
        let within = if signed { TIMEOUT_MS } else { FIND_MS };
        let mut a = host::request("POST", url, &[("Content-Type", &kind)], Some(envelope.as_bytes()), within)?;
        if a.status == 401 {
            let path = port_and_path(url).map(|(_, p)| p).unwrap_or_default();
            if let Some(auth) = account.and_then(|(u, p)| soap::authorization(&a, "POST", &path, u, p)) {
                a = host::request("POST", url, &[("Content-Type", &kind), ("Authorization", &auth)], Some(envelope.as_bytes()), TIMEOUT_MS)?;
            }
        }
        let xml = String::from_utf8_lossy(&a.body).into_owned();
        if a.status == 200 {
            return Ok(xml);
        }
        let no = a.status == 401 || xml.contains("NotAuthorized") || xml.contains("FailedAuthentication");
        let of_device = self.services.borrow().get(DEVICE).is_none_or(|d| d == url);
        if no && signed && (of_device || !self.accepted.get()) {
            self.refused_at.set(Some(host::now()));
            return Err(refused());
        }
        if a.status == 404 {
            return Err(Error::Unreachable(format!("ONVIF: nothing at {url}")));
        }
        let why = parse(&xml).ok().and_then(|d| text(d.root(), "Text").or_else(|| text(d.root(), "faultstring"))).unwrap_or_default();
        Err(Error::Unsupported(format!("ONVIF: refused (HTTP {}) {why}", a.status)))
    }

    fn call(&self, service: &'static str, body: &str) -> Result<String> {
        self.base()?;
        let path = self.services.borrow().get(service).cloned().ok_or_else(|| Error::Unsupported("ONVIF: the camera does not have this service".into()))?;
        self.ask(&path, body, true, None)
    }

    /// Finds the service, the offset of the clock of the camera, and its other services.
    fn base(&self) -> Result<String> {
        if let Some(b) = self.base.borrow().clone() {
            return Ok(b);
        }
        let ports: Vec<u16> = self.port.map_or(PORTS.to_vec(), |p| vec![p]);
        let mut last = Error::Unreachable("ONVIF: no address".into());
        let left_alone = self.refused_at.get().is_some_and(|at| host::now() - at < REFUSED_S);
        let mut denied = None;
        for port in ports {
            let base = format!("http://{}:{port}", self.host);
            let service = format!("{base}/onvif/device_service");
            let speaks = match self.ask(&service, &format!(r#"<GetSystemDateAndTime xmlns="{DEVICE}"/>"#), false, None) {
                Ok(xml) if xml.contains("GetSystemDateAndTimeResponse") => {
                    self.offset.set(clock(&xml).map_or(0, |t| t - host::now()));
                    true
                }
                // Some want the account even for the time: it is ONVIF that answers all the same.
                Err(Error::Unsupported(_)) => false,
                Ok(_) => {
                    last = Error::Unsupported(format!("{base}: not an ONVIF camera"));
                    continue;
                }
                Err(e) => {
                    last = e;
                    continue;
                }
            };
            let xml = match self.ask(&service, &format!(r#"<GetCapabilities xmlns="{DEVICE}"><Category>All</Category></GetCapabilities>"#), true, None) {
                Ok(xml) => xml,
                Err(e @ Error::Invalid(_)) if speaks || left_alone => return Err(e),
                // Perhaps its web pages, behind a password of their own: another port may be ONVIF.
                Err(e @ Error::Invalid(_)) => {
                    self.refused_at.set(None);
                    denied = Some(e);
                    continue;
                }
                // The web pages of the camera, not its ONVIF service.
                Err(e) => {
                    last = e;
                    continue;
                }
            };
            let doc = parse(&xml)?;
            let mut services = HashMap::from([(DEVICE, service)]);
            for (tag, name) in [("Media", MEDIA), ("PTZ", PTZ), ("Events", EVENTS)] {
                if let Some(at) = named(doc.root(), tag).and_then(|n| text(n, "XAddr")) {
                    services.insert(name, self.here(&at, "http", port)?);
                }
            }
            *self.services.borrow_mut() = services;
            *self.base.borrow_mut() = Some(base.clone());
            return Ok(base);
        }
        if let Some(e) = denied {
            self.refused_at.set(Some(host::now()));
            return Err(e);
        }
        Err(last)
    }

    fn load(&self) -> Result<Unit> {
        let xml = self.call(DEVICE, &format!(r#"<GetDeviceInformation xmlns="{DEVICE}"/>"#))?;
        self.accepted.set(true);
        let info = parse(&xml)?;
        let get = |k: &str| text(info.root(), k);
        let profiles = self.call(MEDIA, &format!(r#"<GetProfiles xmlns="{MEDIA}"/>"#))?;
        let mut unit = Unit {
            maker: get("Manufacturer").unwrap_or_default(),
            model: get("Model").unwrap_or_default(),
            firmware: get("FirmwareVersion"),
            serial: get("SerialNumber"),
            cameras: cameras(&profiles)?,
            doorbell: self.call(EVENTS, &format!(r#"<GetEventProperties xmlns="{EVENTS}"/>"#)).is_ok_and(|x| events::rings(&x)),
        };
        let count = unit.cameras.len();
        for (i, c) in unit.cameras.iter_mut().enumerate() {
            c.name = if count == 1 { unit.model.clone() } else { format!("{} {}", unit.model, i + 1) }.trim().to_string();
            if c.name.is_empty() {
                c.name = "Caméra".into();
            }
            if let Ok(xml) = self.call(PTZ, &format!(r#"<GetPresets xmlns="{PTZ}"><ProfileToken>{}</ProfileToken></GetPresets>"#, soap::escape(&c.profile))) {
                c.presets = presets(&xml);
            }
        }
        if unit.cameras.is_empty() {
            return Err(Error::Unsupported("ONVIF: the camera gives no video".into()));
        }
        *self.unit.borrow_mut() = Some(unit.clone());
        Ok(unit)
    }

    fn unit(&self) -> Result<Unit> {
        if let Some(u) = self.unit.borrow().clone() {
            return Ok(u);
        }
        self.load()
    }

    fn camera(&self, reference: &str) -> Result<Camera> {
        self.unit()?.cameras.into_iter().find(|c| c.source == reference).ok_or_else(|| Error::Invalid(format!("{reference}: unknown camera")))
    }

    // --- Events ---

    fn drop_link(&self) {
        if let Some((s, _)) = self.pull.borrow_mut().as_mut().and_then(|p| p.link.take()) {
            host::unsubscribe(s);
        }
    }

    fn following(&self) -> bool {
        self.pull.borrow().is_some()
    }

    /// Follows the events: subscribes, renews, and asks again when nothing waits any more.
    fn listen(&self) {
        let now = host::now();
        let due = self.pull.borrow().as_ref().map(|p| (p.at.clone(), now - p.renewed_at >= RENEW_S, p.link.is_none() || now - p.asked_at > SILENT_S));
        let Some((at, renew, idle)) = due else {
            if now - self.tried_at.get() >= RETRY_S {
                self.tried_at.set(now);
                if let Err(e) = self.subscribe() {
                    host::log("info", &format!("ONVIF events not followed ({e:?})"));
                    if !matches!(e, Error::Unreachable(_)) {
                        // It has none, or not for this user: asked again rarely.
                        self.tried_at.set(now + REFUSED_S);
                    }
                }
            }
            return;
        };
        if renew {
            let asked = self.ask(&at, &format!(r#"<Renew xmlns="{WSN}"><TerminationTime>{LEASE}</TerminationTime></Renew>"#), true, Some(RENEW));
            if asked.is_err() {
                // Several cameras cannot renew: a new one takes its place.
                self.leave();
                if let Err(e) = self.subscribe() {
                    host::log("info", &format!("ONVIF events lost ({e:?})"));
                }
                return;
            }
            if let Some(p) = self.pull.borrow_mut().as_mut() {
                p.renewed_at = now;
            }
        }
        if idle {
            self.drop_link();
            self.question();
        }
    }

    fn subscribe(&self) -> Result<()> {
        let xml =
            self.call(EVENTS, &format!(r#"<CreatePullPointSubscription xmlns="{EVENTS}"><InitialTerminationTime>{LEASE}</InitialTerminationTime></CreatePullPointSubscription>"#))?;
        let doc = parse(&xml)?;
        let given = named(doc.root(), "SubscriptionReference").and_then(|n| text(n, "Address")).ok_or_else(|| Error::Unsupported("no subscription".into()))?;
        let port = self.base()?.rsplit_once(':').and_then(|(_, p)| p.parse().ok()).unwrap_or(80);
        let at = self.here(&given, "http", port)?;
        // The state of everything, told at once by those that know how.
        let _ = self.ask(&at, &format!(r#"<SetSynchronizationPoint xmlns="{EVENTS}"/>"#), true, Some(SYNC));
        *self.pull.borrow_mut() = Some(Pull { at, renewed_at: host::now(), link: None, asked_at: 0 });
        self.question();
        Ok(())
    }

    /// Asks what happens next, on the connection kept (a new one when it ended).
    fn question(&self) {
        if self.refused_at.get().is_some_and(|at| host::now() - at < REFUSED_S) {
            return;
        }
        let mut pull = self.pull.borrow_mut();
        let Some(p) = pull.as_mut() else { return };
        let body = format!(r#"<PullMessages xmlns="{EVENTS}"><Timeout>PT{HOLD_S}S</Timeout><MessageLimit>100</MessageLimit></PullMessages>"#);
        let envelope = soap::envelope(&body, self.account(), host::now() + self.offset.get(), Some((&p.at, PULL)));
        let Some((port, path)) = port_and_path(&p.at) else { return };
        let authority = format!("{}:{}", self.host, port.unwrap_or(80));
        let ask = format!(
            "POST {path} HTTP/1.1\r\nHost: {authority}\r\nContent-Type: application/soap+xml; charset=utf-8; action=\"{PULL}\"\r\nContent-Length: {}\r\nConnection: keep-alive\r\n\r\n{envelope}",
            envelope.len()
        );
        p.asked_at = host::now();
        if let Some((s, _)) = &p.link {
            if host::send(*s, ask.as_bytes()).is_ok() {
                return;
            }
            host::unsubscribe(*s);
            p.link = None;
        }
        let opened = host::subscribe(&format!("tcp://{authority}")).and_then(|s| host::send(s, ask.as_bytes()).map(|()| s).inspect_err(|_| host::unsubscribe(s)));
        match opened {
            Ok(s) => p.link = Some((s, Reader::default())),
            Err(e) => host::log("info", &format!("ONVIF events: no connection ({e:?})")),
        }
    }

    fn leave(&self) {
        self.drop_link();
        let at = self.pull.borrow_mut().take().map(|p| p.at);
        if let Some(at) = at {
            let _ = self.ask(&at, &format!(r#"<Unsubscribe xmlns="{WSN}"/>"#), true, Some(LEAVE));
        }
    }

    fn heard(&self, xml: &str) -> usize {
        let Ok(unit) = self.unit() else { return 0 };
        let all = events::told(xml);
        let now = host::now();
        let mut changed = false;
        for t in &all {
            let camera = match unit.cameras.as_slice() {
                // A camera alone: its events are its own, whatever name it gives.
                [only] => only,
                many => match many.iter().find(|c| t.sources.iter().any(|s| c.aliases.contains(s))) {
                    Some(c) => c,
                    None => continue,
                },
            };
            let mut seen = self.seen.borrow_mut();
            let seen = seen.entry(camera.source.clone()).or_default();
            if t.active {
                let new = seen.active.insert(t.event, (now, t.moment)).is_none();
                if new {
                    if t.event == "ring" && unit.doorbell {
                        host::pressed(&camera.source, 1, "single");
                    }
                    // A person says more than the motion told along with it.
                    if t.event != "motion" || seen.active.len() == 1 {
                        seen.last = Some((t.event, now));
                    }
                }
                changed |= new;
            } else {
                changed |= seen.active.remove(t.event).is_some();
            }
        }
        if changed {
            host::changed();
        }
        all.len()
    }

    fn fetch(&self, url: &str) -> Result<host::Answer> {
        let a = host::request("GET", url, &[], None, TIMEOUT_MS)?;
        if a.status != 401 {
            return Ok(a);
        }
        let path = port_and_path(url).map(|(_, p)| p).unwrap_or_default();
        let auth = self.account().and_then(|(u, p)| soap::authorization(&a, "GET", &path, u, p)).ok_or_else(refused)?;
        host::request("GET", url, &[("Authorization", &auth)], None, TIMEOUT_MS)
    }
}

/// The time of the camera, in Unix seconds.
fn clock(xml: &str) -> Option<i64> {
    let doc = parse(xml).ok()?;
    let utc = named(doc.root(), "UTCDateTime")?;
    let n = |k: &str| text(utc, k)?.parse::<i64>().ok();
    Some(soap::unix(n("Year")?, n("Month")?, n("Day")?, n("Hour")?, n("Minute")?, n("Second")?))
}

/// A camera for each video source, looked at through its best H.264 profile (H.265, which many
/// browsers do not play, when it has nothing else).
fn cameras(xml: &str) -> Result<Vec<Camera>> {
    let doc = parse(xml)?;
    let mut out: Vec<Camera> = vec![];
    for p in doc.descendants().filter(|n| n.tag_name().name() == "Profiles") {
        let Some(profile) = p.attribute("token") else { continue };
        let Some(encoder) = named(p, "VideoEncoderConfiguration") else { continue };
        let config = named(p, "VideoSourceConfiguration");
        let source = config.and_then(|c| text(c, "SourceToken")).unwrap_or_else(|| profile.to_string());
        let h264 = text(encoder, "Encoding").is_some_and(|e| e.eq_ignore_ascii_case("H264"));
        let width = text(encoder, "Width").and_then(|w| w.parse().ok()).unwrap_or(0);
        let alias = config.and_then(|c| c.attribute("token")).unwrap_or_default().to_string();
        let new = Camera { aliases: vec![source.clone(), alias.clone()], source, name: String::new(), profile: profile.to_string(), width, h264, presets: vec![] };
        match out.iter_mut().find(|c| c.source == new.source) {
            Some(c) => {
                c.aliases.push(alias);
                if (new.h264, new.width) > (c.h264, c.width) {
                    (c.profile, c.width, c.h264) = (new.profile, new.width, new.h264);
                }
            }
            None => out.push(new),
        }
    }
    Ok(out)
}

/// The positions kept in the camera: their token and their name, each name once.
fn presets(xml: &str) -> Vec<(String, String)> {
    let Ok(doc) = parse(xml) else { return vec![] };
    let mut out: Vec<(String, String)> = vec![];
    for p in doc.descendants().filter(|n| n.tag_name().name() == "Preset") {
        let Some(token) = p.attribute("token").filter(|t| !t.is_empty()) else { continue };
        let name = text(p, "Name").unwrap_or_else(|| format!("Position {token}"));
        let name = if out.iter().any(|(_, n)| *n == name) { format!("{name} ({token})") } else { name };
        out.push((token.to_string(), name));
    }
    out
}

impl Driver for Onvif {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let address = config["host"].as_str().map(str::trim).unwrap_or_default();
        let address = address.strip_prefix("http://").unwrap_or(address).split('/').next().unwrap_or_default();
        let (host_, port) = match address.split_once(':') {
            Some((h, p)) => (h, Some(p.parse::<u16>().map_err(|_| Error::Invalid("invalid port".into()))?)),
            None => (address, None),
        };
        if host_.is_empty() || !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
            return Err(Error::Invalid("invalid camera address".into()));
        }
        let password = secret.and_then(|s| s["password"].as_str().map(str::to_string)).unwrap_or_default();
        let user = config["username"].as_str().map(str::trim).filter(|u| !u.is_empty());
        Ok(Onvif {
            host: host_.to_string(),
            port,
            account: user.map(|u| (u.to_string(), password)),
            base: RefCell::default(),
            services: RefCell::default(),
            offset: Cell::new(0),
            unit: RefCell::default(),
            pull: RefCell::default(),
            tried_at: Cell::new(0),
            refused_at: Cell::new(None),
            accepted: Cell::new(false),
            seen: RefCell::default(),
            position: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let u = self.load()?;
        let mut devices = vec![];
        for c in &u.cameras {
            devices.push(if u.doorbell {
                device(c.source.clone(), "doorbell", &["camera@1", "button@1"], c.name.clone())
            } else {
                device(c.source.clone(), "camera", &["camera@1"], c.name.clone())
            });
            if !c.presets.is_empty() {
                devices.push(device(format!("{}/position", c.source), "other", &["generic.select@1"], format!("{} · position", c.name)));
            }
        }
        Ok(Described { model: format!("{} {}", u.maker, u.model).trim().to_string(), firmware: u.firmware, identity: u.serial.map(|s| format!("onvif-{s}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let u = self.unit()?;
        self.listen();
        // While a question waits, the camera is there; asked otherwise.
        if self.pull.borrow().as_ref().is_none_or(|p| p.link.is_none()) {
            let service = self.services.borrow().get(DEVICE).cloned().unwrap_or_default();
            match self.ask(&service, &format!(r#"<GetSystemDateAndTime xmlns="{DEVICE}"/>"#), false, None) {
                Err(e @ Error::Unreachable(_)) => return Err(e),
                Ok(xml) => {
                    if let Some(t) = clock(&xml) {
                        self.offset.set(t - host::now());
                    }
                }
                Err(_) => {}
            }
        }
        let now = host::now();
        let mut out = vec![];
        let mut all = self.seen.borrow_mut();
        for c in &u.cameras {
            let seen = all.entry(c.source.clone()).or_default();
            seen.active.retain(|_, (at, moment)| now - *at < if *moment { MOMENT_S } else { STALE_S });
            let mut s = State::new();
            s.insert("online".into(), json!(true));
            s.insert("motion".into(), json!(seen.active.keys().any(|e| *e != "ring")));
            s.insert("live".into(), json!(true));
            // The picture is that of now: a new one every minute.
            s.insert("image_at".into(), json!(now - now % 60));
            if let Some((event, at)) = seen.last {
                s.insert("last_event".into(), json!(event));
                s.insert("last_event_at".into(), json!(at));
            }
            if u.doorbell {
                s.insert("buttons".into(), json!(1));
            }
            out.push((c.source.clone(), s));
            if !c.presets.is_empty() {
                let mut s = State::new();
                s.insert("value".into(), json!(self.position.borrow().get(&c.source).cloned().unwrap_or_default()));
                s.insert("options".into(), json!(c.presets.iter().map(|(_, n)| n).collect::<Vec<_>>()));
                out.push((format!("{}/position", c.source), s));
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let source = reference.strip_suffix("/position").filter(|_| (trait_name, action) == ("generic.select", "set"));
        let source = source.ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
        let c = self.camera(source)?;
        let wanted = params.get("value").and_then(Value::as_str).unwrap_or_default();
        let (token, name) = c.presets.iter().find(|(_, n)| n == wanted).ok_or_else(|| Error::Invalid(format!("{wanted}: no such position")))?;
        self.call(
            PTZ,
            &format!(r#"<GotoPreset xmlns="{PTZ}"><ProfileToken>{}</ProfileToken><PresetToken>{}</PresetToken></GotoPreset>"#, soap::escape(&c.profile), soap::escape(token)),
        )?;
        self.position.borrow_mut().insert(c.source, name.clone());
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let (fed, asked_at) = match self.pull.borrow_mut().as_mut() {
            Some(Pull { link: Some((s, reader)), asked_at, .. }) if *s == subscription => (reader.feed(data), *asked_at),
            _ => return Ok(()),
        };
        let reply = match fed {
            Ok(None) => return Ok(()),
            Ok(Some(r)) => r,
            Err(()) => {
                self.drop_link();
                return Ok(());
            }
        };
        if reply.closes {
            self.drop_link();
        }
        if reply.status != 200 {
            // The subscription ended (restart, time): asked for anew at a next reading. A camera that
            // only takes the Digest of HTTP (401) would refuse each one: rarely.
            host::log("info", &format!("ONVIF events: HTTP {}", reply.status));
            self.leave();
            self.tried_at.set(host::now() + if reply.status == 401 { REFUSED_S } else { 0 });
            return Ok(());
        }
        let told = self.heard(&reply.body);
        // One that answers at once with nothing would be asked without end: at the next reading.
        if told > 0 || host::now() - asked_at > 1 {
            self.question();
        } else {
            self.drop_link();
        }
        Ok(())
    }

    fn picture(&self, reference: &str) -> Result<Picture> {
        let c = self.camera(reference)?;
        let xml = self.call(MEDIA, &format!(r#"<GetSnapshotUri xmlns="{MEDIA}"><ProfileToken>{}</ProfileToken></GetSnapshotUri>"#, soap::escape(&c.profile)))?;
        let uri = text(parse(&xml)?.root(), "Uri").ok_or_else(|| Error::Unsupported("ONVIF: the camera gives no picture".into()))?;
        let a = self.fetch(&self.here(&uri, "http", 80)?)?;
        if a.status == 200 && a.body.starts_with(b"\xff\xd8") {
            return Ok(Picture { data: a.body, media_type: "image/jpeg".into() });
        }
        Err(Error::Unreachable(format!("ONVIF: no picture (HTTP {})", a.status)))
    }

    fn live_stream(config: Value, secret: Option<Value>, reference: &str) -> Result<Value> {
        let me = Onvif::open(config, secret)?;
        let c = me.camera(reference)?;
        let xml = me.call(
            MEDIA,
            &format!(
                r#"<GetStreamUri xmlns="{MEDIA}"><StreamSetup><Stream xmlns="http://www.onvif.org/ver10/schema">RTP-Unicast</Stream><Transport xmlns="http://www.onvif.org/ver10/schema"><Protocol>RTSP</Protocol></Transport></StreamSetup><ProfileToken>{}</ProfileToken></GetStreamUri>"#,
                soap::escape(&c.profile)
            ),
        )?;
        let uri = text(parse(&xml)?.root(), "Uri").ok_or_else(|| Error::Unsupported("ONVIF: the camera gives no stream".into()))?;
        let mut v = json!({"url": me.here(&uri, "rtsp", 554)?});
        if let Some((u, p)) = me.account() {
            v["username"] = json!(u);
            v["password"] = json!(p);
        }
        Ok(v)
    }

    fn close(&self) {
        self.leave();
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let reply = announced?["udp"]["reply"].as_str()?;
        let bytes: Option<Vec<u8>> = (0..reply.len()).step_by(2).map(|i| u8::from_str_radix(reply.get(i..i + 2)?, 16).ok()).collect();
        let (service, title, scopes) = events::announced(&String::from_utf8_lossy(&bytes?), host_)?;
        // A module of its own says more of these.
        let scopes = scopes.as_str().unwrap_or_default().to_lowercase();
        if ["hikvision", "reolink", "ubiquiti", "unifi"].iter().any(|m| scopes.contains(m)) {
            return None;
        }
        let port = service.split_once(':').and_then(|(_, p)| p.parse().ok()).unwrap_or(80);
        Some(Found {
            model: if title.is_empty() { "ONVIF".into() } else { format!("{title} (ONVIF)") },
            note: Some("identifiant et mot de passe de la caméra".into()),
            port: Some(port),
            host: Some(format!("{host_}:{port}")),
            ..Found::default()
        })
    }

    fn diagnostic(&self) -> Result<Value> {
        let u = self.load()?;
        Ok(json!({
            "maker": u.maker, "model": u.model, "firmware": u.firmware, "cameras": u.cameras.len(), "doorbell": u.doorbell,
            "h264": u.cameras.iter().all(|c| c.h264), "clock_offset_s": self.offset.get(), "events_followed": self.following(),
        }))
    }
}

module!(Onvif);
