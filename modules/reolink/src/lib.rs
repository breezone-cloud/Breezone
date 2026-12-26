//! Reolink cameras, doorbells and recorders (NVR), through their local API, in HTTPS (the default
//! of recent firmwares, with the camera's own certificate) or HTTP.
//!
//!   POST /cgi-bin/api.cgi?cmd=Login [{cmd: Login, param: {User: {userName, password}}}]
//!        → [{code: 0, value: {Token: {name, leaseTime}}}]
//!   POST /cgi-bin/api.cgi?cmd=…&token=… [{cmd, action: 0, param}, …] → one answer per command
//!        GetDevInfo, GetChannelstatus (a recorder's cameras), GetMdState (motion),
//!        GetAiState (person, vehicle, animal; a doorbell's visitor)
//!        GetAbility (what each channel can do), GetNetPort (whether RTSP is on, and its port)
//!        GetWhiteLed / SetWhiteLed (the floodlight), AudioAlarmPlay (the siren)
//!        GetEnc, GetRtspUrl (the codec and the address of the live video)
//!   GET  /cgi-bin/api.cgi?cmd=Snap&channel=…&rs=…&token=… → a JPEG of now
//!
//! A camera per channel (`camera@1`); a doorbell also has a button (`button@1`): someone ringing
//! is a press. The last event is told by a key ("motion", "person", "vehicle", "animal", "ring")
//! that the pages put in words. A floodlight is a light of its own (`light@1`); a siren is a
//! `generic.switch@1`, not a relay: « switch all the plugs on » must not set it off.
//!
//! The live video is the camera's RTSP stream, read by Breezone. A main stream in H.265, which many
//! browsers do not play, leaves its place to the sub-stream, in H.264. The camera's own certificate is accepted (Breezone allows it on
//! the local network only).
//!
//! Recent cameras and the Home Hub come with HTTP, HTTPS and RTSP off: only the port of the Reolink
//! app (9000) is open. They are found by it, and by their answer to the app's search on UDP, which
//! tells their name; they are driven once HTTP or HTTPS is on.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Map, Picture, ReadUntil, Result, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq)]
struct Channel {
    channel: i64,
    name: String,
    online: bool,
    doorbell: bool,
    floodlight: bool,
    siren: bool,
    /// Runs on a battery: no RTSP.
    battery: bool,
}

/// A siren left on stops by itself after this long, whoever set it off.
const SIREN_AT_MOST_S: i64 = 180;

/// What the source and its channels can do, from `GetAbility` and `GetNetPort`.
#[derive(Debug, Clone, Default)]
struct Abilities {
    ability: Value,
    /// RTSP is on (recent cameras come with it off).
    rtsp: bool,
}

impl Abilities {
    fn has(&self, channel: i64, names: &[&str]) -> bool {
        let of = usize::try_from(channel).map(|i| &self.ability["abilityChn"][i]).unwrap_or(&Value::Null);
        names.iter().any(|n| of[*n]["ver"].as_i64().unwrap_or(0) > 0)
    }

    fn give(&self, c: &mut Channel) {
        c.floodlight = self.has(c.channel, &["floodLight", "supportFLswitch"]);
        c.siren = self.has(c.channel, &["supportAudioAlarm", "alarmAudio"]);
        c.battery = self.has(c.channel, &["battery"]);
    }
}

/// The path of a channel's live video: the main stream, or the sub-stream when the main one is in
/// H.265. `enc` is the answer of `GetEnc`, `urls` that of `GetRtspUrl` (either may be missing).
pub fn stream_path(channel: i64, enc: &Value, urls: &Value, h265_main: bool) -> String {
    let codec = enc["Enc"]["mainStream"]["vType"].as_str().map(str::to_lowercase);
    let h265 = codec.as_deref().map_or(h265_main, |c| c == "h265");
    let (key, name) = if h265 { ("subStream", "sub") } else { ("mainStream", "main") };
    let given = urls["rtspUrl"][key].as_str().and_then(|u| u.split_once("://")).and_then(|(_, rest)| rest.split_once('/')).map(|(_, path)| path).filter(|p| !p.is_empty());
    given.map(str::to_string).unwrap_or_else(|| format!("h264Preview_{:02}_{name}", channel + 1))
}

/// The host of an address, without its scheme nor its port.
fn bare_host(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, r)| r);
    let authority = rest.split('/').next().unwrap_or(rest);
    authority.rsplit_once(':').filter(|(h, p)| !h.contains(':') && p.chars().all(|c| c.is_ascii_digit())).map_or(authority, |(h, _)| h)
}

/// A device of a source: its channel, and which part of it ("", "light", "siren").
fn part(reference: &str) -> Result<(i64, &str)> {
    let (channel, part) = reference.split_once('/').unwrap_or((reference, ""));
    channel.parse().map(|c| (c, part)).map_err(|_| Error::Unsupported("unknown camera".into()))
}

/// What a channel says now, from the answers of its commands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen {
    pub motion: bool,
    /// "person" | "vehicle" | "animal" | "motion", the most telling one.
    pub event: Option<&'static str>,
    pub ring: bool,
}

/// What a channel sees, from `GetMdState` and `GetAiState` (or `GetEvents`).
pub fn seen(md: &Value, ai: &Value) -> Seen {
    let alarm = |v: &Value, k: &str| v[k]["alarm_state"].as_i64() == Some(1);
    let motion = md["state"].as_i64() == Some(1) || alarm(md, "md");
    let event = if alarm(ai, "people") || alarm(ai, "person") {
        Some("person")
    } else if alarm(ai, "vehicle") {
        Some("vehicle")
    } else if alarm(ai, "dog_cat") {
        Some("animal")
    } else if motion {
        Some("motion")
    } else {
        None
    };
    Seen { motion: motion || event.is_some(), event, ring: alarm(ai, "visitor") }
}

fn unreachable(e: impl std::fmt::Debug) -> Error {
    Error::Unreachable(format!("Reolink: {e:?}"))
}

pub struct Reolink {
    host: String,
    user: String,
    password: String,
    /// The base that answered ("https://…" or "http://…") and the session's token.
    session: RefCell<Option<(String, String)>>,
    channels: RefCell<Vec<Channel>>,
    /// The last event of each channel: (key, when), and whether a visitor rang at the last look.
    last: RefCell<HashMap<i64, (&'static str, i64)>>,
    ringing: RefCell<HashMap<i64, bool>>,
    rtsp: Cell<bool>,
    /// The sirens Breezone set off, and when: the camera does not say whether one sounds.
    sirens: RefCell<HashMap<i64, i64>>,
    /// Makes each picture asked a new one (no cache on the way).
    nonce: Cell<u32>,
}

/// A JSON request to a camera (its own certificate accepted).
fn post(url: &str, body: &Value) -> Result<Value> {
    let answer = host::request_insecure("POST", url, &[("Content-Type", "application/json")], Some(body.to_string().as_bytes()), 10_000)?;
    answer.json()
}

/// The port of the Reolink app, always open.
const APP_PORT: u16 = 9000;
/// The app's first message, asking how to log in (no account is given), and how its answer starts.
const APP_HELLO: [u8; 20] = [0xF0, 0xDE, 0xBC, 0x0A, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x12, 0xDC, 0x14, 0x65];
const APP_MAGIC: &[u8] = &[0xF0, 0xDE, 0xBC, 0x0A];

/// The app's search: the question's port, and the one every device answers to, whoever asked.
const SEARCH_PORT: u16 = 2000;
const SEARCH_ANSWER_PORT: u16 = 3000;
const SEARCH_HELLO: [u8; 4] = [0xAA, 0xAA, 0, 0];
/// The answers of other devices, searched at the same time, passed over at most.
const OTHERS_AT_MOST: usize = 32;

/// Whether `host` answers as a Reolink on the port of the app.
fn answers_the_app(host_: &str) -> bool {
    host::exchange(&format!("tcp://{host_}:{APP_PORT}"), &APP_HELLO, ReadUntil::Bytes(APP_HELLO.len() as u32), 3_000).is_ok_and(|a| a.starts_with(APP_MAGIC))
}

/// What a device says of itself to the app's search.
#[derive(Debug, Clone, Default, PartialEq)]
struct Announce {
    name: Option<String>,
    mac: Option<String>,
    hub: bool,
}

fn announce(data: &[u8]) -> Announce {
    let text = |from: usize, len: usize| {
        let field = data.get(from..from + len)?.split(|b| *b == 0).next()?;
        Some(String::from_utf8_lossy(field).trim().to_string()).filter(|t| !t.is_empty())
    };
    Announce { name: text(132, 32), mac: text(164, 18).map(|m| m.to_lowercase()).filter(|m| m.len() == 17), hub: text(260, 32).is_some_and(|k| k.eq_ignore_ascii_case("homehub")) }
}

/// The answer of `host` to the app's search; none when the port is taken or out of reach (a
/// container on Docker's own network): it is then found without its name.
fn search(host_: &str) -> Option<Announce> {
    let ip: std::net::Ipv4Addr = host_.parse().ok()?;
    let answers = host::listen_udp(SEARCH_ANSWER_PORT).ok()?;
    let asked = host::udp(&format!("udp://{ip}:{SEARCH_PORT}")).ok();
    let sent = asked.is_some_and(|s| host::send(s, &SEARCH_HELLO).is_ok());
    let mut said = None;
    for _ in 0..if sent { OTHERS_AT_MOST } else { 0 } {
        let Ok(datagram) = host::receive(answers, 1_500) else { break };
        if let Some((_, data)) = host::heard(&datagram).filter(|(from, _)| *from == ip) {
            said = Some(announce(data));
            break;
        }
    }
    asked.into_iter().chain([answers]).for_each(host::unsubscribe);
    said
}

/// Whether an answer says « please log in first »: the token ran out.
fn session_over(answer: &Value) -> bool {
    answer["code"].as_i64() == Some(1) && answer["error"]["rspCode"].as_i64() == Some(-6)
}

/// A place of a hub or recorder no camera is connected to: it is listed all the same, offline,
/// with neither a name nor an identifier. A camera switched off keeps them.
fn empty_place(status: &Value) -> bool {
    status["online"].as_i64() == Some(0) && ["name", "uid"].iter().all(|k| status[*k].as_str().unwrap_or("").is_empty())
}

/// The serial number that tells a device apart: a Home Hub gives only zeros.
fn serial(info: &Value) -> Option<String> {
    info["serial"].as_str().filter(|s| s.chars().any(|c| c != '0')).map(str::to_string)
}

impl Reolink {
    /// The bases to try: the one given, else HTTPS then HTTP.
    fn bases(&self) -> Vec<String> {
        if self.host.starts_with("http") {
            vec![self.host.clone()]
        } else {
            vec![format!("https://{}", self.host), format!("http://{}", self.host)]
        }
    }

    fn login(&self) -> Result<(String, String)> {
        if self.password.is_empty() {
            return Err(Error::Invalid("Reolink : le mot de passe de la caméra est requis".into()));
        }
        let body = json!([{"cmd": "Login", "param": {"User": {"Version": "0", "userName": self.user, "password": self.password}}}]);
        let mut last_error = None;
        for base in self.bases() {
            let v = match post(&format!("{base}/cgi-bin/api.cgi?cmd=Login"), &body) {
                Ok(v) => v,
                Err(e) => {
                    last_error = Some(e);
                    continue;
                }
            };
            let first = &v[0];
            if first["code"].as_i64() == Some(0) {
                let token = first["value"]["Token"]["name"].as_str().ok_or_else(|| unreachable("no token"))?.to_string();
                return Ok((base, token));
            }
            let detail = first["error"]["detail"].as_str().unwrap_or("login failed");
            // The account may be right: the sessions left open end by themselves.
            if detail == "max session" {
                return Err(Error::Unreachable("Reolink : trop de connexions ouvertes sur l'appareil, nouvel essai dans quelques minutes".into()));
            }
            return Err(Error::Invalid(format!("Reolink : identifiants refusés ({detail})")));
        }
        if answers_the_app(bare_host(&self.host)) {
            return Err(Error::Unreachable("Reolink : l'accès web de l'appareil est désactivé, activez HTTPS dans ses réglages réseau avancés de l'application Reolink".into()));
        }
        Err(last_error.unwrap_or_else(|| unreachable("no answer")))
    }

    fn session(&self) -> Result<(String, String)> {
        if self.session.borrow().is_none() {
            let s = self.login()?;
            *self.session.borrow_mut() = Some(s);
        }
        Ok(self.session.borrow().clone().unwrap_or_default())
    }

    /// Ends the session, if any: a device keeps few at once, and an abandoned one stays an hour.
    fn logout(&self) {
        let Some((base, token)) = self.session.borrow_mut().take() else { return };
        let _ = post(&format!("{base}/cgi-bin/api.cgi?cmd=Logout&token={token}"), &json!([{"cmd": "Logout", "action": 0, "param": {}}]));
    }

    /// Sends commands at once (logging in, or again when the session is over).
    fn call(&self, commands: Value) -> Result<Vec<Value>> {
        for attempt in 0..2 {
            let (base, token) = self.session()?;
            let cmd = commands[0]["cmd"].as_str().unwrap_or("GetDevInfo");
            let v = post(&format!("{base}/cgi-bin/api.cgi?cmd={cmd}&token={token}"), &commands)?;
            let list = v.as_array().cloned().unwrap_or_default();
            // -6: please log in first (the token ran out).
            let expired = list.iter().any(session_over);
            if expired && attempt == 0 {
                *self.session.borrow_mut() = None;
                continue;
            }
            return Ok(list);
        }
        Err(unreachable("session refused"))
    }

    /// One command that must be accepted.
    fn command(&self, cmd: &str, param: Value) -> Result<Value> {
        let answer = self.call(json!([{"cmd": cmd, "action": 0, "param": param}]))?.into_iter().next().unwrap_or(Value::Null);
        if answer["code"].as_i64() == Some(0) {
            return Ok(answer["value"].clone());
        }
        let detail = answer["error"]["detail"].as_str().unwrap_or("no answer");
        Err(Error::Invalid(format!("Reolink : commande refusée ({detail})")))
    }

    /// What the camera can do. An older one that does not say keeps what it had: its pictures and
    /// its events.
    fn abilities(&self) -> Abilities {
        let ability = self.command("GetAbility", json!({"User": {"userName": self.user}})).map(|v| v["Ability"].clone()).unwrap_or(Value::Null);
        let net = self.command("GetNetPort", json!({}));
        let rtsp = net.is_ok_and(|v| v["NetPort"]["rtspEnable"].as_i64().unwrap_or(1) == 1);
        Abilities { ability, rtsp }
    }

    fn mac(&self) -> Option<String> {
        self.command("GetLocalLink", json!({})).ok()?["LocalLink"]["mac"].as_str().filter(|m| !m.is_empty()).map(str::to_lowercase)
    }

    fn siren(&self, channel: i64, on: bool) -> Result<()> {
        self.command("AudioAlarmPlay", json!({"alarm_mode": "manul", "manual_switch": i32::from(on), "times": 1, "channel": channel}))?;
        if on {
            self.sirens.borrow_mut().insert(channel, host::now());
        } else {
            self.sirens.borrow_mut().remove(&channel);
        }
        Ok(())
    }

    fn load(&self) -> Result<(Value, Vec<Channel>)> {
        let list = self.call(json!([{"cmd": "GetDevInfo", "action": 0, "param": {}}, {"cmd": "GetChannelstatus", "action": 0, "param": {}}]))?;
        let info = list.first().map(|r| r["value"]["DevInfo"].clone()).unwrap_or(Value::Null);
        let model = info["model"].as_str().unwrap_or("Reolink").to_string();
        let doorbell = model.to_lowercase().contains("doorbell") || info["type"].as_str() == Some("BELL");
        let statuses = list.get(1).and_then(|r| r["value"]["status"].as_array().cloned()).unwrap_or_default();
        let mut channels: Vec<Channel> = if statuses.len() > 1 || info["channelNum"].as_i64().unwrap_or(1) > 1 {
            statuses
                .iter()
                .filter(|s| !empty_place(s))
                .filter_map(|s| {
                    let ch = s["channel"].as_i64()?;
                    Some(Channel {
                        channel: ch,
                        name: s["name"].as_str().filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| format!("{model} {}", ch + 1)),
                        online: s["online"].as_i64() != Some(0),
                        doorbell: s["typeInfo"].as_str().is_some_and(|t| t.to_lowercase().contains("doorbell")),
                        ..Channel::default()
                    })
                })
                .collect()
        } else {
            vec![Channel { channel: 0, name: info["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(&model).to_string(), online: true, doorbell, ..Channel::default() }]
        };
        let abilities = self.abilities();
        self.rtsp.set(abilities.rtsp);
        channels.iter_mut().for_each(|c| abilities.give(c));
        *self.channels.borrow_mut() = channels.clone();
        Ok((info, channels))
    }
}

impl Driver for Reolink {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host =
            config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("l'adresse est requise".into()))?.trim_end_matches('/').to_string();
        let user = config["username"].as_str().map(str::trim).filter(|u| !u.is_empty()).unwrap_or("admin").to_string();
        let password = secret.and_then(|v| v["password"].as_str().map(str::to_string)).unwrap_or_default();
        Ok(Reolink {
            host,
            user,
            password,
            session: RefCell::new(None),
            channels: RefCell::new(vec![]),
            last: RefCell::new(HashMap::new()),
            ringing: RefCell::new(HashMap::new()),
            rtsp: Cell::new(false),
            sirens: RefCell::new(HashMap::new()),
            nonce: Cell::new(host::now() as u32),
        })
    }

    fn describe(&self) -> Result<Described> {
        let (info, channels) = self.load()?;
        let devices = channels
            .iter()
            .flat_map(|c| {
                let camera = if c.doorbell {
                    device(c.channel.to_string(), "doorbell", &["camera@1", "button@1"], c.name.clone())
                } else {
                    device(c.channel.to_string(), "camera", &["camera@1"], c.name.clone())
                };
                let light = c.floodlight.then(|| device(format!("{}/light", c.channel), "light", &["light@1"], format!("{} · projecteur", c.name)));
                let siren = c.siren.then(|| device(format!("{}/siren", c.channel), "generic.switch", &["generic.switch@1"], format!("{} · sirène", c.name)));
                [Some(camera), light, siren].into_iter().flatten()
            })
            .collect();
        Ok(Described {
            model: info["model"].as_str().map(|m| if m.starts_with("Reolink") { m.to_string() } else { format!("Reolink {m}") }).unwrap_or_else(|| "Reolink".into()),
            firmware: info["firmVer"].as_str().map(str::to_string),
            devices,
            identity: serial(&info).or_else(|| self.mac()),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let known = self.channels.borrow().clone();
        let channels = if known.is_empty() { self.load()?.1 } else { known };
        let now = host::now();
        let over: Vec<i64> = self.sirens.borrow().iter().filter(|(_, at)| now - **at >= SIREN_AT_MOST_S).map(|(c, _)| *c).collect();
        for c in over {
            if let Err(e) = self.siren(c, false) {
                host::log("warn", &format!("the siren of channel {c} did not stop: {e:?}"));
            }
        }
        let lights: Vec<i64> = channels.iter().filter(|c| c.floodlight).map(|c| c.channel).collect();
        let commands: Vec<Value> = channels
            .iter()
            .flat_map(|c| [json!({"cmd": "GetMdState", "action": 0, "param": {"channel": c.channel}}), json!({"cmd": "GetAiState", "action": 0, "param": {"channel": c.channel}})])
            .chain(lights.iter().map(|c| json!({"cmd": "GetWhiteLed", "action": 0, "param": {"channel": c}})))
            .collect();
        let answers = self.call(Value::Array(commands))?;
        let mut last = self.last.borrow_mut();
        let mut ringing = self.ringing.borrow_mut();
        let mut out = vec![];
        for (i, c) in channels.iter().enumerate() {
            let md = answers.get(2 * i).map(|r| r["value"].clone()).unwrap_or(Value::Null);
            let ai = answers.get(2 * i + 1).map(|r| r["value"].clone()).unwrap_or(Value::Null);
            let s = seen(&md, &ai);
            if let Some(e) = s.event {
                // An event goes on as long as it is seen: its start is kept.
                if last.get(&c.channel).is_none_or(|(k, at)| *k != e || now - at > 60) {
                    last.insert(c.channel, (e, now));
                }
            }
            // A visitor who rings: a press, once per ring.
            let was = ringing.insert(c.channel, s.ring).unwrap_or(false);
            if s.ring && !was {
                last.insert(c.channel, ("ring", now));
                host::pressed(&c.channel.to_string(), 1, "single");
            }
            let mut st = Map::new();
            st.insert("online".into(), json!(c.online));
            st.insert("motion".into(), json!(s.motion));
            if let Some((k, at)) = last.get(&c.channel) {
                st.insert("last_event".into(), json!(k));
                st.insert("last_event_at".into(), json!(at));
            }
            // The picture is that of now: a new one every minute.
            st.insert("image_at".into(), json!(now - now % 60));
            if c.doorbell {
                st.insert("buttons".into(), json!(1));
            }
            st.insert("live".into(), json!(self.rtsp.get() && c.online && !c.battery));
            out.push((c.channel.to_string(), st));
            if c.siren {
                out.push((format!("{}/siren", c.channel), State::from_iter([("on".to_string(), json!(self.sirens.borrow().contains_key(&c.channel)))])));
            }
        }
        for (i, channel) in lights.iter().enumerate() {
            let led = answers.get(2 * channels.len() + i).map(|r| r["value"]["WhiteLed"].clone()).unwrap_or(Value::Null);
            let Some(on) = led["state"].as_i64() else { continue };
            let mut st = Map::new();
            st.insert("on".into(), json!(on == 1));
            if let Some(b) = led["bright"].as_i64() {
                st.insert("brightness".into(), json!(b.clamp(0, 100)));
            }
            out.push((format!("{channel}/light"), st));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let on = params.get("on").and_then(Value::as_bool);
        match (part(reference)?, trait_name, action) {
            ((channel, "light"), "light", "set") => {
                let brightness = params.get("brightness").and_then(Value::as_i64);
                if on.is_none() && brightness.is_none() {
                    return Err(Error::Unsupported("a Reolink floodlight has no colour".into()));
                }
                let mut led = json!({"channel": channel, "state": i32::from(on.unwrap_or(true))});
                if let Some(b) = brightness {
                    led["bright"] = json!(b);
                }
                self.command("SetWhiteLed", json!({"WhiteLed": led})).map(|_| ())
            }
            ((channel, "siren"), "generic.switch", "set") => self.siren(channel, on.unwrap_or(false)),
            _ => Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
    }

    fn live_stream(config: Value, secret: Option<Value>, reference: &str) -> Result<Value> {
        let source = Reolink::open(config, secret)?;
        let (channel, "") = part(reference)? else { return Err(Error::Unsupported("not a camera".into())) };
        let found = (|| {
            let (_, channels) = source.load()?;
            let camera = channels.iter().find(|c| c.channel == channel).ok_or_else(|| Error::Invalid(format!("{reference}: unknown camera")))?;
            if camera.battery {
                return Err(Error::Unsupported("a camera on battery streams to its app only".into()));
            }
            let net = source.command("GetNetPort", json!({}))?;
            if net["NetPort"]["rtspEnable"].as_i64() == Some(0) {
                return Err(Error::Unsupported("RTSP is off on the camera".into()));
            }
            let port = net["NetPort"]["rtspPort"].as_i64().unwrap_or(554);
            let ask = |cmd: &str| source.command(cmd, json!({"channel": channel})).unwrap_or(Value::Null);
            let h265_main = source.abilities().has(channel, &["mainEncType"]);
            let path = stream_path(channel, &ask("GetEnc"), &ask("GetRtspUrl"), h265_main);
            Ok(json!({"url": format!("rtsp://{}:{port}/{path}", bare_host(&source.host)), "username": source.user, "password": source.password}))
        })();
        // This session served only to ask.
        source.logout();
        found
    }

    fn picture(&self, reference: &str) -> Result<Picture> {
        let (channel, "") = part(reference)? else { return Err(Error::Unsupported("not a camera".into())) };
        for attempt in 0..2 {
            let (base, token) = self.session()?;
            let rs = self.nonce.get().wrapping_mul(1_103_515_245).wrapping_add(12_345);
            self.nonce.set(rs);
            let answer = host::request_insecure("GET", &format!("{base}/cgi-bin/api.cgi?cmd=Snap&channel={channel}&rs={rs:x}&token={token}"), &[], None, 10_000)?;
            let image = answer.headers.iter().any(|h| h.name.eq_ignore_ascii_case("content-type") && h.value.starts_with("image/"));
            if image || answer.body.starts_with(b"\xff\xd8") {
                return Ok(Picture { data: answer.body, media_type: "image/jpeg".into() });
            }
            // A JSON answer: the session is over, or the camera refuses (it is off).
            let over = answer.json().is_ok_and(|v| session_over(&v[0]));
            if !over || attempt > 0 {
                break;
            }
            *self.session.borrow_mut() = None;
        }
        Err(unreachable("no picture"))
    }

    fn close(&self) {
        self.logout();
    }

    fn diagnostic(&self) -> Result<Value> {
        let (mut info, channels) = self.load()?;
        if let Some(o) = info.as_object_mut() {
            o.remove("serial");
            o.remove("name");
        }
        Ok(json!({ "device": info, "channels": channels.len(),
            "rtsp": self.rtsp.get(),
            "floodlights": channels.iter().filter(|c| c.floodlight).count(),
            "sirens": channels.iter().filter(|c| c.siren).count(),
        }))
    }

    /// A Reolink camera or NVR on `host`: it answers the app, or its API does, asking to log in.
    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let app = answers_the_app(host_);
        let web = Self::probe(host_).is_some();
        if !app && !web {
            return None;
        }
        let said = if app { search(host_).unwrap_or_default() } else { Announce::default() };
        let todo = if web { "identifiant et mot de passe de la caméra" } else { "activez d'abord HTTPS dans l'application Reolink" };
        let note = said.name.map_or_else(|| todo.to_string(), |n| format!("« {n} » · {todo}"));
        Some(Found { model: if said.hub { "Reolink Home Hub" } else { "Reolink" }.into(), note: Some(note), mac: said.mac, ..Found::default() })
    }

    fn probe(host_: &str) -> Option<String> {
        let ask = json!([{"cmd": "GetDevInfo", "action": 0, "param": {"channel": 0}}]);
        for base in [format!("https://{host_}"), format!("http://{host_}")] {
            if post(&format!("{base}/cgi-bin/api.cgi?cmd=GetDevInfo"), &ask).is_ok_and(|v| v[0]["cmd"] == "GetDevInfo") {
                return Some("Reolink".into());
            }
        }
        None
    }
}

module!(Reolink);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    const MANIFEST: &str = include_str!("../manifest.json");

    #[test]
    fn what_a_camera_sees() {
        assert_eq!(seen(&json!({"state": 0}), &json!({"people": {"alarm_state": 0}})), Seen::default());
        let s = seen(&json!({"state": 1}), &json!({"people": {"alarm_state": 1, "support": 1}, "vehicle": {"alarm_state": 0}}));
        assert_eq!((s.motion, s.event, s.ring), (true, Some("person"), false));
        assert_eq!(seen(&json!({"state": 1}), &json!({})).event, Some("motion"));
        assert!(seen(&json!({"state": 0}), &json!({"visitor": {"alarm_state": 1}})).ring);
    }

    fn doorbell(ring: bool) {
        testing::answer_json("POST", "cmd=Login", &json!([{"code": 0, "value": {"Token": {"name": "tok", "leaseTime": 3600}}}]));
        testing::answer_json(
            "POST",
            "cmd=GetDevInfo&token=tok",
            &json!([{"code": 0, "value": {"DevInfo": {"model": "Reolink Video Doorbell PoE", "type": "BELL", "firmVer": "v3.0", "serial": "S1", "name": "Entrée", "channelNum": 1}}},
                    {"code": 0, "value": {"status": []}}]),
        );
        testing::answer_json(
            "POST",
            "cmd=GetMdState&token=tok",
            &json!([{"code": 0, "value": {"state": 1}}, {"code": 0, "value": {"people": {"alarm_state": 1}, "visitor": {"alarm_state": i32::from(ring)}}}]),
        );
    }

    #[test]
    fn a_doorbell_that_rings_presses_once() {
        testing::reset();
        doorbell(false);
        let r: Reolink = testing::open(json!({"host": "192.168.1.50"}), Some(json!({"password": "pw"})));
        let s = testing::check(&r, MANIFEST);
        assert_eq!((s["0"]["motion"].clone(), s["0"]["last_event"].clone(), s["0"]["buttons"].clone()), (json!(true), json!("person"), json!(1)));
        assert!(testing::requests()[0].starts_with("POST https://192.168.1.50/cgi-bin/api.cgi?cmd=Login"));
        doorbell(true);
        r.read().unwrap();
        r.read().unwrap();
        assert_eq!(testing::presses(), [("0".to_string(), 1, "single".to_string())], "one press per ring");
    }

    #[test]
    fn a_picture_and_a_refused_password() {
        testing::reset();
        doorbell(false);
        testing::answer("GET", "cmd=Snap", 200, b"\xff\xd8\xff\xe0jpeg".to_vec());
        let r: Reolink = testing::open(json!({"host": "192.168.1.50"}), Some(json!({"password": "pw"})));
        let p = r.picture("0").unwrap();
        assert_eq!((p.media_type.as_str(), p.data.len()), ("image/jpeg", 8));
        let none: Reolink = testing::open(json!({"host": "192.168.1.50"}), None);
        assert!(matches!(none.read(), Err(Error::Invalid(m)) if m.contains("mot de passe")));
        testing::answer_json("POST", "cmd=Login", &json!([{"code": 1, "error": {"detail": "login failed", "rspCode": -7}}]));
        let wrong: Reolink = testing::open(json!({"host": "192.168.1.51"}), Some(json!({"password": "bad"})));
        assert!(matches!(wrong.describe(), Err(Error::Invalid(m)) if m.contains("refusés")));
    }

    /// A camera with a floodlight and a siren, its main stream in `codec`.
    fn spotlight(host: &str, codec: &str, rtsp: i32) {
        testing::answer_json("POST", &format!("{host}/cgi-bin/api.cgi?cmd=Login"), &json!([{"code": 0, "value": {"Token": {"name": "tok", "leaseTime": 3600}}}]));
        let answer = |cmd: &str, body: Value| testing::answer_json("POST", &format!("{host}/cgi-bin/api.cgi?cmd={cmd}&token=tok"), &body);
        answer(
            "GetDevInfo",
            json!([{"code": 0, "value": {"DevInfo": {"model": "RLC-811A", "type": "IPC", "serial": host, "name": "Allée", "channelNum": 1}}}, {"code": 0, "value": {"status": []}}]),
        );
        answer(
            "GetAbility",
            json!([{"code": 0, "value": {"Ability": {"abilityChn": [{"floodLight": {"permit": 6, "ver": 1}, "supportAudioAlarm": {"permit": 6, "ver": 1}, "battery": {"permit": 0, "ver": 0}}]}}}]),
        );
        answer("GetNetPort", json!([{"code": 0, "value": {"NetPort": {"rtspEnable": rtsp, "rtspPort": 8554}}}]));
        answer("GetEnc", json!([{"code": 0, "value": {"Enc": {"channel": 0, "mainStream": {"vType": codec}, "subStream": {"vType": "h264"}}}}]));
        answer(
            "GetMdState",
            json!([{"code": 0, "value": {"state": 0}}, {"code": 0, "value": {}}, {"code": 0, "value": {"WhiteLed": {"channel": 0, "state": 1, "bright": 80, "mode": 1}}}]),
        );
        for cmd in ["SetWhiteLed", "AudioAlarmPlay", "Logout"] {
            answer(cmd, json!([{"code": 0, "value": {"rspCode": 200}}]));
        }
    }

    fn params(v: Value) -> State {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn a_floodlight_and_a_siren() {
        testing::reset();
        testing::set_now(1_000_000);
        spotlight("192.168.1.52", "h264", 1);
        let r: Reolink = testing::open(json!({"host": "192.168.1.52"}), Some(json!({"password": "pw"})));
        let s = testing::check(&r, MANIFEST);
        assert_eq!((s["0"]["live"].clone(), s["0/light"]["on"].clone(), s["0/light"]["brightness"].clone()), (json!(true), json!(true), json!(80)));
        assert_eq!(s["0/siren"]["on"], json!(false));
        r.act("0/light", "light", "set", &params(json!({"on": false}))).unwrap();
        r.act("0/siren", "generic.switch", "set", &params(json!({"on": true}))).unwrap();
        let siren = |r: &Reolink| r.read().unwrap().into_iter().find(|(k, _)| k == "0/siren").unwrap().1["on"].clone();
        assert_eq!(siren(&r), json!(true));
        testing::set_now(1_000_000 + SIREN_AT_MOST_S);
        assert_eq!(siren(&r), json!(false), "a siren forgotten stops by itself");
        assert_eq!(testing::requests().iter().filter(|q| q.contains("cmd=AudioAlarmPlay")).count(), 2);
        assert!(matches!(r.act("0", "camera", "set", &params(json!({}))), Err(Error::Unsupported(_))));
        assert!(r.picture("0/light").is_err());
    }

    #[test]
    fn a_refused_command_is_told() {
        testing::reset();
        spotlight("192.168.1.52", "h264", 1);
        testing::answer_json("POST", "cmd=SetWhiteLed", &json!([{"code": 1, "error": {"detail": "ability error", "rspCode": -26}}]));
        let r: Reolink = testing::open(json!({"host": "192.168.1.52"}), Some(json!({"password": "pw"})));
        assert!(matches!(r.act("0/light", "light", "set", &params(json!({"on": true}))), Err(Error::Invalid(m)) if m.contains("ability error")));
    }

    #[test]
    fn the_live_video_of_this_camera_only() {
        testing::reset();
        spotlight("192.168.1.52", "h264", 1);
        spotlight("192.168.1.53", "h265", 1);
        spotlight("192.168.1.54", "h264", 0);
        let live = |host: &str, pw: &str, r: &str| Reolink::live_stream(json!({"host": host, "username": "viewer"}), Some(json!({"password": pw})), r);
        assert_eq!(live("192.168.1.52", "one", "0").unwrap(), json!({"url": "rtsp://192.168.1.52:8554/h264Preview_01_main", "username": "viewer", "password": "one"}));
        assert!(testing::requests().last().unwrap().contains("cmd=Logout"));
        // Another installation's camera: its own address and password; H.265 gives the sub-stream.
        assert_eq!(live("http://192.168.1.53", "two", "0").unwrap(), json!({"url": "rtsp://192.168.1.53:8554/h264Preview_01_sub", "username": "viewer", "password": "two"}));
        assert!(matches!(live("192.168.1.54", "pw", "0"), Err(Error::Unsupported(_))), "RTSP is off");
        assert!(live("192.168.1.52", "one", "3").is_err(), "a channel it does not have");
        assert!(live("192.168.1.52", "one", "0/light").is_err());
    }

    /// The answer of a device to the app's search, as a Home Hub Pro gives it (388 bytes).
    fn said(ip: [u8; 4], name: &str, mac: &str, kind: &str) -> Vec<u8> {
        let mut d = vec![0u8; 388];
        for (at, text) in [(132, name), (164, mac), (260, kind)] {
            d[at..at + text.len()].copy_from_slice(text.as_bytes());
        }
        [&ip[..], &d].concat()
    }

    /// A Home Hub with a camera on, one switched off and an empty place.
    fn hub() {
        testing::answer_json("POST", "cmd=Login", &json!([{"code": 0, "value": {"Token": {"name": "tok", "leaseTime": 3600}}}]));
        testing::answer_json(
            "POST",
            "cmd=GetDevInfo&token=tok",
            &json!([{"code": 0, "value": {"DevInfo": {"model": "Reolink Home Hub Pro", "type": "HOMEHUB", "firmVer": "v3.3", "serial": "00000000000000", "name": "Hub", "channelNum": 24}}},
                    {"code": 0, "value": {"count": 3, "status": [
                        {"channel": 0, "name": "Terrasse", "online": 1, "typeInfo": "E1 Outdoor S", "uid": "A1"},
                        {"channel": 1, "name": "Garage", "online": 0, "typeInfo": "", "uid": "A2"},
                        {"channel": 2, "name": "", "online": 0, "typeInfo": "", "uid": ""}]}}]),
        );
        testing::answer_json("POST", "cmd=GetLocalLink&token=tok", &json!([{"code": 0, "value": {"LocalLink": {"mac": "EC:71:DB:00:00:01"}}}]));
        testing::answer_json("POST", "cmd=Logout&token=tok", &json!([{"code": 0, "value": {"rspCode": 200}}]));
    }

    #[test]
    fn a_hub_gives_its_cameras_not_its_empty_places() {
        testing::reset();
        hub();
        let r: Reolink = testing::open(json!({"host": "192.168.1.60"}), Some(json!({"password": "pw"})));
        let d = r.describe().unwrap();
        assert_eq!(d.devices.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["Terrasse", "Garage"], "one switched off is kept");
        assert_eq!((d.model.as_str(), d.identity.as_deref()), ("Reolink Home Hub Pro", Some("ec:71:db:00:00:01")));
    }

    #[test]
    fn no_session_is_left_open() {
        testing::reset();
        hub();
        let r: Reolink = testing::open(json!({"host": "192.168.1.60"}), Some(json!({"password": "pw"})));
        let asked = |what: &str| testing::requests().iter().filter(|q| q.contains(what)).count();
        // A camera that is off refuses its picture: the session is still good.
        testing::answer_json("GET", "cmd=Snap", &json!([{"cmd": "Snap", "code": 1, "error": {"detail": "snap failed", "rspCode": -9}}]));
        assert!(r.picture("1").is_err() && r.picture("1").is_err());
        assert_eq!(asked("cmd=Login"), 1);
        r.close();
        r.close();
        assert_eq!(asked("cmd=Logout"), 1);
        testing::answer_json("POST", "cmd=Login", &json!([{"code": 1, "error": {"detail": "max session", "rspCode": -5}}]));
        assert!(matches!(r.describe(), Err(Error::Unreachable(m)) if m.contains("trop de connexions")), "the account is not at fault");
    }

    #[test]
    fn found_with_its_web_access_off() {
        testing::reset();
        testing::answer_exchange("192.168.1.60:9000", [APP_MAGIC, &[0; 16]].concat());
        testing::incoming(1, said([192, 168, 1, 61], "Terrasse", "EC:71:DB:00:00:02", ""));
        testing::incoming(1, said([192, 168, 1, 60], "Garage", "EC:71:DB:00:00:01", "homehub"));
        let f = Reolink::identify("192.168.1.60", None).unwrap();
        assert_eq!((f.model.as_str(), f.mac.as_deref()), ("Reolink Home Hub", Some("ec:71:db:00:00:01")));
        assert_eq!(f.note.as_deref(), Some("« Garage » · activez d'abord HTTPS dans l'application Reolink"), "its own name, not its neighbour's");
        // Added all the same: what to do is told.
        let r: Reolink = testing::open(json!({"host": "192.168.1.60"}), Some(json!({"password": "pw"})));
        assert!(matches!(r.describe(), Err(Error::Unreachable(m)) if m.contains("activez HTTPS")));
    }

    #[test]
    fn found_without_an_answer_to_the_search() {
        testing::reset();
        testing::answer_exchange("192.168.1.60:9000", [APP_MAGIC, &[0; 16]].concat());
        testing::answer_json("POST", "192.168.1.60/cgi-bin/api.cgi?cmd=GetDevInfo", &json!([{"cmd": "GetDevInfo", "code": 1}]));
        let f = Reolink::identify("192.168.1.60", None).unwrap();
        assert_eq!((f.model.as_str(), f.note.as_deref()), ("Reolink", Some("identifiant et mot de passe de la caméra")));
        // Something else on port 9000.
        testing::answer_exchange("192.168.1.70:9000", b"HTTP/1.1 400 Bad Request".to_vec());
        assert_eq!(Reolink::identify("192.168.1.70", None), None);
        assert_eq!(announce(&[0; 10]), Announce::default(), "a short answer");
    }

    #[test]
    fn the_path_a_camera_gives() {
        let urls = json!({"rtspUrl": {"channel": 2, "mainStream": "rtsp://10.0.0.9:554/Preview_03_main", "subStream": "rtsp://10.0.0.9:554/Preview_03_sub"}});
        assert_eq!(stream_path(2, &json!({"Enc": {"mainStream": {"vType": "h264"}}}), &urls, false), "Preview_03_main");
        assert_eq!(stream_path(2, &Value::Null, &urls, true), "Preview_03_sub");
        assert_eq!(stream_path(9, &Value::Null, &Value::Null, false), "h264Preview_10_main");
        assert_eq!((bare_host("https://cam.local:444/"), bare_host("192.168.1.5")), ("cam.local", "192.168.1.5"));
    }
}
