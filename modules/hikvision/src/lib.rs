//! Hikvision cameras and recorders, through ISAPI on the local network, with the Digest
//! authentication of an account of the camera (one that may only look is enough).
//!
//!   GET /ISAPI/System/deviceInfo                      its model, its name, its serial number
//!   GET /ISAPI/System/Video/inputs/channels           its own cameras
//!   GET /ISAPI/ContentMgmt/InputProxy/channels        the IP cameras of a recorder
//!   GET /ISAPI/ContentMgmt/InputProxy/channels/status which of them answer
//!   GET /ISAPI/Streaming/channels/<n>01/picture       a JPEG of now (`StreamingProxy` on some recorders)
//!   GET /ISAPI/Streaming/channels/<n>01               the codec of a stream
//!   GET /ISAPI/Event/notification/alertStream         the events, as they happen
//!   rtsp://<host>:554/Streaming/Channels/<n>01        the live video (<n>02: the sub-stream)
//!
//! The events come on a TCP connection the host keeps (`alerts`). A camera locks an account after a
//! few wrong passwords: once refused, it is left alone for half an hour.

pub mod alerts;
pub mod digest;

use alerts::{alert, blocks, text, Stream};
use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Picture, Result, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

const TIMEOUT_MS: u32 = 10_000;
/// A camera repeats a heartbeat every few seconds: silent for this long, the stream is dead.
const SILENT_S: i64 = 60;
/// An event a camera does not say is over ends this long after it was last told.
const EVENT_S: i64 = 10;
/// How long an account that was refused is left alone.
const REFUSED_S: i64 = 1_800;
/// A stream that could not be opened (or was refused) is tried again after this.
const RETRY_S: i64 = 60;
const ALERTS: &str = "/ISAPI/Event/notification/alertStream";

#[derive(Debug, Clone, PartialEq)]
struct Channel {
    id: i64,
    name: String,
}

/// What a channel sees: the event under way and when it was last told.
#[derive(Debug, Clone, Default)]
struct Seen {
    active: HashMap<&'static str, i64>,
    last: Option<(&'static str, i64)>,
}

pub struct Hikvision {
    /// "http://…" or "https://…", without an end slash.
    bases: Vec<String>,
    base: RefCell<Option<String>>,
    user: String,
    password: String,
    channels: RefCell<Vec<Channel>>,
    recorder: Cell<bool>,
    stream: RefCell<Option<(u32, Stream)>>,
    heard_at: Cell<i64>,
    tried_at: Cell<i64>,
    refused_at: Cell<Option<i64>>,
    seen: RefCell<HashMap<i64, Seen>>,
}

fn refused() -> Error {
    Error::Invalid("Hikvision : la caméra refuse l'utilisateur ou le mot de passe (après plusieurs essais, elle bloque le compte une demi-heure)".into())
}

/// The host of a base, without its scheme nor its port, and "host:port".
fn authority(base: &str) -> (&str, String) {
    let (scheme, rest) = base.split_once("://").unwrap_or(("http", base));
    let port = if scheme == "https" { 443 } else { 80 };
    match rest.rsplit_once(':').filter(|(h, p)| !h.contains(':') && !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())) {
        Some((h, _)) => (h, rest.to_string()),
        None => (rest, format!("{rest}:{port}")),
    }
}

impl Hikvision {
    /// A `GET` with the authentication the camera asks for.
    fn get_at(&self, base: &str, path: &str) -> Result<host::Answer> {
        if self.refused_at.get().is_some_and(|at| host::now() - at < REFUSED_S) {
            return Err(refused());
        }
        let url = format!("{base}{path}");
        let first = host::request_insecure("GET", &url, &[], None, TIMEOUT_MS)?;
        if first.status != 401 {
            return Ok(first);
        }
        let challenge = digest::challenge(&first).ok_or_else(|| Error::Unsupported("Hikvision : activez l'authentification Digest de la caméra".into()))?;
        let authorization = digest::authorization(&self.user, &self.password, path, &challenge, &digest::cnonce());
        let answer = host::request_insecure("GET", &url, &[("Authorization", &authorization)], None, TIMEOUT_MS)?;
        if answer.status == 401 {
            self.refused_at.set(Some(host::now()));
            return Err(refused());
        }
        Ok(answer)
    }

    /// The same at the address that answered first: HTTP, else HTTPS.
    fn get(&self, path: &str) -> Result<host::Answer> {
        if let Some(base) = self.base.borrow().clone() {
            return self.get_at(&base, path);
        }
        let mut last = Error::Unreachable("Hikvision : pas d'adresse".into());
        for base in &self.bases {
            match self.get_at(base, path) {
                Ok(a) => {
                    *self.base.borrow_mut() = Some(base.clone());
                    return Ok(a);
                }
                Err(Error::Unreachable(m)) => last = Error::Unreachable(m),
                Err(e) => return Err(e),
            }
        }
        Err(last)
    }

    fn xml(&self, path: &str) -> Result<String> {
        let a = self.get(path)?;
        match a.status {
            200 => Ok(String::from_utf8_lossy(&a.body).into_owned()),
            // Also what a recorder answers for a page it does not have, to its administrator too.
            403 if text(&String::from_utf8_lossy(&a.body), "subStatusCode").is_some_and(|s| s.eq_ignore_ascii_case("notSupport")) => {
                Err(Error::Unsupported(format!("Hikvision: {path} is not supported")))
            }
            403 => Err(Error::Invalid("Hikvision : ce compte n'a pas le droit de lire les paramètres de la caméra. Donnez-lui ce droit dans les réglages de la caméra (Utilisateurs), ou utilisez son compte administrateur.".into())),
            s => Err(Error::Unsupported(format!("Hikvision: HTTP {s} for {path}"))),
        }
    }

    fn load(&self) -> Result<String> {
        let info = self.xml("/ISAPI/System/deviceInfo")?;
        let kind = text(&info, "deviceType").unwrap_or_default().to_uppercase();
        let recorder = ["NVR", "DVR", "HYBIRD", "HYBRID"].iter().any(|k| kind.contains(k)) || text(&info, "model").is_some_and(|m| m.starts_with("DS-7") || m.starts_with("DS-9"));
        self.recorder.set(recorder);
        let mut channels: Vec<Channel> = vec![];
        let lists: &[(&str, &str)] = &[("/ISAPI/System/Video/inputs/channels", "VideoInputChannel"), ("/ISAPI/ContentMgmt/InputProxy/channels", "InputProxyChannel")];
        for (path, tag) in &lists[..if recorder { 2 } else { 1 }] {
            // A recorder may have only one of the two lists.
            let xml = match self.xml(path) {
                Ok(x) => x,
                Err(Error::Unsupported(_)) => continue,
                Err(e) => return Err(e),
            };
            for c in blocks(&xml, tag) {
                let Some(id) = text(c, "id").and_then(|i| i.parse().ok()) else { continue };
                if channels.iter().any(|k| k.id == id) {
                    continue;
                }
                channels.push(Channel { id, name: text(c, "name").unwrap_or_else(|| format!("Caméra {id}")) });
            }
        }
        if !recorder && channels.len() <= 1 {
            // A camera alone: the name it was given, rather than « Camera 01 ».
            let id = channels.first().map_or(1, |c| c.id);
            let name = text(&info, "deviceName").or_else(|| channels.first().map(|c| c.name.clone())).unwrap_or_else(|| "Hikvision".into());
            channels = vec![Channel { id, name }];
        }
        *self.channels.borrow_mut() = channels;
        Ok(info)
    }

    /// The channels known, asked once.
    fn known(&self) -> Result<Vec<Channel>> {
        if self.channels.borrow().is_empty() {
            self.load()?;
        }
        Ok(self.channels.borrow().clone())
    }

    fn close_stream(&self) {
        if let Some((s, _)) = self.stream.borrow_mut().take() {
            host::unsubscribe(s);
        }
    }

    fn streaming(&self) -> bool {
        self.stream.borrow().is_some() && host::now() - self.heard_at.get() < SILENT_S
    }

    /// The stream of events, opened again when it went silent.
    fn listen(&self) {
        let now = host::now();
        if self.streaming() || now - self.tried_at.get() < RETRY_S {
            return;
        }
        self.tried_at.set(now);
        self.close_stream();
        match self.open_stream() {
            Ok(s) => {
                *self.stream.borrow_mut() = Some((s, Stream::default()));
                self.heard_at.set(now);
            }
            Err(e) => host::log("info", &format!("Hikvision events not heard ({e:?}): motion is not followed")),
        }
    }

    fn open_stream(&self) -> Result<u32> {
        let base = self.base.borrow().clone().ok_or_else(|| Error::Unreachable("no address yet".into()))?;
        // Refused without a password: its challenge, for the connection kept.
        let first = host::request_insecure("GET", &format!("{base}{ALERTS}"), &[], None, TIMEOUT_MS)?;
        let challenge = digest::challenge(&first).ok_or_else(|| Error::Unsupported(format!("HTTP {} without a challenge", first.status)))?;
        let authorization = digest::authorization(&self.user, &self.password, ALERTS, &challenge, &digest::cnonce());
        let (_, address) = authority(&base);
        let scheme = if base.starts_with("https") { "tls" } else { "tcp" };
        let s = host::subscribe(&format!("{scheme}://{address}"))?;
        let ask = format!("GET {ALERTS} HTTP/1.1\r\nHost: {address}\r\nAuthorization: {authorization}\r\nAccept: */*\r\nConnection: keep-alive\r\n\r\n");
        host::send(s, ask.as_bytes()).inspect_err(|_| host::unsubscribe(s))?;
        Ok(s)
    }

    fn heard(&self, xml: &str) {
        let Some(a) = alert(xml) else { return };
        let channels = self.channels.borrow();
        let channel = match (a.channel, channels.as_slice()) {
            // A camera alone: its events are its own, whatever number it gives.
            (_, [only]) => only.id,
            (Some(id), many) if many.iter().any(|c| c.id == id) => id,
            _ => return,
        };
        let now = host::now();
        let mut all = self.seen.borrow_mut();
        let seen = all.entry(channel).or_default();
        let changed = if a.active {
            let new = seen.active.insert(a.event, now).is_none();
            // A person says more than the motion told along with it.
            let quieter = a.event == "motion" && seen.active.len() > 1;
            if new && !quieter {
                seen.last = Some((a.event, now));
            }
            new
        } else {
            seen.active.remove(a.event).is_some()
        };
        if changed {
            host::changed();
        }
    }

    /// The channels of a recorder that do not answer.
    fn offline(&self) -> Vec<i64> {
        if !self.recorder.get() {
            return vec![];
        }
        let Ok(xml) = self.xml("/ISAPI/ContentMgmt/InputProxy/channels/status") else { return vec![] };
        blocks(&xml, "InputProxyChannelStatus").into_iter().filter(|c| text(c, "online").as_deref() == Some("false")).filter_map(|c| text(c, "id")?.parse().ok()).collect()
    }

    fn channel(&self, reference: &str) -> Result<i64> {
        self.known()?.iter().map(|c| c.id).find(|id| id.to_string() == reference).ok_or_else(|| Error::Invalid(format!("{reference}: unknown camera")))
    }

    fn h265(&self, stream: &str) -> bool {
        self.xml(&format!("/ISAPI/Streaming/channels/{stream}")).ok().and_then(|x| text(&x, "videoCodecType")).is_some_and(|c| c.to_uppercase().contains("265"))
    }
}

impl Driver for Hikvision {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let address = config["host"].as_str().map(|h| h.trim().trim_end_matches('/')).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("l'adresse est requise".into()))?;
        let password = secret.and_then(|s| s["password"].as_str().map(str::to_string)).filter(|p| !p.is_empty());
        let password = password.ok_or_else(|| Error::Invalid("Hikvision : le mot de passe de la caméra est requis".into()))?;
        let bases = if address.starts_with("http://") || address.starts_with("https://") {
            vec![address.to_string()]
        } else {
            vec![format!("http://{address}"), format!("https://{address}")]
        };
        Ok(Hikvision {
            bases,
            base: RefCell::default(),
            user: config["username"].as_str().map(str::trim).filter(|u| !u.is_empty()).unwrap_or("admin").to_string(),
            password,
            channels: RefCell::default(),
            recorder: Cell::new(false),
            stream: RefCell::default(),
            heard_at: Cell::new(0),
            tried_at: Cell::new(0),
            refused_at: Cell::new(None),
            seen: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.load()?;
        Ok(Described {
            model: format!("Hikvision {}", text(&info, "model").unwrap_or_default()).trim().to_string(),
            firmware: text(&info, "firmwareVersion"),
            identity: text(&info, "serialNumber").map(|s| format!("hikvision-{s}")),
            devices: self.channels.borrow().iter().map(|c| device(c.id.to_string(), "camera", &["camera@1"], c.name.clone())).collect(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let channels = self.known()?;
        self.listen();
        let offline = if self.recorder.get() || !self.streaming() {
            // Without its events, the camera is asked whether it is there.
            self.xml("/ISAPI/System/deviceInfo")?;
            self.offline()
        } else {
            vec![]
        };
        let now = host::now();
        let mut all = self.seen.borrow_mut();
        Ok(channels
            .iter()
            .map(|c| {
                let seen = all.entry(c.id).or_default();
                seen.active.retain(|_, at| now - *at < EVENT_S);
                let online = !offline.contains(&c.id);
                let mut s = State::new();
                s.insert("online".into(), json!(online));
                s.insert("motion".into(), json!(!seen.active.is_empty()));
                s.insert("live".into(), json!(online));
                // The picture is that of now: a new one every minute.
                s.insert("image_at".into(), json!(now - now % 60));
                if let Some((event, at)) = seen.last {
                    s.insert("last_event".into(), json!(event));
                    s.insert("last_event_at".into(), json!(at));
                }
                (c.id.to_string(), s)
            })
            .collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let fed = match self.stream.borrow_mut().as_mut() {
            Some((s, stream)) if *s == subscription => stream.feed(data),
            _ => return Ok(()),
        };
        match fed {
            Ok(documents) => {
                self.heard_at.set(host::now());
                documents.iter().for_each(|d| self.heard(d));
            }
            Err(status) => {
                if status == 401 {
                    self.refused_at.set(Some(host::now()));
                }
                host::log("info", &format!("Hikvision events: the camera ended them (HTTP {status})"));
                self.close_stream();
            }
        }
        Ok(())
    }

    fn picture(&self, reference: &str) -> Result<Picture> {
        let id = self.channel(reference)?;
        let mut a = self.get(&format!("/ISAPI/Streaming/channels/{id}01/picture"))?;
        if a.status != 200 && self.recorder.get() {
            a = self.get(&format!("/ISAPI/ContentMgmt/StreamingProxy/channels/{id}01/picture"))?;
        }
        if a.status == 200 && a.body.starts_with(b"\xff\xd8") {
            return Ok(Picture { data: a.body, media_type: "image/jpeg".into() });
        }
        Err(Error::Unreachable(format!("Hikvision: no picture (HTTP {})", a.status)))
    }

    /// The main stream; its sub-stream when the main one is in H.265, which many browsers do not
    /// play, and the sub-stream is not.
    fn live_stream(config: Value, secret: Option<Value>, reference: &str) -> Result<Value> {
        let source = Hikvision::open(config, secret)?;
        let id = source.channel(reference)?;
        let (main, sub) = (format!("{id}01"), format!("{id}02"));
        let stream = if source.h265(&main) && !source.h265(&sub) { sub } else { main };
        // Only an administrator may read the ports: 554 otherwise.
        let ports = source.xml("/ISAPI/Security/adminAccesses").unwrap_or_default();
        let port = blocks(&ports, "AdminAccessProtocol")
            .into_iter()
            .find(|p| text(p, "protocol").is_some_and(|n| n.eq_ignore_ascii_case("rtsp")))
            .and_then(|p| text(p, "portNo")?.parse::<u16>().ok())
            .unwrap_or(554);
        let base = source.base.borrow().clone().unwrap_or_default();
        Ok(json!({"url": format!("rtsp://{}:{port}/Streaming/Channels/{stream}", authority(&base).0), "username": source.user, "password": source.password}))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        // Said without a password: whether the device was given one yet.
        let a = host::request_insecure("GET", &format!("http://{host_}/SDK/activateStatus"), &[], None, 2_500).ok()?;
        (a.status == 200 && String::from_utf8_lossy(&a.body).contains("<ActivateStatus")).then(|| Found {
            model: "Hikvision".into(),
            note: Some("identifiant et mot de passe de la caméra".into()),
            ..Found::default()
        })
    }

    fn diagnostic(&self) -> Result<Value> {
        let info = self.load()?;
        Ok(json!({
            "model": text(&info, "model"),
            "type": text(&info, "deviceType"),
            "firmware": text(&info, "firmwareVersion"),
            "recorder": self.recorder.get(),
            "channels": self.channels.borrow().len(),
            "events_heard": self.streaming(),
        }))
    }
}

module!(Hikvision);

#[cfg(test)]
mod tests;
