//! Frigate, the video recorder that recognizes what is on the cameras (docs.frigate.video), on the
//! local network. Its port 8971 asks for a user; its port 5000 does not.
//!
//!   POST {base}/api/login {user, password} → a session (JWT) in a cookie, then sent as `Bearer`
//!   GET  {base}/api/config  → {cameras: {id: {friendly_name?, objects: {track}, zones, detect, record}}, go2rtc: {streams}}
//!   GET  {base}/api/stats   → {cameras: {id: {camera_fps}}, service: {version}}
//!   GET  {base}/api/{camera}/latest.jpg
//!   WS   {base}/ws → {topic, payload}, the topics of its MQTT messages without a broker:
//!     `{camera}/motion` ON|OFF, `{camera or zone}/{object}` how many are seen, `events`,
//!     `{camera}/detect/state` and `{camera}/recordings/state`, `stats` every minute;
//!     `onConnect` asks for `camera_activity`, what is seen right now
//!   RTSP on port 8554: the live video of the cameras it streams again (go2rtc)
//!
//! A camera has its devices: the camera, a presence for each object it looks for, in its picture
//! and in each of its zones, and two switches (detection, recording).

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, serde_json, Described, Driver, Error, Found, Map, Picture, Result, State, Value};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

const TIMEOUT_MS: u32 = 8000;
/// Frigate tells its figures every minute: silent that long, the link is dead.
const SILENT_S: i64 = 180;
/// After a user refused: Frigate blocks who insists.
const WAIT_REFUSED: i64 = 1800;
const WAIT_LINK: i64 = 20;
/// Seconds between two questions on all that is seen.
const ASK_EVERY: i64 = 25;
/// How long a switch has to say its new state.
const CONFIRM_MS: u32 = 2000;

/// The switches of a camera: their part of the reference, their topic, their name.
const SWITCHES: [(&str, &str, &str); 2] = [("detect", "detect", "détection"), ("record", "recordings", "enregistrement")];

/// A camera as Frigate is set up.
#[derive(Debug, Clone, Default, PartialEq)]
struct Camera {
    id: String,
    name: String,
    objects: Vec<String>,
    /// Zone → (its name, the objects looked for there).
    zones: BTreeMap<String, (String, Vec<String>)>,
    /// Its video in go2rtc.
    stream: Option<String>,
    /// Recording is set up: it may be switched.
    records: bool,
}

/// What Frigate said since the link was opened.
#[derive(Debug, Default)]
struct Seen {
    motion: BTreeMap<String, bool>,
    /// (camera or zone, object) → how many.
    counts: BTreeMap<(String, String), u64>,
    /// camera → (what, when).
    last: BTreeMap<String, (String, i64)>,
    /// (camera, topic) → on.
    switches: BTreeMap<(String, String), bool>,
}

pub struct Frigate {
    base: String,
    user: Option<(String, String)>,
    token: RefCell<Option<String>>,
    /// Not signed in again before, after a refusal.
    refused_until: Cell<i64>,
    cameras: RefCell<Vec<Camera>>,
    link: Cell<Option<u32>>,
    heard_at: Cell<i64>,
    opened_at: Cell<i64>,
    asked_at: Cell<i64>,
    seen: RefCell<Seen>,
}

/// `front_door` → « Front door ».
fn spoken(id: &str) -> String {
    let s = id.replace(['_', '-'], " ");
    let mut c = s.trim().chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn friendly(v: &Value, id: &str) -> String {
    v["friendly_name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| spoken(id), str::to_string)
}

/// The name of an object looked for, for its device.
fn object_name(object: &str) -> String {
    let known = match object {
        "person" => "personne",
        "car" => "voiture",
        "motorcycle" => "moto",
        "bicycle" => "vélo",
        "bus" => "bus",
        "truck" => "camion",
        "boat" => "bateau",
        "train" => "train",
        "dog" => "chien",
        "cat" => "chat",
        "bird" => "oiseau",
        "horse" => "cheval",
        "package" => "colis",
        "face" => "visage",
        "license_plate" => "plaque",
        _ => return spoken(object).to_lowercase(),
    };
    known.into()
}

/// The key of `last_event`, the same as the other cameras.
fn event_kind(label: &str) -> &str {
    match label {
        "car" | "motorcycle" | "bicycle" | "bus" | "truck" | "license_plate" => "vehicle",
        "dog" | "cat" | "bird" | "horse" | "sheep" | "cow" | "bear" | "deer" | "fox" | "raccoon" | "squirrel" | "rabbit" => "animal",
        "face" => "person",
        l => l,
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
}

/// The cameras of a configuration, but those turned off in it.
fn cameras(config: &Value) -> Vec<Camera> {
    let streams = &config["go2rtc"]["streams"];
    let of = |(id, c): (&String, &Value)| {
        if c["enabled_in_config"] == false || (c["enabled_in_config"].is_null() && c["enabled"] == false) {
            return None;
        }
        let objects: Vec<String> = strings(&c["objects"]["track"]).into_iter().collect::<BTreeSet<_>>().into_iter().collect();
        let zone = |(z, v): (&String, &Value)| {
            let own: Vec<String> = strings(&v["objects"]).into_iter().filter(|o| objects.contains(o)).collect();
            (z.clone(), (friendly(v, z), if own.is_empty() { objects.clone() } else { own }))
        };
        // The video named as the camera, else the first one it shows live.
        let live = c["live"]["streams"].as_object().into_iter().flat_map(|l| l.values()).filter_map(Value::as_str);
        let stream = std::iter::once(id.as_str()).chain(live).find(|s| streams.get(*s).is_some()).map(str::to_string);
        Some(Camera {
            id: id.clone(),
            name: friendly(c, id),
            zones: c["zones"].as_object().into_iter().flatten().filter(|(_, v)| v["enabled"] != false).map(zone).collect(),
            stream,
            records: c["record"]["enabled_in_config"].as_bool().or(c["record"]["enabled"].as_bool()).unwrap_or(false),
            objects,
        })
    };
    config["cameras"].as_object().into_iter().flatten().filter_map(of).collect()
}

/// The address with its scheme and port: 8971 with a user, 5000 without, unless it says otherwise.
fn base(typed: &str, user: bool) -> Option<String> {
    let typed = typed.trim().trim_end_matches('/');
    let (scheme, rest) = typed.split_once("://").map_or((None, typed), |(s, r)| (Some(s.to_ascii_lowercase()), r));
    if rest.is_empty() || rest.contains(char::is_whitespace) || !scheme.as_deref().is_none_or(|s| s == "http" || s == "https") {
        return None;
    }
    let name = rest.split('/').next().unwrap_or(rest);
    let port = name.rsplit_once(':').map(|(_, p)| p);
    Some(match (scheme, port) {
        (Some(s), _) => format!("{s}://{rest}"),
        (None, Some("8971")) => format!("https://{rest}"),
        (None, Some(_)) => format!("http://{rest}"),
        (None, None) if user => format!("https://{rest}:8971"),
        (None, None) => format!("http://{rest}:5000"),
    })
}

fn refused() -> Error {
    Error::Invalid("Frigate : utilisateur ou mot de passe refusé".into())
}

impl Frigate {
    fn sign_in(&self) -> Result<Option<String>> {
        let Some((user, password)) = &self.user else { return Ok(None) };
        if let Some(t) = self.token.borrow().clone() {
            return Ok(Some(t));
        }
        if host::now() < self.refused_until.get() {
            return Err(refused());
        }
        let body = json!({"user": user, "password": password}).to_string();
        let a = host::request_insecure("POST", &format!("{}/api/login", self.base), &[("Content-Type", "application/json")], Some(body.as_bytes()), TIMEOUT_MS)?;
        match a.status {
            200 => {
                // The cookie may have another name: its value is a JWT.
                let cookies = a.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("set-cookie"));
                let value = |c: &str| c.split(';').next()?.split_once('=').map(|(_, v)| v.trim_matches('"').to_string());
                let token = cookies.filter_map(|h| value(&h.value)).find(|v| v.starts_with("ey") && v.matches('.').count() == 2);
                let token = token.ok_or_else(|| Error::Unreachable("Frigate gives no session".into()))?;
                *self.token.borrow_mut() = Some(token.clone());
                Ok(Some(token))
            }
            // The sign-in is off: nothing to give.
            404 => Ok(None),
            400 | 401 | 403 | 422 | 429 => {
                self.refused_until.set(host::now() + WAIT_REFUSED);
                Err(refused())
            }
            s => Err(Error::Unreachable(format!("Frigate: HTTP {s}"))),
        }
    }

    fn get(&self, path: &str, timeout_ms: u32) -> Result<host::Answer> {
        // A session ends after a day: once more with a new one.
        for again in [true, false] {
            let bearer = self.sign_in()?.map(|t| format!("Bearer {t}"));
            let headers: Vec<(&str, &str)> = bearer.iter().map(|b| ("Authorization", b.as_str())).collect();
            let a = host::request_insecure("GET", &format!("{}{path}", self.base), &headers, None, timeout_ms)?;
            match a.status {
                200 => return Ok(a),
                401 if again && self.token.borrow_mut().take().is_some() => {}
                401 | 403 if self.user.is_none() => {
                    return Err(Error::Invalid("Frigate demande un utilisateur et un mot de passe sur ce port (le port 5000 n'en demande pas)".into()));
                }
                401 | 403 => return Err(refused()),
                s => return Err(Error::Unreachable(format!("Frigate: HTTP {s}"))),
            }
        }
        Err(refused())
    }

    fn json(&self, path: &str) -> Result<Value> {
        self.get(path, TIMEOUT_MS)?.json().map_err(|_| Error::Invalid("aucun Frigate ne répond à cette adresse".into()))
    }

    fn load(&self) -> Result<Vec<Camera>> {
        let config = self.json("/api/config")?;
        if !config["cameras"].is_object() {
            return Err(Error::Invalid("aucun Frigate ne répond à cette adresse".into()));
        }
        let list = cameras(&config);
        self.cameras.borrow_mut().clone_from(&list);
        Ok(list)
    }

    fn known(&self) -> Result<Vec<Camera>> {
        let known = self.cameras.borrow().clone();
        if known.is_empty() {
            self.load()
        } else {
            Ok(known)
        }
    }

    /// Opens the live link, or opens it again when it went silent.
    fn listen(&self) -> Result<u32> {
        let now = host::now();
        if let Some(s) = self.link.get() {
            // Asked again what is seen: a link that Frigate closed (restarted) is found out, and
            // what was missed is made up for.
            let due = now - self.asked_at.get() >= ASK_EVERY;
            let alive = now - self.heard_at.get() < SILENT_S && (!due || host::send(s, message("onConnect", "").as_bytes()).is_ok());
            if alive {
                if due {
                    self.asked_at.set(now);
                }
                return Ok(s);
            }
            self.close();
        }
        if now - self.opened_at.get() < WAIT_LINK {
            return Err(Error::Unreachable("Frigate: no live link".into()));
        }
        self.opened_at.set(now);
        let bearer = self.sign_in()?.map(|t| format!("Bearer {t}"));
        let headers: Vec<(&str, &str)> = bearer.iter().map(|b| ("Authorization", b.as_str())).collect();
        let url = format!("{}/ws", self.base.replacen("http", "ws", 1));
        let s = host::subscribe_with(&url, &headers, false)?;
        if let Err(e) = host::send(s, message("onConnect", "").as_bytes()) {
            host::unsubscribe(s);
            return Err(e);
        }
        self.link.set(Some(s));
        self.heard_at.set(now);
        self.asked_at.set(now);
        Ok(s)
    }

    /// Forgets the link, and what is seen with it: it is told again by the next one.
    fn close(&self) {
        if let Some(s) = self.link.take() {
            host::unsubscribe(s);
        }
        // The session may be the reason.
        self.token.borrow_mut().take();
        let mut seen = self.seen.borrow_mut();
        seen.motion.clear();
        seen.counts.clear();
    }

    /// A message of Frigate; true when it changes a state.
    fn heard(&self, data: &[u8]) -> bool {
        self.heard_at.set(host::now());
        let Ok(v) = serde_json::from_slice::<Value>(data) else { return false };
        let Some(topic) = v["topic"].as_str() else { return false };
        // The payload is a text, itself JSON for the richer ones.
        let payload = &v["payload"];
        let parsed = || payload.as_str().and_then(|p| serde_json::from_str(p).ok()).unwrap_or_else(|| payload.clone());
        let on = || match payload.as_str() {
            Some("ON") => Some(true),
            Some("OFF") => Some(false),
            _ => None,
        };
        let mut seen = self.seen.borrow_mut();
        let parts: Vec<&str> = topic.split('/').collect();
        match parts[..] {
            ["camera_activity"] => Self::activity(&mut seen, &parsed()),
            ["events"] => event(&mut seen, &parsed()),
            [camera, "motion"] => on().is_some_and(|m| seen.motion.insert(camera.into(), m) != Some(m)),
            [camera, topic, "state"] if SWITCHES.iter().any(|(_, t, _)| *t == topic) => on().is_some_and(|m| seen.switches.insert((camera.into(), topic.into()), m) != Some(m)),
            [place, object] => {
                let count = payload.as_u64().or_else(|| payload.as_str()?.parse().ok());
                count.is_some_and(|n| seen.counts.insert((place.into(), object.into()), n).unwrap_or(0) != n)
            }
            _ => false,
        }
    }

    /// What every camera sees right now, and its switches: told when asked (`onConnect`).
    /// True when it is not what was known.
    fn activity(seen: &mut Seen, all: &Value) -> bool {
        let Some(all) = all.as_object() else { return false };
        let before = (seen.motion.clone(), std::mem::take(&mut seen.counts), seen.switches.clone());
        for (camera, v) in all {
            seen.motion.insert(camera.clone(), v["motion"] == true);
            for (topic, key) in [("detect", "detect"), ("recordings", "record")] {
                if let Some(on) = v["config"][key].as_bool() {
                    seen.switches.insert((camera.clone(), topic.into()), on);
                }
            }
            for o in v["objects"].as_array().into_iter().flatten() {
                let Some(label) = o["label"].as_str() else { continue };
                for place in std::iter::once(camera.clone()).chain(strings(&o["current_zones"])) {
                    *seen.counts.entry((place, label.to_string())).or_default() += 1;
                }
            }
        }
        // None left of an object is the same as none told.
        let any = |counts: &BTreeMap<(String, String), u64>| counts.iter().filter(|(_, n)| **n > 0).map(|(k, _)| k.clone()).collect::<Vec<_>>();
        before.0 != seen.motion || any(&before.1) != any(&seen.counts) || before.2 != seen.switches
    }

    /// Switches the detection or the recording of a camera, and waits for Frigate to say so.
    fn switch(&self, camera: &str, topic: &str, on: bool) -> Result<()> {
        let s = self.listen()?;
        let is = || self.seen.borrow().switches.get(&(camera.to_string(), topic.to_string())) == Some(&on);
        if is() {
            return Ok(());
        }
        host::send(s, message(&format!("{camera}/{topic}/set"), if on { "ON" } else { "OFF" }).as_bytes())?;
        // Other messages come in between; a user without the right gets no answer at all.
        let until = host::now() + 4;
        while host::now() <= until {
            let Ok(data) = host::receive(s, CONFIRM_MS) else { break };
            self.heard(&data);
            if is() {
                host::changed();
                return Ok(());
            }
        }
        Err(Error::Invalid("Frigate n'a pas appliqué la commande : l'utilisateur doit y être administrateur".into()))
    }
}

/// An object tracked: the first message of an event is the one that counts.
fn event(seen: &mut Seen, e: &Value) -> bool {
    let after = &e["after"];
    let (Some(camera), Some(label), Some(at)) = (after["camera"].as_str(), after["label"].as_str(), after["start_time"].as_f64()) else { return false };
    if e["type"] != "new" || after["false_positive"] == true {
        return false;
    }
    seen.last.insert(camera.into(), (event_kind(label).into(), at as i64));
    true
}

fn message(topic: &str, payload: &str) -> String {
    json!({"topic": topic, "payload": payload, "retain": false}).to_string()
}

/// The parts of a reference: `cam:front`, `cam:front:detect`, `see:front:person`.
fn presence_reference(place: &str, object: &str) -> String {
    format!("see:{place}:{object}")
}

impl Driver for Frigate {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let given = |k: &str| {
            let v = secret.as_ref().and_then(|s| s[k].as_str()).or_else(|| config[k].as_str());
            v.map(str::to_string).filter(|v| !v.trim().is_empty())
        };
        let user = given("username").map(|u| (u.trim().to_string(), given("password").unwrap_or_default()));
        let address = given("host").ok_or_else(|| Error::Invalid("Frigate : l'adresse est requise".into()))?;
        let base = base(&address, user.is_some()).ok_or_else(|| Error::Invalid("Frigate : cette adresse n'est pas comprise".into()))?;
        Ok(Self {
            base,
            user,
            token: RefCell::default(),
            refused_until: Cell::new(0),
            cameras: RefCell::default(),
            link: Cell::new(None),
            heard_at: Cell::new(0),
            opened_at: Cell::new(0),
            asked_at: Cell::new(0),
            seen: RefCell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        let list = self.load()?;
        let version = self.json("/api/stats").ok().and_then(|s| s["service"]["version"].as_str().map(|v| v.split('-').next().unwrap_or(v).to_string()));
        let mut devices = vec![];
        // A zone may be seen by several cameras: its presence is one.
        let mut told = BTreeSet::new();
        for c in &list {
            devices.push(device(format!("cam:{}", c.id), "camera", &["camera@1"], c.name.clone()));
            let places = std::iter::once((&c.id, &c.name, &c.objects)).chain(c.zones.iter().map(|(z, (name, objects))| (z, name, objects)));
            for (place, name, objects) in places {
                for o in objects {
                    let reference = presence_reference(place, o);
                    if told.insert(reference.clone()) {
                        devices.push(device(reference, "sensor", &["sensor.presence@1"], format!("{name} · {}", object_name(o))));
                    }
                }
            }
            for (part, _, name) in SWITCHES.iter().filter(|(part, ..)| *part != "record" || c.records) {
                devices.push(device(format!("cam:{}:{part}", c.id), "generic.switch", &["generic.switch@1"], format!("{} · {name}", c.name)));
            }
        }
        Ok(Described { model: "Frigate".into(), firmware: version, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let list = self.known()?;
        let stats = self.json("/api/stats")?;
        if let Err(e) = self.listen() {
            if matches!(e, Error::Invalid(_)) {
                return Err(e);
            }
            host::log("info", &format!("{e:?}: what Frigate sees is not followed"));
        }
        let (seen, now) = (self.seen.borrow(), host::now());
        let linked = self.link.get().is_some();
        let of = |k: &str, v: Value| Map::from_iter([(k.to_string(), v)]);
        let mut out: BTreeMap<String, State> = BTreeMap::new();
        for c in &list {
            let online = stats["cameras"][&c.id]["camera_fps"].as_f64().is_some_and(|f| f > 0.0);
            let mut s = of("online", json!(online));
            s.insert("motion".into(), json!(seen.motion.get(&c.id) == Some(&true)));
            // The picture is that of now: a new one every minute.
            s.insert("image_at".into(), json!(now - now % 60));
            s.insert("live".into(), json!(online && c.stream.is_some()));
            if let Some((what, at)) = seen.last.get(&c.id) {
                s.insert("last_event".into(), json!(what));
                s.insert("last_event_at".into(), json!(at));
            }
            out.insert(format!("cam:{}", c.id), s);
            // Without the live link nothing is known of what is seen: nothing is said.
            if linked {
                for (place, objects) in std::iter::once((&c.id, &c.objects)).chain(c.zones.iter().map(|(z, (_, o))| (z, o))) {
                    for o in objects {
                        let count = seen.counts.get(&(place.clone(), o.clone())).copied().unwrap_or(0);
                        out.insert(presence_reference(place, o), of("presence", json!(count > 0)));
                    }
                }
            }
            for (part, topic, _) in SWITCHES.iter().filter(|(part, ..)| *part != "record" || c.records) {
                if let Some(on) = seen.switches.get(&(c.id.clone(), topic.to_string())) {
                    out.insert(format!("cam:{}:{part}", c.id), of("on", json!(on)));
                }
            }
        }
        Ok(out.into_iter().collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let unknown = || Error::Unsupported(format!("{reference}: {trait_name}.{action}"));
        let (camera, part) = reference.strip_prefix("cam:").and_then(|r| r.rsplit_once(':')).ok_or_else(unknown)?;
        let (_, topic, _) = SWITCHES.iter().find(|(p, ..)| *p == part && trait_name == "generic.switch" && action == "set").ok_or_else(unknown)?;
        let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on: expected a boolean".into()))?;
        if !self.known()?.iter().any(|c| c.id == camera) {
            return Err(unknown());
        }
        self.switch(camera, topic, on)
    }

    fn live_stream(config: Value, secret: Option<Value>, reference: &str) -> Result<Value> {
        let frigate = Self::open(config, secret)?;
        let list = frigate.load()?;
        let camera = list.iter().find(|c| reference == format!("cam:{}", c.id)).ok_or_else(|| Error::Invalid(format!("{reference}: unknown camera")))?;
        let stream = camera.stream.as_ref().ok_or_else(|| Error::Unsupported("Frigate ne rediffuse pas cette caméra : ajoutez-la à go2rtc dans sa configuration".into()))?;
        let rest = frigate.base.split_once("://").map_or(frigate.base.as_str(), |(_, r)| r);
        let name = rest.split('/').next().unwrap_or(rest);
        let name = name.rsplit_once(':').map_or(name, |(h, _)| h);
        Ok(json!({"url": format!("rtsp://{name}:8554/{stream}")}))
    }

    fn picture(&self, reference: &str) -> Result<Picture> {
        let known = self.known()?;
        let camera = known.iter().find(|c| reference == format!("cam:{}", c.id)).ok_or_else(|| Error::Unsupported("not a camera".into()))?;
        let a = self.get(&format!("/api/{}/latest.jpg?height=720", camera.id), 15_000)?;
        if !a.body.starts_with(b"\xff\xd8") {
            return Err(Error::Unreachable("Frigate gives no picture".into()));
        }
        Ok(Picture { data: a.body, media_type: "image/jpeg".into() })
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        if Some(subscription) == self.link.get() && self.heard(data) {
            host::changed();
        }
        Ok(())
    }

    fn identify(address: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let ask = |base: &str, path: &str| host::request_insecure("GET", &format!("{base}{path}"), &[], None, 2500).ok();
        let open = format!("http://{address}:5000");
        let alive = |a: host::Answer| a.status == 200 && String::from_utf8_lossy(&a.body).contains("Frigate is running");
        if ask(&open, "/api/").is_some_and(alive) {
            let version = ask(&open, "/api/version").map(|a| String::from_utf8_lossy(&a.body).split('-').next().unwrap_or_default().trim().to_string());
            return Some(Found { model: "Frigate".into(), firmware: version, host: Some(format!("{address}:5000")), ..Found::default() });
        }
        // The port with a sign-in: its page says who it is.
        let page = ask(&format!("https://{address}:8971"), "/login").filter(|a| a.status == 200)?;
        String::from_utf8_lossy(&page.body).contains("<title>Frigate</title>").then(|| Found {
            model: "Frigate".into(),
            note: Some("utilisateur et mot de passe de Frigate".into()),
            host: Some(format!("{address}:8971")),
            ..Found::default()
        })
    }

    fn diagnostic(&self) -> Result<Value> {
        let stats = self.json("/api/stats")?;
        let list = self.known()?;
        let seen = self.seen.borrow();
        Ok(json!({
            "version": stats["service"]["version"],
            "cameras": list.iter().map(|c| json!({"objects": c.objects, "zones": c.zones.len(), "live": c.stream.is_some(), "records": c.records, "fps": stats["cameras"][&c.id]["camera_fps"]})).collect::<Vec<_>>(),
            "linked": self.link.get().is_some(), "heard_at": self.heard_at.get(), "signed_in": self.token.borrow().is_some(),
            "counts": seen.counts.len(), "switches": seen.switches.len(),
        }))
    }
}

module!(Frigate);
