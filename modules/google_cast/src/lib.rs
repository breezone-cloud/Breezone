//! Google Cast on the local network: Chromecast, the Google Home and Nest speakers and displays,
//! the TVs and speakers with Cast built in, and their groups. The Cast V2 protocol, as `pychromecast`
//! speaks it: TLS on port 8009 (the device's own certificate; a group has its own port), kept open,
//! JSON messages by namespace:
//!
//!   tp.connection  CONNECT / CLOSE                     → with the device, then with the app running
//!   tp.heartbeat   PING / PONG                         → the device drops who does not answer
//!   receiver       GET_STATUS, SET_VOLUME, LAUNCH      → RECEIVER_STATUS {applications, volume}
//!   media          GET_STATUS, PLAY, PAUSE, SEEK…      → MEDIA_STATUS [{playerState, media, …}]
//!
//! The statuses also come by themselves when something changes, whoever changed it.

#[cfg(test)]
mod tests;
mod wire;

use breezone_module_sdk::{device, host, module, Described, Driver, Error, Found, Result, State, Value};
use serde_json::json;
use std::cell::RefCell;
use wire::Message;

use breezone_module_sdk::serde_json;

const PORT: u16 = 8009;
const ANSWER_MS: u32 = 6000;
/// The start of the app that plays the files: a TV may have to wake up.
const LAUNCH_S: i64 = 20;
/// The device pings every 5 s: silent for longer, the connection is lost.
const SILENT_S: i64 = 20;

const SENDER: &str = "sender-breezone";
const DEVICE: &str = "receiver-0";
const CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
const HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";
const MEDIA: &str = "urn:x-cast:com.google.cast.media";
/// « Default Media Receiver », Google's own app that plays an address.
const PLAYER_APP: &str = "CC1AD845";

/// The app running, when it is not the screen saver.
#[derive(Clone, Debug, PartialEq)]
struct App {
    id: String,
    name: String,
    transport: String,
    media: bool,
}

/// What plays, as the app last said.
#[derive(Clone, Debug, PartialEq)]
struct Playing {
    session: i64,
    state: String,
    /// Where it was (s) when it was said, and when that was.
    position: f64,
    at: i64,
    rate: f64,
    media: Value,
}

#[derive(Default)]
struct Seen {
    volume: Option<f64>,
    muted: Option<bool>,
    /// The volume is the TV's own (HDMI): the device does not set it.
    fixed: bool,
    app: Option<App>,
    playing: Option<Playing>,
    /// When the device last said something (unix s).
    heard: i64,
}

struct Link {
    sub: u32,
    buf: Vec<u8>,
}

pub struct Cast {
    host: String,
    device_id: Option<String>,
    link: RefCell<Option<Link>>,
    seen: RefCell<Seen>,
    asked: RefCell<i64>,
}

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_'))
}

fn word(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn percent(level: f64) -> i64 {
    (level.clamp(0.0, 1.0) * 100.0).round() as i64
}

/// The app a receiver status tells, the screen saver left out.
fn app_of(status: &Value) -> Option<App> {
    let a = status["applications"].as_array()?.first()?;
    if a["isIdleScreen"].as_bool().unwrap_or(false) {
        return None;
    }
    Some(App {
        id: word(&a["appId"])?,
        name: word(&a["displayName"]).unwrap_or_default(),
        transport: word(&a["transportId"])?,
        media: a["namespaces"].as_array().is_some_and(|n| n.iter().any(|n| n["name"] == MEDIA)),
    })
}

/// "music" | "radio" | "tv", from what the app says it plays.
fn source_of(media: &Value) -> Option<&'static str> {
    let kind = media["contentType"].as_str().unwrap_or_default();
    // 0 generic, 1 film, 2 TV show, 3 music track, 4 photo.
    match media["metadata"]["metadataType"].as_i64() {
        Some(1 | 2) => Some("tv"),
        Some(3) => Some("music"),
        _ if kind.starts_with("video/") => Some("tv"),
        _ if kind.starts_with("audio/") => Some(if media["streamType"] == "LIVE" { "radio" } else { "music" }),
        _ => None,
    }
}

fn mime(url: &str) -> &'static str {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    match path.rsplit('.').next().unwrap_or_default().to_ascii_lowercase().as_str() {
        "flac" => "audio/flac",
        "m4a" | "aac" => "audio/mp4",
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "m3u8" => "application/x-mpegURL",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        _ => "audio/mpeg",
    }
}

/// The media of `play_url` and `queue_url`. The device fetches it itself: what Breezone serves
/// (`/media/…`) becomes the address it answers at on the local network.
fn media_of(params: &State) -> Result<Value> {
    let field = |k: &str| params.get(k).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty());
    let web = |u: &str| (u.starts_with("http://") || u.starts_with("https://")) && !u.contains(char::is_whitespace);
    let given =
        field("url").filter(|u| web(u) || (u.starts_with("/media/") && !u.contains(char::is_whitespace))).ok_or_else(|| Error::Invalid("`url`: /media/… or http://…".into()))?;
    let url = if given.starts_with('/') {
        host::lan_url(given).map_err(|e| Error::Invalid(format!("the device fetches the files from Breezone on the local network: {e}")))?
    } else {
        given.to_string()
    };
    let kind = mime(&url);
    let title = field("title").unwrap_or_else(|| given.rsplit('/').next().unwrap_or(given));
    let mut metadata = json!({"metadataType": if kind.starts_with("audio/") { 3 } else { 0 }, "title": title});
    if let Some(a) = field("artist") {
        metadata["artist"] = json!(a);
    }
    let art = field("art").and_then(|a| if a.starts_with('/') { host::lan_url(a).ok() } else { web(a).then(|| a.to_string()) });
    if let Some(a) = art {
        metadata["images"] = json!([{ "url": a }]);
    }
    Ok(json!({"contentId": url, "contentType": kind, "streamType": "BUFFERED", "metadata": metadata}))
}

impl Cast {
    fn drop_link(&self) {
        if let Some(l) = self.link.borrow_mut().take() {
            host::unsubscribe(l.sub);
        }
        *self.seen.borrow_mut() = Seen::default();
    }

    fn post(sub: u32, to: &str, namespace: &str, payload: &Value) -> Result<()> {
        host::send(sub, &Message { source: SENDER.into(), destination: to.into(), namespace: namespace.into(), payload: payload.to_string() }.framed())
    }

    /// What arrived: the state kept up to date, the pings answered. Gives the JSON messages, for
    /// who waits for an answer, and whether something shown changed.
    fn feed(&self, data: &[u8]) -> Result<(Vec<Value>, bool)> {
        let mut messages = vec![];
        let sub = {
            let mut link = self.link.borrow_mut();
            let Some(l) = link.as_mut() else { return Ok((vec![], false)) };
            l.buf.extend_from_slice(data);
            loop {
                match wire::take(&mut l.buf) {
                    Ok(Some(m)) => messages.push(m),
                    Ok(None) => break l.sub,
                    Err(()) => {
                        drop(link);
                        self.drop_link();
                        return Err(Error::Unreachable("the device sent something unreadable".into()));
                    }
                }
            }
        };
        let mut heard = vec![];
        let mut changed = false;
        for m in messages {
            self.seen.borrow_mut().heard = host::now();
            let Ok(v) = serde_json::from_str::<Value>(&m.payload) else { continue };
            match (m.namespace.as_str(), v["type"].as_str().unwrap_or_default()) {
                (HEARTBEAT, "PING") => Self::post(sub, &m.source, HEARTBEAT, &json!({"type": "PONG"}))?,
                (CONNECTION, "CLOSE") => {
                    if m.source == DEVICE {
                        self.drop_link();
                        return Err(Error::Unreachable("the device closed the connection".into()));
                    }
                    let mut seen = self.seen.borrow_mut();
                    if seen.app.as_ref().is_some_and(|a| a.transport == m.source) {
                        seen.app = None;
                        changed |= seen.playing.take().is_some();
                    }
                }
                (RECEIVER, "RECEIVER_STATUS") => changed |= self.receiver_status(sub, &v["status"])?,
                (MEDIA, "MEDIA_STATUS") => changed |= self.media_status(&m.source, &v["status"]),
                _ => {}
            }
            heard.push(v);
        }
        Ok((heard, changed))
    }

    fn receiver_status(&self, sub: u32, status: &Value) -> Result<bool> {
        let joined = {
            let mut seen = self.seen.borrow_mut();
            let before = (seen.volume, seen.muted, seen.app.clone());
            let volume = &status["volume"];
            seen.volume = volume["level"].as_f64().or(seen.volume);
            seen.muted = volume["muted"].as_bool().or(seen.muted);
            seen.fixed = volume["controlType"] == "fixed";
            let app = app_of(status);
            let moved = app.as_ref().map(|a| &a.transport) != seen.app.as_ref().map(|a| &a.transport);
            if moved {
                seen.playing = None;
            }
            // An app may offer its media only once it is loaded.
            let ready = app.as_ref().is_some_and(|a| a.media) && (moved || !seen.app.as_ref().is_some_and(|a| a.media));
            seen.app = app;
            if !ready {
                return Ok(before != (seen.volume, seen.muted, seen.app.clone()));
            }
            seen.app.as_ref().map(|a| a.transport.clone())
        };
        if let Some(transport) = joined {
            Self::post(sub, &transport, CONNECTION, &json!({"type": "CONNECT"}))?;
            Self::post(sub, &transport, MEDIA, &json!({"type": "GET_STATUS", "requestId": self.request()}))?;
        }
        Ok(true)
    }

    fn media_status(&self, from: &str, status: &Value) -> bool {
        let mut seen = self.seen.borrow_mut();
        if seen.app.as_ref().is_none_or(|a| a.transport != from) {
            return false;
        }
        let shown = |p: &Option<Playing>| p.as_ref().map(|p| (p.state.clone(), p.media.clone()));
        let before = shown(&seen.playing);
        let last = seen.playing.take();
        seen.playing = status.as_array().and_then(|s| s.first()).and_then(|s| {
            let session = s["mediaSessionId"].as_i64()?;
            let state = word(&s["playerState"])?;
            // Finished or stopped; between two tracks of a queue, `loadingItemId` tells the next.
            if state == "IDLE" && s["loadingItemId"].is_null() {
                return None;
            }
            // The media is told only when it changes.
            let known = last.filter(|p| p.session == session);
            let media = if s["media"].is_object() { s["media"].clone() } else { known.map_or(Value::Null, |p| p.media) };
            Some(Playing { session, state, position: s["currentTime"].as_f64().unwrap_or(0.0), at: host::now(), rate: s["playbackRate"].as_f64().unwrap_or(1.0), media })
        });
        before != shown(&seen.playing)
    }

    fn request(&self) -> i64 {
        let mut n = self.asked.borrow_mut();
        *n += 1;
        *n
    }

    /// The connection, opened again when it was lost or went silent; its state known.
    fn link(&self) -> Result<u32> {
        if let Some(sub) = self.link.borrow().as_ref().map(|l| l.sub) {
            if host::now() - self.seen.borrow().heard < SILENT_S {
                return Ok(sub);
            }
        }
        self.drop_link();
        let address = if self.host.contains(':') { self.host.clone() } else { format!("{}:{PORT}", self.host) };
        let sub = host::subscribe(&format!("tls://{address}"))?;
        *self.link.borrow_mut() = Some(Link { sub, buf: vec![] });
        let opened = (|| {
            Self::post(sub, DEVICE, CONNECTION, &json!({"type": "CONNECT"}))?;
            self.ask(sub, DEVICE, RECEIVER, json!({"type": "GET_STATUS"}))?;
            // The app running was asked what it plays, right behind.
            let waiting = self.seen.borrow().app.as_ref().is_some_and(|a| a.media);
            if waiting {
                self.wait(sub, host::now() + 3, |v| v["type"] == "MEDIA_STATUS").or_else(|e| if self.link.borrow().is_some() { Ok(Value::Null) } else { Err(e) })?;
            }
            Ok(())
        })();
        if let Err(e) = opened {
            self.drop_link();
            return Err(e);
        }
        Ok(sub)
    }

    /// The next message that is `it`, waited for during a call.
    fn wait(&self, sub: u32, until: i64, it: impl Fn(&Value) -> bool) -> Result<Value> {
        loop {
            let left = (until - host::now()).max(1) as u32 * 1000;
            let data = host::receive(sub, left.min(ANSWER_MS))?;
            if let Some(v) = self.feed(&data)?.0.into_iter().find(&it) {
                return Ok(v);
            }
            if host::now() > until {
                return Err(Error::Unreachable("timeout".into()));
            }
        }
    }

    /// A question and its answer; what the device refuses is an error.
    fn ask(&self, sub: u32, to: &str, namespace: &str, mut payload: Value) -> Result<Value> {
        let id = self.request();
        payload["requestId"] = json!(id);
        Self::post(sub, to, namespace, &payload)?;
        let answer = self.wait(sub, host::now() + i64::from(ANSWER_MS / 1000), |v| v["requestId"] == id)?;
        match answer["type"].as_str().unwrap_or_default() {
            "INVALID_REQUEST" | "INVALID_PLAYER_STATE" | "LOAD_FAILED" | "LOAD_CANCELLED" | "LAUNCH_ERROR" => {
                let reason = word(&answer["reason"]).or_else(|| word(&answer["type"])).unwrap_or_default();
                Err(Error::Invalid(format!("the device refuses ({reason})")))
            }
            _ => Ok(answer),
        }
    }

    /// A command to what plays.
    fn command(&self, mut payload: Value) -> Result<()> {
        let sub = self.link()?;
        let (transport, session) = {
            let seen = self.seen.borrow();
            match (&seen.app, &seen.playing) {
                (Some(a), Some(p)) => (a.transport.clone(), p.session),
                _ => return Err(Error::Invalid("nothing is playing on this device".into())),
            }
        };
        payload["mediaSessionId"] = json!(session);
        self.ask(sub, &transport, MEDIA, payload).map(|_| ())
    }

    /// The app that plays the files, started when it is not the one running: its transport.
    fn player(&self, sub: u32) -> Result<String> {
        let running = |c: &Cast| c.seen.borrow().app.as_ref().filter(|a| a.id == PLAYER_APP && a.media).map(|a| a.transport.clone());
        if let Some(t) = running(self) {
            return Ok(t);
        }
        Self::post(sub, DEVICE, RECEIVER, &json!({"type": "LAUNCH", "appId": PLAYER_APP, "requestId": self.request()}))?;
        let until = host::now() + LAUNCH_S;
        loop {
            let v = self.wait(sub, until, |v| matches!(v["type"].as_str(), Some("RECEIVER_STATUS" | "LAUNCH_ERROR")))?;
            if v["type"] == "LAUNCH_ERROR" {
                return Err(Error::Invalid(format!("the device does not start its player ({})", v["reason"].as_str().unwrap_or("?"))));
            }
            if let Some(t) = running(self) {
                return Ok(t);
            }
        }
    }

    fn play(&self, params: &State) -> Result<()> {
        let media = media_of(params)?;
        let sub = self.link()?;
        let transport = self.player(sub)?;
        let start = params.get("start_ms").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) / 1000.0;
        self.ask(sub, &transport, MEDIA, json!({"type": "LOAD", "media": media, "autoplay": true, "currentTime": start})).map(|_| ())
    }

    fn state(&self) -> State {
        let seen = self.seen.borrow();
        let mut s = State::new();
        s.insert("volume".into(), json!(percent(seen.volume.unwrap_or(0.0))));
        if let Some(m) = seen.muted {
            s.insert("muted".into(), json!(m));
        }
        let app = seen.app.as_ref().map(|a| a.name.clone()).filter(|n| !n.is_empty());
        let Some(p) = &seen.playing else {
            s.insert("playing".into(), json!(false));
            return s;
        };
        let on = matches!(p.state.as_str(), "PLAYING" | "BUFFERING" | "LOADING");
        s.insert("playing".into(), json!(on));
        let meta = &p.media["metadata"];
        // An app that names nothing (a mirrored screen) is told by its own name.
        let title = word(&meta["title"]).or_else(|| app.clone());
        let artist = ["artist", "albumArtist", "seriesTitle", "subtitle"].iter().find_map(|k| word(&meta[*k]));
        let art = meta["images"].as_array().and_then(|i| i.first()).and_then(|i| word(&i["url"])).filter(|u| u.starts_with("http"));
        for (k, v) in [("title", title), ("artist", artist), ("album", word(&meta["albumName"])), ("art", art), ("station", app)] {
            if let Some(v) = v {
                s.insert(k.into(), json!(v));
            }
        }
        if let Some(source) = source_of(&p.media) {
            s.insert("source".into(), json!(source));
        }
        let length = p.media["duration"].as_f64().filter(|d| *d > 0.0);
        if let Some(d) = length {
            let gone = if p.state == "PLAYING" { (host::now() - p.at).max(0) as f64 * p.rate } else { 0.0 };
            s.insert("track_position".into(), json!((p.position + gone).clamp(0.0, d) as i64));
            s.insert("track_duration".into(), json!(d as i64));
        }
        s
    }
}

/// The name its owner gave it, and its model, as its description page tells them.
fn description(host_: &str) -> (Option<String>, Option<String>) {
    // A group shares the address of one of its speakers: that page is not its own.
    if host_.contains(':') {
        return (None, None);
    }
    let Ok(a) = host::request("GET", &format!("http://{host_}:8008/ssdp/device-desc.xml"), &[], None, 3000) else { return (None, None) };
    let page = String::from_utf8_lossy(&a.body).into_owned();
    let tag = |t: &str| {
        let from = page.split_once(&format!("<{t}>"))?.1;
        let v = from.split_once("</")?.0.trim();
        let v = v.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&#39;", "'").replace("&amp;", "&");
        (!v.is_empty()).then_some(v)
    };
    (tag("friendlyName"), tag("modelName"))
}

impl Driver for Cast {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if !valid_host(&host_) {
            return Err(Error::Invalid("invalid address".into()));
        }
        // The usual port typed is the same as none.
        let host_ = host_.strip_suffix(&format!(":{PORT}")).map(str::to_string).unwrap_or(host_);
        Ok(Cast { host: host_, device_id: word(&config["device_id"]), link: RefCell::new(None), seen: RefCell::default(), asked: RefCell::new(0) })
    }

    fn describe(&self) -> Result<Described> {
        self.link()?;
        let (name, model) = description(&self.host);
        let group = self.host.contains(':');
        let model = model.unwrap_or_else(|| if group { "Google Cast Group" } else { "Google Cast" }.into());
        Ok(Described {
            model: model.clone(),
            firmware: None,
            devices: vec![device("player", "speaker", &["media.player@1"], name.unwrap_or(model))],
            identity: self.device_id.clone(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.link()?;
        Ok(vec![("player".into(), self.state())])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if reference != "player" || trait_name != "media.player" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        match action {
            "set" => {
                let volume = params.get("volume").and_then(Value::as_i64);
                let muted = params.get("muted").and_then(Value::as_bool);
                for change in [volume.map(|v| json!({"level": v.clamp(0, 100) as f64 / 100.0})), muted.map(|m| json!({ "muted": m }))].into_iter().flatten() {
                    let sub = self.link()?;
                    if self.seen.borrow().fixed {
                        return Err(Error::Unsupported("the volume of this device is set on the TV or the amplifier it is plugged into".into()));
                    }
                    self.ask(sub, DEVICE, RECEIVER, json!({"type": "SET_VOLUME", "volume": change}))?;
                }
                match params.get("playing").and_then(Value::as_bool) {
                    Some(true) => self.command(json!({"type": "PLAY"})),
                    // Nothing plays: nothing to pause.
                    Some(false) => {
                        self.link()?;
                        if self.seen.borrow().playing.is_none() {
                            return Ok(());
                        }
                        self.command(json!({"type": "PAUSE"}))
                    }
                    None => Ok(()),
                }
            }
            "next" => self.command(json!({"type": "QUEUE_UPDATE", "jump": 1})),
            "previous" => self.command(json!({"type": "QUEUE_UPDATE", "jump": -1})),
            "seek" => {
                let to = params.get("position").and_then(Value::as_i64).filter(|p| *p >= 0).ok_or_else(|| Error::Invalid("`position` (s) is required".into()))?;
                self.command(json!({"type": "SEEK", "currentTime": to}))
            }
            "play_url" => self.play(params),
            // Behind what Breezone already plays there; played at once when it plays nothing.
            "queue_url" => {
                self.link()?;
                let ours = {
                    let seen = self.seen.borrow();
                    seen.playing.is_some() && seen.app.as_ref().is_some_and(|a| a.id == PLAYER_APP)
                };
                if !ours {
                    return self.play(params);
                }
                self.command(json!({"type": "QUEUE_INSERT", "items": [{"media": media_of(params)?, "autoplay": true}]}))
            }
            _ => Err(Error::Unsupported(format!("media.player.{action}"))),
        }
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if self.link.borrow().as_ref().is_some_and(|l| l.sub == subscription) && self.feed(data)?.1 {
            host::changed();
        }
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        // Found only as it announces itself by mDNS.
        let a = announced?;
        let txt = |k: &str| a["txt"][k].as_str().map(|v| v.trim_end_matches('\0').trim().to_string()).filter(|v| !v.is_empty());
        let id = txt("id")?;
        let port = a["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0 && *p != PORT);
        let model = txt("md").unwrap_or_else(|| "Google Cast".into());
        Some(Found { model, note: txt("fn").map(|n| format!("« {n} »")), device_id: Some(id), port, host: port.map(|p| format!("{host_}:{p}")), ..Found::default() })
    }

    fn diagnostic(&self) -> Result<Value> {
        let reached = self.link().map(|_| "connected".to_string()).unwrap_or_else(|e| e.to_string());
        let seen = self.seen.borrow();
        Ok(json!({
            "link": reached, "volume": seen.volume, "muted": seen.muted, "fixed_volume": seen.fixed,
            "app": seen.app.as_ref().map(|a| json!({"id": a.id, "name": a.name, "media": a.media})),
            "player": seen.playing.as_ref().map(|p| p.state.clone()),
        }))
    }

    fn close(&self) {
        self.drop_link();
    }
}

module!(Cast);
