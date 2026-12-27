//! Dahua cameras, recorders and doorbells, and those they make for others (Imou, Amcrest, Lorex…),
//! through their CGI interface on the local network, with the Digest authentication of an account.
//!
//!   GET /cgi-bin/magicBox.cgi?action=getSystemInfo…       its model, its name, its serial number
//!   GET /cgi-bin/configManager.cgi?action=getConfig&name= ChannelTitle, RemoteDevice, Encode
//!   GET /cgi-bin/snapshot.cgi?channel=<n>                 a JPEG of now, channels from 1
//!   GET /cgi-bin/eventManager.cgi?action=attach           the events, as they happen, channels from 0
//!   GET /cgi-bin/coaxialControlIO.cgi                     the siren of a camera
//!   GET /cgi-bin/accessControl.cgi?action=openDoor        the door of a doorbell
//!   rtsp://<host>:554/cam/realmonitor?channel=<n>&subtype=0  the live video (1: the sub-stream)
//!
//! A camera locks an account after a few wrong passwords: once refused, it is left alone for half
//! an hour.

mod digest;
mod events;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Picture, Result, State, Value};
use events::{event, Event, Stream};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};

const TIMEOUT_MS: u32 = 10_000;
/// A heartbeat is asked every 5 seconds: silent for this long, the stream is dead.
const SILENT_S: i64 = 60;
/// Some firmwares keep the heartbeat and no longer tell anything: opened again this often.
const FRESH_S: i64 = 3_600;
const RETRY_S: i64 = 60;
/// What only says it happened, or never says it is over, ends after this.
const PULSE_S: i64 = 10;
const LONGEST_S: i64 = 300;
const REFUSED_S: i64 = 1_800;
const EVENTS: &str = "/cgi-bin/eventManager.cgi?action=attach&codes=[All]&heartbeat=5";
const REFUSED: &str = "Dahua: the camera refuses the user or the password (after several attempts, it locks the account for a while)";

#[derive(Clone, Copy, PartialEq, Default)]
enum Kind {
    #[default]
    Camera,
    Recorder,
    Doorbell,
}

#[derive(Clone)]
struct Channel {
    /// From 1, as in the pictures and the live video.
    number: i64,
    name: String,
}

#[derive(Default)]
struct Seen {
    /// Until when each thing is under way.
    active: HashMap<&'static str, i64>,
    last: Option<(&'static str, i64)>,
    rung: Option<i64>,
}

#[derive(Default)]
struct Known {
    kind: Kind,
    model: String,
    serial: Option<String>,
    channels: Vec<Channel>,
    siren: bool,
}

#[derive(Default)]
struct Listening {
    subscription: u32,
    stream: Stream,
    opened: i64,
    heard: i64,
}

pub struct Dahua {
    base: String,
    user: String,
    password: String,
    known: RefCell<Known>,
    listening: RefCell<Option<Listening>>,
    tried_at: Cell<i64>,
    refused_at: Cell<Option<i64>>,
    seen: RefCell<BTreeMap<i64, Seen>>,
}

/// `key=value` lines, the `table.` in front of the settings taken away.
fn lines(body: &str) -> HashMap<String, String> {
    body.lines().filter_map(|l| l.trim().split_once('=')).map(|(k, v)| (k.strip_prefix("table.").unwrap_or(k).to_string(), v.trim().to_string())).collect()
}

/// The channels of a recorder: the cameras added to it, else all those it names.
fn channels(remote: &HashMap<String, String>, titles: &HashMap<String, String>) -> Vec<Channel> {
    let number = |k: &str, before: &str, after: &str| k.strip_prefix(before)?.strip_suffix(after)?.parse::<i64>().ok();
    let title = |i: i64| titles.get(&format!("ChannelTitle[{i}].Name")).filter(|n| !n.is_empty()).cloned();
    let on = |k: &String| number(k, "RemoteDevice.uuid:System_CONFIG_NETCAMERA_INFO_", ".Enable").or_else(|| number(k, "RemoteDevice[", "].Enable"));
    let mut found: Vec<i64> = remote.iter().filter(|(_, v)| *v == "true").filter_map(|(k, _)| on(k)).collect();
    if found.is_empty() {
        found = titles.keys().filter_map(|k| number(k, "ChannelTitle[", "].Name")).collect();
    }
    found.sort_unstable();
    found.dedup();
    found.into_iter().take(64).map(|i| Channel { number: i + 1, name: title(i).unwrap_or_else(|| format!("Caméra {}", i + 1)) }).collect()
}

fn kind_of(class: &str, model: &str) -> Kind {
    let (class, model) = (class.to_uppercase(), model.to_uppercase());
    if class == "VTO" || model.contains("VTO") || ["DB6", "DB2X", "AD1", "AD4"].iter().any(|m| model.starts_with(m)) {
        Kind::Doorbell
    } else if ["NVR", "DVR", "XVR"].iter().any(|k| class.contains(k) || model.contains(k)) {
        Kind::Recorder
    } else {
        Kind::Camera
    }
}

impl Dahua {
    /// Whether the camera has refused the password not long ago.
    fn refused(&self, now: i64) -> bool {
        self.refused_at.get().is_some_and(|at| now - at < REFUSED_S)
    }

    fn get(&self, path: &str) -> Result<host::Answer> {
        if self.refused(host::now()) {
            return Err(Error::Invalid(REFUSED.into()));
        }
        let url = format!("{}{path}", self.base);
        let first = host::request_insecure("GET", &url, &[], None, TIMEOUT_MS)?;
        if first.status != 401 {
            return Ok(first);
        }
        let challenge = digest::challenge(&first).ok_or_else(|| Error::Unsupported("Dahua: turn on the Digest authentication of the camera".into()))?;
        let authorization = digest::authorization(&self.user, &self.password, path, &challenge, &digest::cnonce());
        let answer = host::request_insecure("GET", &url, &[("Authorization", &authorization)], None, TIMEOUT_MS)?;
        if answer.status == 401 {
            self.refused_at.set(Some(host::now()));
            return Err(Error::Invalid(REFUSED.into()));
        }
        Ok(answer)
    }

    fn text(&self, path: &str) -> Result<String> {
        let a = self.get(path)?;
        let body = String::from_utf8_lossy(&a.body).into_owned();
        match a.status {
            // A refusal hidden in a success.
            200 if body.trim_start().to_lowercase().starts_with("error") => Err(Error::Unsupported("Dahua: the camera refuses this".into())),
            200 => Ok(body),
            403 => Err(Error::Invalid("Dahua: this account may not do this, give it the right in the settings of the camera".into())),
            s => Err(Error::Unsupported(format!("Dahua: HTTP {s}"))),
        }
    }

    /// What a device may not have: empty then. A refused account, or no answer, is still an error.
    fn table(&self, path: &str) -> Result<HashMap<String, String>> {
        match self.text(path) {
            Ok(t) => Ok(lines(&t)),
            Err(Error::Unsupported(_)) => Ok(HashMap::new()),
            Err(e) => Err(e),
        }
    }

    fn setting(&self, name: &str) -> Result<HashMap<String, String>> {
        self.table(&format!("/cgi-bin/configManager.cgi?action=getConfig&name={name}"))
    }

    fn load(&self) -> Result<Option<String>> {
        let info = lines(&self.text("/cgi-bin/magicBox.cgi?action=getSystemInfo")?);
        let ask = |action: &str, key: &str| Ok::<_, Error>(self.table(&format!("/cgi-bin/magicBox.cgi?action={action}"))?.remove(key).filter(|v| !v.is_empty()));
        let mut model = info.get("deviceType").cloned().unwrap_or_default();
        if model.is_empty() || model == "IP Camera" || model.chars().all(|c| c.is_ascii_digit()) {
            model = match info.get("updateSerial").filter(|m| !m.is_empty()) {
                Some(m) => m.clone(),
                None => ask("getDeviceType", "type")?.unwrap_or_default(),
            };
        }
        let kind = kind_of(&ask("getDeviceClass", "class")?.unwrap_or_default(), &model);
        let titles = self.setting("ChannelTitle")?;
        let channels = if kind == Kind::Recorder {
            channels(&self.setting("RemoteDevice")?, &titles)
        } else {
            let name = ask("getMachineName", "name")?.or_else(|| titles.get("ChannelTitle[0].Name").cloned()).unwrap_or_else(|| "Dahua".into());
            vec![Channel { number: 1, name }]
        };
        let siren = kind == Kind::Camera && self.siren()?.is_some();
        *self.known.borrow_mut() = Known { kind, model, serial: info.get("serialNumber").cloned(), channels, siren };
        Ok(ask("getSoftwareVersion", "version")?.and_then(|v| v.split(',').next().map(str::to_string)))
    }

    fn ready(&self) -> Result<()> {
        if self.known.borrow().channels.is_empty() {
            self.load()?;
        }
        Ok(())
    }

    /// Whether the siren sounds; none without one.
    fn siren(&self) -> Result<Option<bool>> {
        Ok(self.table("/cgi-bin/coaxialControlIO.cgi?action=getStatus&channel=1")?.get("status.status.Speaker").map(|s| s.eq_ignore_ascii_case("on")))
    }

    fn close_stream(&self) {
        if let Some(l) = self.listening.borrow_mut().take() {
            host::unsubscribe(l.subscription);
        }
    }

    fn streaming(&self, now: i64) -> bool {
        self.listening.borrow().as_ref().is_some_and(|l| now - l.heard < SILENT_S)
    }

    fn listen(&self, now: i64) {
        let fresh = self.listening.borrow().as_ref().is_some_and(|l| now - l.opened < FRESH_S);
        if self.streaming(now) && fresh || now - self.tried_at.get() < RETRY_S || self.refused(now) {
            return;
        }
        self.tried_at.set(now);
        self.close_stream();
        match self.open_stream() {
            Ok(subscription) => *self.listening.borrow_mut() = Some(Listening { subscription, opened: now, heard: now, ..Listening::default() }),
            Err(e) => host::log("info", &format!("Dahua events not heard ({e:?}): motion is not followed")),
        }
    }

    fn open_stream(&self) -> Result<u32> {
        // Refused without a password: its challenge, for the connection kept.
        let first = host::request_insecure("GET", &format!("{}{EVENTS}", self.base), &[], None, TIMEOUT_MS)?;
        let challenge = digest::challenge(&first).ok_or_else(|| Error::Unsupported(format!("HTTP {} without a challenge", first.status)))?;
        let authorization = digest::authorization(&self.user, &self.password, EVENTS, &challenge, &digest::cnonce());
        let (scheme, address) = match self.base.split_once("://") {
            Some(("https", h)) => ("tls", if h.contains(':') { h.to_string() } else { format!("{h}:443") }),
            Some((_, h)) => ("tcp", if h.contains(':') { h.to_string() } else { format!("{h}:80") }),
            None => return Err(Error::Invalid("invalid address".into())),
        };
        let s = host::subscribe(&format!("{scheme}://{address}"))?;
        let ask = format!("GET {EVENTS} HTTP/1.1\r\nHost: {address}\r\nAuthorization: {authorization}\r\nAccept: */*\r\nConnection: keep-alive\r\n\r\n");
        host::send(s, ask.as_bytes()).inspect_err(|_| host::unsubscribe(s))?;
        Ok(s)
    }

    fn heard(&self, e: &Event, now: i64) {
        let known = self.known.borrow();
        let number = match known.channels.as_slice() {
            [only] => only.number,
            many if many.iter().any(|c| c.number == e.index + 1) => e.index + 1,
            _ => return,
        };
        let mut all = self.seen.borrow_mut();
        let seen = all.entry(number).or_default();
        if e.what == "ring" {
            // Told several times for one press.
            if seen.rung.is_none_or(|at| now - at > PULSE_S) {
                seen.rung = Some(now);
                host::changed();
            }
            return;
        }
        let changed = match e.on {
            Some(false) => seen.active.remove(e.what).is_some(),
            on => {
                let new = seen.active.insert(e.what, now + if on.is_some() { LONGEST_S } else { PULSE_S }).is_none();
                // A person says more than the motion told along with it.
                if new && (e.what != "motion" || seen.active.len() == 1) {
                    seen.last = Some((e.what, now));
                }
                new
            }
        };
        if changed {
            host::changed();
        }
    }

    fn channel(&self, reference: &str) -> Result<i64> {
        self.ready()?;
        self.known.borrow().channels.iter().map(|c| c.number).find(|n| n.to_string() == reference).ok_or_else(|| Error::Invalid(format!("{reference}: unknown camera")))
    }
}

impl Driver for Dahua {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let https = config["host"].as_str().is_some_and(|h| h.trim().starts_with("https://"));
        let address = home_box::address(&config, None)?;
        let password = secret.and_then(|s| s["password"].as_str().map(str::to_string)).filter(|p| !p.is_empty());
        Ok(Dahua {
            base: format!("{}://{address}", if https { "https" } else { "http" }),
            user: config["username"].as_str().map(str::trim).filter(|u| !u.is_empty()).unwrap_or("admin").to_string(),
            password: password.ok_or_else(|| Error::Invalid("Dahua: the password of the camera is required".into()))?,
            known: RefCell::default(),
            listening: RefCell::default(),
            tried_at: Cell::new(0),
            refused_at: Cell::new(None),
            seen: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let firmware = self.load()?;
        let known = self.known.borrow();
        let mut devices = vec![];
        for c in &known.channels {
            devices.push(device(c.number.to_string(), "camera", &["camera@1"], c.name.clone()));
        }
        if known.kind == Kind::Doorbell {
            devices.push(device("ring", "button", &["button@1"], "Sonnette"));
            devices.push(device("door", "button", &["generic.button@1"], "Ouvrir la porte"));
        }
        if known.siren {
            devices.push(device("siren", "switch", &["generic.switch@1"], "Sirène"));
        }
        Ok(Described { model: format!("Dahua {}", known.model).trim().to_string(), firmware, identity: known.serial.as_ref().map(|s| format!("dahua-{s}")), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.ready()?;
        let now = host::now();
        self.listen(now);
        if !self.streaming(now) {
            // Without its events, the camera is asked whether it is there.
            self.text("/cgi-bin/magicBox.cgi?action=getSystemInfo")?;
        }
        let known = self.known.borrow();
        let mut all = self.seen.borrow_mut();
        let mut out = vec![];
        for c in &known.channels {
            let seen = all.entry(c.number).or_default();
            seen.active.retain(|_, until| now < *until);
            let mut s = State::new();
            s.insert("online".into(), json!(true));
            s.insert("motion".into(), json!(!seen.active.is_empty()));
            s.insert("live".into(), json!(true));
            // The picture is that of now: a new one every minute.
            s.insert("image_at".into(), json!(now - now % 60));
            if let Some((what, at)) = seen.last {
                s.insert("last_event".into(), json!(what));
                s.insert("last_event_at".into(), json!(at));
            }
            out.push((c.number.to_string(), s));
        }
        if known.kind == Kind::Doorbell {
            let mut s = State::new();
            s.insert("buttons".into(), json!(1));
            if let Some(at) = all.values().find_map(|s| s.rung) {
                s.insert("last_button".into(), json!(1));
                s.insert("last_press".into(), json!("single"));
                s.insert("last_at".into(), json!(at));
            }
            out.push(("ring".into(), s));
        }
        if known.siren {
            if let Some(on) = self.siren()? {
                out.push(("siren".into(), [("on".to_string(), json!(on))].into_iter().collect()));
            }
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.ready()?;
        let (kind, siren) = (self.known.borrow().kind, self.known.borrow().siren);
        match (reference, action) {
            // Asked once: a door has opened on an answer that said it had not.
            ("door", "press") if kind == Kind::Doorbell => self.text("/cgi-bin/accessControl.cgi?action=openDoor&channel=1&UserID=101&Type=Remote")?,
            ("siren", "set") if siren => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is required".into()))?;
                self.text(&format!("/cgi-bin/coaxialControlIO.cgi?action=control&channel=0&info[0].Type=2&info[0].IO={}", if on { 1 } else { 2 }))?
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        };
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let now = host::now();
        let fed = match self.listening.borrow_mut().as_mut() {
            Some(l) if l.subscription == subscription => {
                l.heard = now;
                l.stream.feed(data)
            }
            _ => return Ok(()),
        };
        match fed {
            Ok(parts) => parts.iter().filter_map(|p| event(p)).for_each(|e| self.heard(&e, now)),
            Err(status) => {
                if status == 401 {
                    self.refused_at.set(Some(now));
                }
                host::log("info", &format!("Dahua events: the camera ended them (HTTP {status})"));
                self.close_stream();
            }
        }
        Ok(())
    }

    fn close(&self) {
        self.close_stream();
    }

    fn picture(&self, reference: &str) -> Result<Picture> {
        let number = self.channel(reference)?;
        let mut a = self.get(&format!("/cgi-bin/snapshot.cgi?channel={number}"))?;
        if a.status != 200 || !a.body.starts_with(b"\xff\xd8") {
            // The oldest firmwares count from 0.
            a = self.get(&format!("/cgi-bin/snapshot.cgi?channel={}", number - 1))?;
        }
        if a.status == 200 && a.body.starts_with(b"\xff\xd8") {
            return Ok(Picture { data: a.body, media_type: "image/jpeg".into() });
        }
        Err(Error::Unreachable(format!("Dahua: no picture (HTTP {})", a.status)))
    }

    /// The main stream; its sub-stream when the main one is in H.265, which many browsers do not
    /// play, and the sub-stream is not.
    fn live_stream(config: Value, secret: Option<Value>, reference: &str) -> Result<Value> {
        let source = Dahua::open(config, secret)?;
        let number = source.channel(reference)?;
        let encode = source.setting("Encode")?;
        let h265 = |format: &str| encode.get(&format!("Encode[{}].{format}[0].Video.Compression", number - 1)).is_some_and(|c| c.contains("265"));
        let sub = u8::from(h265("MainFormat") && !h265("ExtraFormat"));
        let port = source.setting("RTSP").ok().and_then(|r| r.get("RTSP.Port").cloned()).and_then(|p| p.parse::<u16>().ok()).unwrap_or(554);
        let host_ = source.base.split("://").nth(1).and_then(|h| h.split(':').next()).unwrap_or_default().to_string();
        Ok(json!({"url": format!("rtsp://{host_}:{port}/cam/realmonitor?channel={number}&subtype={sub}"), "username": source.user, "password": source.password}))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        // Asked without a password, it gives its serial number in the challenge.
        let a = host::request_insecure("GET", &format!("http://{host_}/cgi-bin/magicBox.cgi?action=getSystemInfo"), &[], None, 2_500).ok()?;
        let realm = digest::challenge(&a).filter(|_| a.status == 401)?.remove("realm")?;
        let serial = realm.strip_prefix("Login to ")?.trim().to_string();
        Some(Found {
            model: "Dahua".into(),
            note: Some("identifiant et mot de passe de la caméra".into()),
            device_id: Some(serial).filter(|s| !s.is_empty()).map(|s| format!("dahua-{s}")),
            ..Found::default()
        })
    }

    fn diagnostic(&self) -> Result<Value> {
        self.ready()?;
        let k = self.known.borrow();
        Ok(
            json!({"model": k.model, "recorder": k.kind == Kind::Recorder, "doorbell": k.kind == Kind::Doorbell, "channels": k.channels.len(), "siren": k.siren, "events_heard": self.streaming(host::now())}),
        )
    }
}

module!(Dahua);
