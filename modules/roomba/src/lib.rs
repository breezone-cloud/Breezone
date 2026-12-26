//! iRobot's Roomba vacuums and Braava mops, driven on the local network.
//!
//! The account (the iRobot app's e-mail and password) gives once each robot's id (`blid`), name
//! and local password: the endpoints of the country, a login at Gigya, then `/v2/login`. The
//! account's password is not kept.
//!
//! A robot answers `irobotmcs` on UDP 5678 with its id and address. It is a small MQTT server on
//! port 8883 over TLS, which pushes its state (`state.reported`, only what changed) and takes
//! commands on `cmd`. Older ones only speak a TLS that Breezone no longer does: [`tls`] does it.
//!
//! A robot takes ONE local connection: while Breezone has it, the iRobot app goes by the cloud.

mod mqtt;
pub mod tls;

use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Map, Result, Service, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use tls::Tls;

const DISCOVERY: &str = "https://disc-prod.iot.irobotapi.com/v1/discover/endpoints";
const DEFAULT_BASE: &str = "https://unauth2.prod.iot.irobotapi.com";
const APP_ID: &str = "ANDROID-C7FB240E-DF34-42D7-AE4E-A8C17079A294";
const TIMEOUT_MS: u32 = 15_000;
const PORT: u16 = 8883;
const FIND_PORT: u16 = 5678;
const FIND: &[u8] = b"irobotmcs";
/// What the robots announce themselves as, by mDNS.
const MDNS: &str = "_amzn-alexa._tcp";
pub const TRAIT: &str = "vacuum";

const KEEP_ALIVE_S: u16 = 60;
/// Nothing sent for this long: a ping, for the robot to keep the connection.
const PING_S: i64 = 20;
/// Nothing heard for this long, pings included: the robot is gone.
const SILENT_S: i64 = 90;
const ANSWER_MS: u32 = 5_000;
/// Before a robot that failed is tried again; much later when it refuses the password.
const RETRY_S: i64 = 60;
const REFUSED_S: i64 = 15 * 60;
/// Between two calls for the robots not found yet.
const FIND_S: i64 = 60;

fn random(b: &mut [u8]) -> Result<()> {
    getrandom::fill(b).map_err(|_| Error::Unreachable("no random numbers".into()))
}

/// The RSA key of a certificate, read by Breezone.
fn key_of(der: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    host::rsa_key(&format!("-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n", STANDARD.encode(der)))
}

// ---------------------------------------------------------------- account

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn text(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// A request to iRobot or Gigya, and its JSON. The addresses the discovery gives are only followed
/// to their hosts: the manifest allows no other.
fn call(method: &str, url: &str, kind: &str, body: Option<&str>) -> Result<(u16, Value)> {
    let h: &[(&str, &str)] = if body.is_some() { &[("Content-Type", kind)] } else { &[] };
    let a = host::request(method, url, h, body.map(str::as_bytes), TIMEOUT_MS)?;
    Ok((a.status, serde_json::from_slice(&a.body).unwrap_or(Value::Null)))
}

/// The robots of an account, by id: name, local password, model.
fn robots_of_account(email: &str, password: &str, country: &str) -> Result<Map<String, Value>> {
    let (status, found) = call("GET", &format!("{DISCOVERY}?country_code={country}"), "", None)?;
    let key = text(&found["gigya"]["api_key"]).ok_or_else(|| Error::Unreachable(format!("iRobot : HTTP {status} pour ses serveurs")))?;
    let center = text(&found["gigya"]["datacenter_domain"]).unwrap_or_else(|| "us1.gigya.com".into());
    // The last deployment is the current one.
    let base = found["deployments"]
        .as_object()
        .and_then(|d| d.iter().max_by(|a, b| a.0.cmp(b.0)).and_then(|(_, v)| text(&v["httpBase"])))
        .or_else(|| text(&found["httpBase"]))
        .unwrap_or_else(|| DEFAULT_BASE.into());

    let form = [("apiKey", key.as_str()), ("targetenv", "mobile"), ("loginID", email), ("password", password), ("format", "json"), ("targetEnv", "mobile")];
    let form = form.iter().map(|(k, v)| format!("{k}={}", url_encode(v))).collect::<Vec<_>>().join("&");
    let (status, g) = call("POST", &format!("https://accounts.{center}/accounts.login"), "application/x-www-form-urlencoded", Some(&form))?;
    let code = g["errorCode"].as_i64();
    if matches!(status, 401 | 403) || g["statusCode"] == 403 || code == Some(403042) {
        return Err(Error::Invalid("iRobot refuse l'e-mail ou le mot de passe".into()));
    }
    let (Some(0), Some(uid), Some(signature), Some(timestamp)) = (code, text(&g["UID"]), text(&g["UIDSignature"]), text(&g["signatureTimestamp"])) else {
        return Err(Error::Unreachable(format!("iRobot : connexion impossible (erreur {})", code.unwrap_or(i64::from(status)))));
    };
    let body = json!({"app_id": APP_ID, "assume_robot_ownership": 0, "gigya": {"signature": signature, "timestamp": timestamp, "uid": uid}}).to_string();
    let (status, v) = call("POST", &format!("{}/v2/login", base.trim_end_matches('/')), "application/json", Some(&body))?;
    let robots = v["robots"].as_object().ok_or_else(|| Error::Unreachable(format!("iRobot : HTTP {status} pour les robots")))?;
    Ok(robots
        .iter()
        .filter_map(|(blid, r)| {
            Some((blid.clone(), json!({"name": text(&r["name"]).unwrap_or_else(|| "Roomba".into()), "password": text(&r["password"])?, "model": text(&r["sku"])})))
        })
        .collect())
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        let a = host::account("roomba")?;
        let email = text(&a["email"]).ok_or_else(|| Error::Invalid("l'e-mail du compte iRobot est requis".into()))?;
        let Some(password) = a["password"].as_str().filter(|p| !p.is_empty()) else {
            // Not kept: the robots read when it was typed are enough.
            return match a["devices"].as_object().is_some_and(|d| !d.is_empty()) && a["email_used"].as_str() == Some(&email) {
                true => Ok(()),
                false => Err(Error::Invalid("le mot de passe du compte iRobot est requis".into())),
            };
        };
        let country = text(&a["country"]).filter(|c| c.len() == 2 && c.bytes().all(|b| b.is_ascii_alphabetic())).unwrap_or_else(|| "FR".into()).to_uppercase();
        let robots = robots_of_account(&email, password, &country)?;
        if robots.is_empty() {
            return Err(Error::Invalid("aucun robot dans ce compte iRobot".into()));
        }
        let names: Vec<Value> = robots.values().map(|r| r["name"].clone()).collect();
        host::account_update(&json!({"password": null, "email_used": email, "devices": robots, "shown": {"devices": names}}))
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

// ---------------------------------------------------------------- state

/// Adds what changed to the state known.
pub fn merge(known: &mut Value, delta: &Value) {
    match (known, delta) {
        (Value::Object(k), Value::Object(d)) => {
            for (name, v) in d {
                merge(k.entry(name.clone()).or_insert(Value::Null), v);
            }
        }
        (k, d) => *k = d.clone(),
    }
}

/// The status of the trait, from the mission of the robot.
pub fn status_of(mission: &Value) -> &'static str {
    let in_mission = mission["cycle"].as_str().is_some_and(|c| !c.is_empty() && c != "none");
    let failed = mission["error"].as_i64().unwrap_or(0) != 0;
    match mission["phase"].as_str().unwrap_or_default() {
        "stuck" | "chargingerror" => "error",
        "run" | "new" | "resume" | "spot" | "train" => "cleaning",
        "hmMidMsn" | "hmPostMsn" | "hmUsrDock" | "dock" | "dockend" => "returning",
        "charge" | "recharge" | "evac" | "refill" | "completed" => "docked",
        "stop" | "pause" | "" if failed => "error",
        "pause" => "paused",
        "stop" if in_mission => "paused",
        _ => "idle",
    }
}

/// An error code of the robot, as a value of the trait.
pub fn error_of(code: i64) -> &'static str {
    match code {
        1 | 3 | 13 => "wheels_suspended",
        2 => "main_brush_jammed",
        4 | 5 => "wheels_jammed",
        6 | 12 => "cliff_sensor",
        9 => "bumper_stuck",
        14 => "no_dustbin",
        17 | 33 | 48 | 1009 => "trapped",
        37 => "no_water_tank",
        46 => "low_battery",
        102..=105 | 112 | 116 | 119 | 121 | 122 => "charging_error",
        1000 | 1001 => "side_brush_jammed",
        _ => "other",
    }
}

/// The state of the trait; `None` until the robot said what it does.
pub fn state_of(reported: &Value) -> Option<State> {
    let mission = reported.get("cleanMissionStatus").filter(|m| m.is_object())?;
    let mut out = Map::new();
    let status = status_of(mission);
    out.insert("status".into(), json!(status));
    if let Some(b) = reported["batPct"].as_i64() {
        out.insert("battery".into(), json!(b.clamp(0, 100)));
    }
    if let Some(e) = mission["error"].as_i64().filter(|e| *e != 0) {
        out.insert("error".into(), json!(error_of(e)));
        out.insert("error_code".into(), json!(e));
    }
    if let Some(a) = mission["sqft"].as_f64() {
        out.insert("area".into(), json!((a * 0.929_030_4).round() / 10.0));
    }
    // Some robots only give when the mission began.
    let minutes = mission["mssnM"].as_i64().filter(|m| *m > 0).or_else(|| {
        let began = mission["mssnStrtTm"].as_i64().filter(|t| *t > 0)?;
        (status == "cleaning").then_some((host::now() - began) / 60)
    });
    if let Some(m) = minutes.or_else(|| mission["mssnM"].as_i64()).filter(|m| (0..=24 * 60).contains(m)) {
        out.insert("duration".into(), json!(m));
    }
    Some(out)
}

/// What the app sends for an action of the trait.
pub fn command_of(action: &str, status: &str) -> Result<&'static str> {
    Ok(match action {
        "start" if status == "paused" => "resume",
        "start" => "start",
        "pause" => "pause",
        "stop" => "stop",
        "dock" => "dock",
        "locate" => "find",
        _ => return Err(Error::Unsupported(format!("{TRAIT}.{action}"))),
    })
}

/// The id and address in the answer of a robot to [`FIND`].
pub fn found(datagram: &[u8]) -> Option<(String, String)> {
    let v: Value = serde_json::from_slice(datagram).ok()?;
    let ip: std::net::Ipv4Addr = v["ip"].as_str()?.parse().ok()?;
    Some((blid_of(v["hostname"].as_str()?)?, ip.to_string()))
}

/// `iRobot-7C4E…` or `Roomba-7C4E…`.
fn blid_of(name: &str) -> Option<String> {
    let (kind, id) = name.split_once('-')?;
    let id: String = id.chars().take_while(char::is_ascii_alphanumeric).collect();
    (["irobot", "roomba"].contains(&kind.to_lowercase().as_str()) && !id.is_empty()).then(|| id.to_uppercase())
}

// ---------------------------------------------------------------- driver

#[derive(Debug, Clone)]
struct Robot {
    blid: String,
    name: String,
    password: String,
}

/// A connection to a robot: MQTT, over the TLS of Breezone or the older one of this module.
struct Link {
    subscription: u32,
    old: Option<Tls>,
    buf: Vec<u8>,
    reported: Value,
    accepted: Option<u8>,
    sent_at: i64,
    heard_at: i64,
}

impl Link {
    fn new(subscription: u32, old: Option<Tls>) -> Link {
        Link { subscription, old, buf: vec![], reported: json!({}), accepted: None, sent_at: host::now(), heard_at: host::now() }
    }

    fn send(&mut self, data: &[u8]) -> Result<()> {
        self.sent_at = host::now();
        match self.old.as_mut() {
            Some(t) => host::send(self.subscription, &t.seal(data)?),
            None => host::send(self.subscription, data),
        }
    }

    /// What the robot sent.
    fn heard(&mut self, bytes: &[u8]) -> Result<()> {
        self.heard_at = host::now();
        match self.old.as_mut() {
            Some(t) => {
                let step = t.feed(bytes)?;
                if !step.send.is_empty() {
                    host::send(self.subscription, &step.send)?;
                }
                self.buf.extend(step.data);
            }
            None => self.buf.extend(bytes),
        }
        while let Some(p) = mqtt::next(&mut self.buf).map_err(|e| Error::Unreachable(e.into()))? {
            match p {
                mqtt::Packet::Connected(c) => self.accepted = Some(c),
                mqtt::Packet::Message { payload, id, .. } => {
                    if let Some(id) = id {
                        self.send(&mqtt::acknowledge(id))?;
                    }
                    let v: Value = serde_json::from_slice(&payload).unwrap_or(Value::Null);
                    if v["state"]["reported"].is_object() {
                        merge(&mut self.reported, &v["state"]["reported"]);
                    }
                }
                mqtt::Packet::Other => {}
            }
        }
        Ok(())
    }

    /// Waits until `done`, or that nothing more comes.
    fn until(&mut self, timeout_ms: u32, done: impl Fn(&Link) -> bool) -> Result<()> {
        for _ in 0..200 {
            if done(self) {
                return Ok(());
            }
            let piece = host::receive(self.subscription, timeout_ms)?;
            self.heard(&piece)?;
        }
        Err(Error::Unreachable("no end to its messages".into()))
    }

    fn status(&self) -> &'static str {
        status_of(&self.reported["cleanMissionStatus"])
    }

    fn command(&mut self, command: &str) -> Result<()> {
        let body = json!({"command": command, "time": host::now(), "initiator": "localApp"}).to_string();
        self.send(&mqtt::publish("cmd", body.as_bytes()))
    }
}

/// Why a robot is not tried for now.
struct Failure {
    until: i64,
    error: Error,
}

pub struct Roomba {
    /// The subscription of the broadcast questions, of mDNS.
    asking: Cell<Option<u32>>,
    watching: Cell<Option<u32>>,
    asked_at: Cell<i64>,
    /// Where each robot answered.
    addresses: RefCell<BTreeMap<String, String>>,
    links: RefCell<BTreeMap<String, Link>>,
    failed: RefCell<BTreeMap<String, Failure>>,
}

impl Roomba {
    fn robots(&self) -> Result<Vec<Robot>> {
        let a = host::account("roomba").map_err(|_| Error::Invalid("connectez le compte iRobot dans Réglages › Comptes et services".into()))?;
        Ok(a["devices"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(blid, r)| Some(Robot { blid: blid.clone(), name: text(&r["name"]).unwrap_or_else(|| "Roomba".into()), password: text(&r["password"])? }))
            .collect())
    }

    fn learn(&self, robots: &[Robot], blid: &str, ip: &str) {
        // Only the robots of this account.
        let Some(r) = robots.iter().find(|r| r.blid.eq_ignore_ascii_case(blid)) else { return };
        if self.addresses.borrow().get(&r.blid).is_some_and(|known| known == ip) {
            return;
        }
        host::store_set(&format!("ip:{}", r.blid), Some(ip.as_bytes()));
        self.addresses.borrow_mut().insert(r.blid.clone(), ip.to_string());
        self.failed.borrow_mut().remove(&r.blid);
        self.drop_link(&r.blid);
    }

    fn drop_link(&self, blid: &str) {
        if let Some(l) = self.links.borrow_mut().remove(blid) {
            host::unsubscribe(l.subscription);
        }
    }

    /// Looks for the robots whose address is not known, or that no longer answer at theirs.
    fn find(&self, robots: &[Robot]) {
        for r in robots {
            let known = self.addresses.borrow().contains_key(&r.blid);
            if let Some(ip) = (!known).then(|| host::store_get(&format!("ip:{}", r.blid))).flatten().and_then(|b| String::from_utf8(b).ok()) {
                self.addresses.borrow_mut().insert(r.blid.clone(), ip);
            }
        }
        if self.watching.get().is_none() {
            self.watching.set(host::watch_mdns(MDNS).ok());
        }
        let missing = robots.iter().any(|r| !self.addresses.borrow().contains_key(&r.blid) || self.failed.borrow().contains_key(&r.blid));
        if !missing || host::now() - self.asked_at.get() < FIND_S {
            return;
        }
        self.asked_at.set(host::now());
        if let Some(old) = self.asking.take() {
            host::unsubscribe(old);
        }
        let asked = host::udp(&format!("udp://255.255.255.255:{FIND_PORT}")).and_then(|s| host::send(s, FIND).map(|_| s));
        match asked {
            Ok(s) => {
                self.asking.set(Some(s));
                // The answers come at once; the late ones through on_message.
                while let Ok(d) = host::receive(s, 1_500) {
                    if let Some((blid, ip)) = found(&d) {
                        self.learn(robots, &blid, &ip);
                    }
                }
            }
            Err(e) => host::log("info", &format!("robots not called ({e:?})")),
        }
        // An address given by hand, when the network does not carry the question.
        let given = host::account("roomba").ok().and_then(|a| text(&a["address"])).unwrap_or_default();
        let given: Vec<&str> = given.split([',', ' ', ';']).filter(|h| !h.is_empty()).collect();
        for h in &given {
            let answer = host::udp(&format!("udp://{h}:{FIND_PORT}")).and_then(|s| {
                let answer = host::send(s, FIND).and_then(|_| host::receive(s, 1_500));
                host::unsubscribe(s);
                answer
            });
            if let Some((blid, _)) = answer.ok().and_then(|d| found(&d)) {
                self.learn(robots, &blid, h);
            } else if let ([r], [h]) = (robots, given.as_slice()) {
                self.learn(robots, &r.blid, h);
            }
        }
    }

    /// A stream to the robot: the TLS of Breezone, or the older one, which is then remembered.
    fn stream(r: &Robot, ip: &str) -> Result<Link> {
        let key = format!("old:{}", r.blid);
        if host::store_get(&key).is_none() {
            match host::subscribe(&format!("tls://{ip}:{PORT}")) {
                Ok(s) => return Ok(Link::new(s, None)),
                // Nobody there: no use in calling again.
                Err(Error::Unreachable(m)) if m == "no answer" => return Err(Error::Unreachable(m)),
                Err(e) => host::log("info", &format!("{}: {e:?}, trying its older TLS", r.blid)),
            }
        }
        let s = host::subscribe(&format!("tcp://{ip}:{PORT}"))?;
        let done = Tls::start(random, key_of).and_then(|(t, hello)| {
            let mut link = Link::new(s, Some(t));
            host::send(s, &hello)?;
            link.until(ANSWER_MS, |l| l.old.as_ref().is_some_and(|t| t.ready))?;
            Ok(link)
        });
        match &done {
            Ok(_) => host::store_set(&key, Some(b"1")),
            Err(_) => {
                host::store_set(&key, None);
                host::unsubscribe(s);
            }
        }
        done
    }

    fn connect(r: &Robot, ip: &str) -> Result<Link> {
        let mut link = Self::stream(r, ip).map_err(|e| {
            host::log("info", &format!("{}: {e:?}", r.blid));
            Error::Unreachable(format!("{} : injoignable sur le réseau local", r.name))
        })?;
        let opened = link.send(&mqtt::connect(&r.blid, &r.password, KEEP_ALIVE_S)).and_then(|_| link.until(ANSWER_MS, |l| l.accepted.is_some()));
        let outcome = match (opened, link.accepted) {
            (Ok(()), Some(0)) => link.send(&mqtt::subscribe("#")),
            (Ok(()), Some(4 | 5)) => Err(Error::Invalid(format!("{} : le robot refuse son mot de passe, connectez à nouveau le compte iRobot", r.name))),
            _ => Err(Error::Unreachable(format!("{} : déjà pris par une autre application du réseau local (le robot n'en accepte qu'une)", r.name))),
        };
        if let Err(e) = outcome {
            host::unsubscribe(link.subscription);
            return Err(e);
        }
        // Its whole state follows, in several messages.
        let _ = link.until(3_000, |l| state_of(&l.reported).is_some() && !l.reported["batPct"].is_null());
        Ok(link)
    }

    /// Opens the connection when there is none, and keeps the one there is.
    fn keep(&self, r: &Robot) -> Result<()> {
        if let Some(l) = self.links.borrow_mut().get_mut(&r.blid) {
            let now = host::now();
            let alive = now - l.heard_at < SILENT_S && (now - l.sent_at < PING_S || l.send(&mqtt::PING).is_ok());
            if alive {
                return Ok(());
            }
        }
        self.drop_link(&r.blid);
        if let Some(f) = self.failed.borrow().get(&r.blid).filter(|f| host::now() < f.until) {
            return Err(f.error.clone());
        }
        let ip = self.addresses.borrow().get(&r.blid).cloned();
        let ip = ip.ok_or_else(|| Error::Unreachable(format!("{} : pas encore trouvé sur le réseau local", r.name)))?;
        match Self::connect(r, &ip) {
            Ok(l) => {
                self.failed.borrow_mut().remove(&r.blid);
                self.links.borrow_mut().insert(r.blid.clone(), l);
                Ok(())
            }
            Err(error) => {
                let wait = if matches!(error, Error::Invalid(_)) { REFUSED_S } else { RETRY_S };
                self.failed.borrow_mut().insert(r.blid.clone(), Failure { until: host::now() + wait, error: error.clone() });
                Err(error)
            }
        }
    }
}

impl Driver for Roomba {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Roomba {
            asking: Cell::new(None),
            watching: Cell::new(None),
            asked_at: Cell::new(0),
            addresses: RefCell::new(BTreeMap::new()),
            links: RefCell::new(BTreeMap::new()),
            failed: RefCell::new(BTreeMap::new()),
        })
    }

    fn describe(&self) -> Result<Described> {
        let devices = self.robots()?.into_iter().map(|r| device(r.blid, TRAIT, &["vacuum@1"], r.name)).collect();
        Ok(Described { model: "iRobot".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let robots = self.robots()?;
        self.find(&robots);
        let (mut out, mut last) = (vec![], None);
        for r in &robots {
            match self.keep(r) {
                Ok(()) => out.extend(self.links.borrow().get(&r.blid).and_then(|l| state_of(&l.reported)).map(|s| (r.blid.clone(), s))),
                Err(e) => {
                    host::log("info", &format!("{}: {e:?}", r.blid));
                    last = Some(e);
                }
            }
        }
        // A robot switched off does not hide the others.
        match last {
            Some(e) if out.is_empty() => Err(e),
            _ => Ok(out),
        }
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        if trait_name != TRAIT {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}")));
        }
        // Only a robot of this account.
        let r = self.robots()?.into_iter().find(|r| r.blid == reference).ok_or_else(|| Error::Invalid(format!("{reference} : inconnu de ce compte")))?;
        self.keep(&r)?;
        let done = {
            let mut links = self.links.borrow_mut();
            let link = links.get_mut(&r.blid).ok_or_else(|| Error::Unreachable(format!("{} : injoignable sur le réseau local", r.name)))?;
            let status = link.status();
            let command = command_of(action, status)?;
            // A robot that cleans goes home only once stopped.
            let stopped = if command == "dock" && status == "cleaning" {
                link.command("pause").map(|_| {
                    let _ = link.until(3_000, |l| l.status() != "cleaning");
                })
            } else {
                Ok(())
            };
            stopped.and_then(|_| link.command(command))
        };
        if done.is_err() {
            self.drop_link(&r.blid);
        }
        done
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if Some(subscription) == self.asking.get() {
            if let Some((blid, ip)) = found(data) {
                self.learn(&self.robots()?, &blid, &ip);
            }
            return Ok(());
        }
        if Some(subscription) == self.watching.get() {
            if let Some((blid, ip)) = host::announced(data).and_then(|a| Some((blid_of(&a.name)?, a.ip.to_string()))) {
                self.learn(&self.robots()?, &blid, &ip);
            }
            return Ok(());
        }
        let mut links = self.links.borrow_mut();
        let Some((blid, link)) = links.iter_mut().find(|(_, l)| l.subscription == subscription) else { return Ok(()) };
        let before = state_of(&link.reported);
        match link.heard(data) {
            Ok(()) => {
                if state_of(&link.reported) != before {
                    host::changed();
                }
                Ok(())
            }
            Err(e) => {
                let blid = blid.clone();
                drop(links);
                self.drop_link(&blid);
                Err(e)
            }
        }
    }

    fn diagnostic(&self) -> Result<Value> {
        let robots = self.robots().unwrap_or_default();
        let links = self.links.borrow();
        let state = |r: &Robot| {
            let l = links.get(&r.blid);
            json!({
                "found": self.addresses.borrow().contains_key(&r.blid),
                "connected": l.is_some(),
                "older_tls": l.is_some_and(|l| l.old.is_some()),
                "model": l.map(|l| l.reported["sku"].clone()),
                "firmware": l.map(|l| l.reported["softwareVer"].clone()),
                "mission": l.map(|l| l.reported["cleanMissionStatus"].clone()),
            })
        };
        Ok(json!({"robots": robots.iter().map(state).collect::<Vec<_>>()}))
    }

    fn close(&self) {
        for (_, mut l) in std::mem::take(&mut *self.links.borrow_mut()) {
            let _ = l.send(&mqtt::DISCONNECT);
            host::unsubscribe(l.subscription);
        }
    }
}

module!(driver: Roomba, service: Account);

#[cfg(test)]
mod tests;
