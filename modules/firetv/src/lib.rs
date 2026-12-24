//! Amazon Fire TV (Stick, Cube, TVs), on the local network, by the protocol of Amazon's Fire TV
//! app, which Amazon does not document (worked out by LibreControl/fire-tv, hms-firetv and others).
//!
//! - Port 8080, HTTPS with a certificate of its own: the TV shows a code of 4 digits
//!   (`pin/display`), which gives a token (`pin/verify`) kept as the source's secret; then keys,
//!   apps and sleep. That service stops with the screen: `POST :8009/apps/FireTVRemote` starts it.
//! - It tells neither the app on the screen nor surely whether the screen is on. Where the user
//!   turned on ADB debugging, port 5555 tells both, and takes the volume keys. The TV asks once
//!   whether to allow Breezone's key: never twice, it would come back over what is being watched.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Paired, PairedSource, Result, State, Value};
use rsa::RsaPrivateKey;
use std::cell::{Cell, RefCell};

mod adb;
#[cfg(test)]
mod tests;

use adb::Screen;

const REMOTE_PORT: u16 = 8080;
const START_PORT: u16 = 8009;
const ADB_PORT: u16 = 5555;
/// The same for everyone: the key of Amazon's app, not a secret.
const API_KEY: &str = "0987654321";
const TIMEOUT_MS: u32 = 4_000;
/// How long the remote service takes to start: tries, and the time between them.
const START_TRIES: u32 = 6;
const START_WAIT_MS: u32 = 700;
const ADB_ANSWER_S: i64 = 6;
/// Without ADB, or when it was lost, its port is tried again after that.
const ADB_RETRY_S: i64 = 30;
/// The apps installed are read again after that.
const APPS_S: i64 = 600;
/// How long the question on the TV is waited for.
const QUESTION_S: i64 = 120;
/// In the store of the source: the TV was asked to allow the key.
const ASKED: &str = "adb-asked";
const CLIENT_NAME: &str = "Breezone";
/// The home screens: no app is open.
const HOMES: &[&str] = &["com.amazon.tv.launcher", "com.amazon.firehomestarter"];
const PRIME_VIDEO: (&str, &str) = ("Prime Video", "com.amazon.avod");

const FORGOTTEN: &str = "Fire TV : l'appareil ne connaît plus Breezone : retirez-le puis ajoutez-le à nouveau";
const SILENT: &str = "Fire TV : l'appareil ne répond pas : vérifiez qu'il est branché et sur le même réseau";
const NEEDS_ADB: &str = "Fire TV : cette commande demande le débogage ADB, à activer dans les options pour les développeurs du Fire TV";
const NOT_INSTALLED: &str = "Fire TV : cette application n'est pas installée";
const NO_LEVEL: &str = "Fire TV : le volume se change par ses touches seulement";

/// The keys of `media.tv`: Amazon's request, and Android's code for ADB.
const KEYS: &[(&str, Option<&str>, u32)] = &[
    ("up", Some("FireTV?action=dpad_up"), 19),
    ("down", Some("FireTV?action=dpad_down"), 20),
    ("left", Some("FireTV?action=dpad_left"), 21),
    ("right", Some("FireTV?action=dpad_right"), 22),
    ("ok", Some("FireTV?action=select"), 23),
    ("back", Some("FireTV?action=back"), 4),
    ("home", Some("FireTV?action=home"), 3),
    ("menu", Some("FireTV?action=menu"), 82),
    ("play_pause", Some("media?action=play"), 85),
    // Amazon's service accepts volume actions and does nothing of them on most models.
    ("volume_up", None, 24),
    ("volume_down", None, 25),
    ("mute", None, 164),
    ("channel_up", None, 166),
    ("channel_down", None, 167),
    ("info", None, 165),
];

fn say(lang: &str, fr: &str, en: &str, es: &str) -> String {
    match lang {
        "en" => en,
        "es" => es,
        _ => fr,
    }
    .to_string()
}

fn valid_host(host: &str) -> bool {
    !host.is_empty() && host.len() <= 253 && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

fn ask(host_: &str, token: Option<&str>, method: &str, path: &str, body: Option<&Value>) -> Result<host::Answer> {
    let mut headers = vec![("x-api-key", API_KEY), ("content-type", "application/json; charset=utf-8")];
    if let Some(t) = token {
        headers.push(("x-client-token", t));
    }
    let body = match (method, body) {
        ("GET", _) => None,
        (_, Some(b)) => Some(b.to_string().into_bytes()),
        _ => Some(vec![]),
    };
    let answer = host::request_insecure(method, &format!("https://{host_}:{REMOTE_PORT}/v1/{path}"), &headers, body.as_deref(), TIMEOUT_MS)?;
    match answer.status {
        200..=299 => Ok(answer),
        401 | 403 => Err(Error::Invalid(FORGOTTEN.into())),
        s => Err(Error::Invalid(format!("Fire TV: HTTP {s}"))),
    }
}

/// The same, the remote service started first when it does not answer.
fn command(host_: &str, token: Option<&str>, path: &str, body: Option<&Value>, mac: Option<&str>) -> Result<host::Answer> {
    match ask(host_, token, "POST", path, body) {
        Err(Error::Unreachable(_)) => {}
        r => return r,
    }
    wake(host_, mac)?;
    once_started(|| ask(host_, token, "POST", path, body))
}

/// Starts the remote service. Deep standby closes its port too: only the network card may still
/// listen.
fn wake(host_: &str, mac: Option<&str>) -> Result<()> {
    if start_service(host_).is_ok() {
        return Ok(());
    }
    let mac = mac.ok_or_else(|| Error::Unreachable(SILENT.into()))?;
    host::wake_on_lan(mac, Some(host_))?;
    once_started(|| start_service(host_))
}

/// Tries until it answers, the time it takes to start.
fn once_started<T>(attempt: impl Fn() -> Result<T>) -> Result<T> {
    for _ in 0..START_TRIES {
        host::wait(START_WAIT_MS);
        match attempt() {
            Err(Error::Unreachable(_)) => {}
            r => return r,
        }
    }
    Err(Error::Unreachable(SILENT.into()))
}

fn start_service(host_: &str) -> Result<()> {
    host::request("POST", &format!("http://{host_}:{START_PORT}/apps/FireTVRemote"), &[("content-type", "text/plain")], Some(b""), TIMEOUT_MS).map(|_| ())
}

/// An app installed: (name, package).
type App = (String, String);

/// Two apps of the same name are told apart by their package: the first is kept.
fn apps(list: &Value) -> Vec<App> {
    let entries = list.as_array().or_else(|| ["appsV2", "apps", "result"].iter().find_map(|k| list[k].as_array()));
    let mut out: Vec<App> = vec![];
    for e in entries.into_iter().flatten() {
        let Some(package) = e["appId"].as_str().filter(|p| valid_package(p)) else { continue };
        // Shortcuts are tiles of the home screen.
        if e["isShortcutApp"].as_bool() == Some(true) || e["isInstalled"].as_bool() == Some(false) || package.starts_with(PRIME_VIDEO.1) {
            continue;
        }
        let name = e["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(package);
        if !out.iter().any(|(n, _)| n == name) {
            out.push((name.to_string(), package.to_string()));
        }
    }
    // Part of the system: the TV leaves it out of its list.
    if !out.is_empty() && !out.iter().any(|(n, _)| n == PRIME_VIDEO.0) {
        out.push((PRIME_VIDEO.0.into(), PRIME_VIDEO.1.into()));
    }
    out.sort_by_key(|(n, _)| n.to_lowercase());
    out
}

fn valid_package(p: &str) -> bool {
    p.contains('.') && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_'))
}

/// What ADB tells of the hardware.
#[derive(Default, Clone, Debug, PartialEq)]
struct About {
    model: Option<String>,
    system: Option<String>,
    mac: Option<String>,
}

const ABOUT: &str = "getprop ro.product.model; getprop ro.build.version.name; ip addr show | grep -E 'link/ether|inet '";

fn about(output: &str, host_: &str) -> About {
    let mut lines = output.lines().map(str::trim);
    let mut next = || lines.next().map(str::to_string).filter(|l| !l.is_empty());
    let (model, system) = (next(), next());
    // Of its network cards, virtual ones included, the one that has the address we reach.
    let mut cards: Vec<(&str, &str)> = vec![];
    let mut card = None;
    for line in lines {
        let second = line.split(' ').nth(1).unwrap_or_default();
        if line.starts_with("link/ether ") {
            card = Some(second).filter(|m| m.len() == 17);
        } else if let Some(mac) = card.take() {
            cards.push((mac, second.split('/').next().unwrap_or_default()));
        }
    }
    let mac = cards.iter().find(|(_, ip)| *ip == host_).or(cards.first()).map(|(mac, _)| (*mac).to_string());
    About { model, system, mac }
}

struct Link {
    sub: u32,
    buf: Vec<u8>,
    /// The TV knows the key: commands may be sent.
    ready: bool,
    /// The key was signed with once, and refused: the next token means it is not known.
    signed: bool,
    opened: i64,
}

pub struct FireTv {
    host: String,
    device_id: Option<String>,
    token: String,
    key: Option<RsaPrivateKey>,
    link: RefCell<Option<Link>>,
    /// When ADB may be tried again (unix s).
    retry_at: Cell<i64>,
    stream: Cell<u32>,
    apps: RefCell<Option<(i64, Vec<App>)>>,
    about: RefCell<Option<About>>,
}

impl FireTv {
    fn drop_link(&self) {
        if let Some(l) = self.link.borrow_mut().take() {
            host::unsubscribe(l.sub);
            self.retry_at.set(host::now() + ADB_RETRY_S);
        }
    }

    /// What arrived while ADB is not ready: its token is signed; refused, the TV is asked once to
    /// allow the key.
    fn greet(&self, link: &mut Link, data: &[u8]) -> Result<()> {
        let refused = || Error::Unreachable("ADB refused".into());
        link.buf.extend_from_slice(data);
        while let Some(m) = adb::take(&mut link.buf).map_err(|()| refused())? {
            match (m.command, m.arg0) {
                (adb::CNXN, _) => link.ready = true,
                (adb::AUTH, adb::TOKEN) => {
                    let key = self.key.as_ref().ok_or_else(refused)?;
                    if !link.signed {
                        link.signed = true;
                        let signature = adb::sign(key, &m.data).ok_or_else(refused)?;
                        host::send(link.sub, &adb::message(adb::AUTH, adb::SIGNATURE, 0, &signature))?;
                    } else if host::store_get(ASKED).is_none() {
                        host::store_set(ASKED, Some(b"1"));
                        host::send(link.sub, &adb::message(adb::AUTH, adb::PUBLIC_KEY, 0, &adb::public_key(key, "breezone")))?;
                    } else {
                        return Err(refused());
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Opens ADB when it is time to. The answer to the question on the TV comes later, to
    /// `on_message`.
    fn open_link(&self) {
        if self.link.borrow().as_ref().is_some_and(|l| !l.ready && host::now() - l.opened > QUESTION_S) {
            self.drop_link();
        }
        if self.key.is_none() || self.link.borrow().is_some() || host::now() < self.retry_at.get() {
            return;
        }
        self.retry_at.set(host::now() + ADB_RETRY_S);
        let Ok(sub) = host::subscribe(&format!("tcp://{}:{ADB_PORT}", self.host)) else { return };
        let mut link = Link { sub, buf: vec![], ready: false, signed: false, opened: host::now() };
        let asked_before = host::store_get(ASKED).is_some();
        let greeted = host::send(sub, &adb::hello()).and_then(|()| {
            while !link.ready {
                let data = host::receive(sub, 2_000)?;
                self.greet(&mut link, &data)?;
                if !asked_before && host::store_get(ASKED).is_some() {
                    break;
                }
            }
            Ok(())
        });
        match greeted {
            Ok(()) => *self.link.borrow_mut() = Some(link),
            Err(_) => host::unsubscribe(sub),
        }
    }

    /// The output of a shell command; `None` without ADB. The TV closes a connection left alone:
    /// it is opened again once.
    fn shell(&self, command: &str) -> Option<String> {
        for _ in 0..2 {
            self.open_link();
            let mut link = self.link.borrow_mut().take_if(|l| l.ready)?;
            match self.run(&mut link, command) {
                Ok(output) => {
                    *self.link.borrow_mut() = Some(link);
                    return Some(output);
                }
                Err(e) => {
                    host::log("info", &format!("ADB lost: {e}"));
                    host::unsubscribe(link.sub);
                    self.retry_at.set(host::now());
                }
            }
        }
        None
    }

    fn run(&self, link: &mut Link, command: &str) -> Result<String> {
        let id = self.stream.get() % 0xffff + 1;
        self.stream.set(id);
        host::send(link.sub, &adb::message(adb::OPEN, id, 0, format!("shell:{command}\0").as_bytes()))?;
        let until = host::now() + ADB_ANSWER_S;
        let mut output = vec![];
        loop {
            while let Some(m) = adb::take(&mut link.buf).map_err(|()| Error::Unreachable("unreadable".into()))? {
                if m.arg1 != id {
                    continue;
                }
                match m.command {
                    adb::WRTE => {
                        output.extend(m.data);
                        host::send(link.sub, &adb::message(adb::OKAY, id, m.arg0, &[]))?;
                    }
                    adb::CLSE => {
                        host::send(link.sub, &adb::message(adb::CLSE, id, m.arg0, &[]))?;
                        return Ok(String::from_utf8_lossy(&output).into_owned());
                    }
                    _ => {}
                }
            }
            if host::now() > until {
                return Err(Error::Unreachable("timeout".into()));
            }
            link.buf.extend(host::receive(link.sub, (ADB_ANSWER_S * 1000) as u32)?);
        }
    }

    fn about(&self) -> About {
        if self.about.borrow().is_none() {
            *self.about.borrow_mut() = self.shell(ABOUT).map(|o| about(&o, &self.host)).filter(|a| a.model.is_some());
        }
        self.about.borrow().clone().unwrap_or_default()
    }

    /// Without ADB, the remote service answering is what tells the screen is on.
    fn screen(&self) -> Result<Screen> {
        if let Some(s) = self.shell(adb::STATE).and_then(|o| adb::screen(&o)) {
            return Ok(s);
        }
        match ask(&self.host, Some(&self.token), "GET", "FireTV/status", None) {
            Ok(_) => Ok(Screen { on: true, ..Screen::default() }),
            Err(Error::Unreachable(_)) => Ok(Screen::default()),
            Err(e) => Err(e),
        }
    }

    fn mac(&self) -> Option<String> {
        self.about.borrow().as_ref().and_then(|a| a.mac.clone())
    }

    fn command(&self, path: &str) -> Result<()> {
        command(&self.host, Some(&self.token), path, None, self.mac().as_deref()).map(|_| ())
    }

    /// The apps, the TV woken up when they were never read.
    fn known_apps(&self) -> Result<Vec<App>> {
        let known = self.apps();
        if !known.is_empty() {
            return Ok(known);
        }
        wake(&self.host, self.mac().as_deref())?;
        once_started(|| match self.apps() {
            l if l.is_empty() => Err(Error::Unreachable(SILENT.into())),
            l => Ok(l),
        })
    }

    /// The apps installed, as last read: the service that tells them stops with the screen.
    fn apps(&self) -> Vec<App> {
        let due = self.apps.borrow().as_ref().is_none_or(|(at, _)| host::now() - at >= APPS_S);
        if due {
            let read = ask(&self.host, Some(&self.token), "GET", "FireTV/appsV2", None).ok().and_then(|a| a.json().ok()).map(|v| apps(&v));
            if let Some(list) = read.filter(|l| !l.is_empty()) {
                *self.apps.borrow_mut() = Some((host::now(), list));
            }
        }
        self.apps.borrow().as_ref().map(|(_, l)| l.clone()).unwrap_or_default()
    }

    fn state(&self) -> Result<State> {
        let screen = self.screen()?;
        let apps = if screen.on { self.apps() } else { self.apps.borrow().as_ref().map(|(_, l)| l.clone()).unwrap_or_default() };
        let mut s = State::new();
        s.insert("on".into(), json!(screen.on));
        if let Some(p) = screen.package.filter(|p| !HOMES.contains(&p.as_str())) {
            let name = apps.iter().find(|(_, package)| *package == p).map_or(p.as_str(), |(n, _)| n);
            s.insert("app".into(), json!(name));
            if let Some(playing) = screen.playing {
                s.insert("playing".into(), json!(playing));
            }
        }
        if !apps.is_empty() {
            s.insert("apps".into(), json!(apps.iter().map(|(n, _)| n).collect::<Vec<_>>()));
        }
        if let Some(m) = self.about().model {
            s.insert("model".into(), json!(m));
        }
        Ok(s)
    }

    fn turn(&self, on: bool) -> Result<()> {
        // 224 wakes it up and 3 goes home, which turns the TV on (HDMI-CEC); 223 is sleep.
        let keys = if on { "input keyevent 224; input keyevent 3" } else { "input keyevent 223" };
        if self.shell(keys).is_some() {
            return Ok(());
        }
        if on {
            return self.command("FireTV?action=home");
        }
        const SLEEP: &str = "FireTV?action=sleep";
        match ask(&self.host, Some(&self.token), "POST", SLEEP, None) {
            // Silent on both ports, it is in deep standby: not to be woken up for that. The service
            // alone may sleep while the screen is on.
            Err(Error::Unreachable(_)) if start_service(&self.host).is_err() => Ok(()),
            Err(Error::Unreachable(_)) => self.command(SLEEP),
            r => r.map(|_| ()),
        }
    }
}

impl Driver for FireTv {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).unwrap_or_default().to_string();
        if !valid_host(&host_) {
            return Err(Error::Invalid("invalid Fire TV address".into()));
        }
        let secret = secret.unwrap_or(Value::Null);
        let token = secret["token"].as_str().filter(|t| !t.is_empty()).ok_or_else(|| Error::Invalid(FORGOTTEN.into()))?.to_string();
        Ok(FireTv {
            host: host_,
            device_id: config["device_id"].as_str().filter(|d| !d.is_empty()).map(str::to_string),
            token,
            key: secret["key"].as_str().and_then(adb::key),
            link: RefCell::new(None),
            retry_at: Cell::new(0),
            stream: Cell::new(0),
            apps: RefCell::new(None),
            about: RefCell::new(None),
        })
    }

    fn describe(&self) -> Result<Described> {
        let about = self.about();
        let model = about.model.map_or_else(|| "Fire TV".to_string(), |m| format!("Fire TV ({m})"));
        Ok(Described { model, firmware: about.system, devices: vec![device("tv", "media.tv", &["media.tv@1"], "Fire TV")], identity: self.device_id.clone() })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(vec![("tv".into(), self.state()?)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (reference, trait_name) != ("tv", "media.tv") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let text = |k: &str| params.get(k).and_then(Value::as_str).unwrap_or_default();
        match action {
            "set" => {
                if params.contains_key("volume") || params.contains_key("muted") {
                    return Err(Error::Unsupported(NO_LEVEL.into()));
                }
                self.turn(params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("nothing to change".into()))?)?;
            }
            "launch_app" => {
                let apps = self.known_apps()?;
                let wanted = text("app");
                let (_, package) = apps.iter().find(|(n, _)| n.eq_ignore_ascii_case(wanted)).ok_or_else(|| Error::Invalid(NOT_INSTALLED.into()))?;
                self.command(&format!("FireTV/app/{package}"))?;
            }
            "key" => {
                let (_, path, code) = KEYS.iter().find(|(k, _, _)| *k == text("key")).ok_or_else(|| Error::Invalid(format!("unknown key {}", text("key"))))?;
                match path {
                    Some(path) => self.command(path)?,
                    None => {
                        self.shell(&format!("input keyevent {code}")).ok_or_else(|| Error::Unsupported(NEEDS_ADB.into()))?;
                    }
                }
            }
            _ => return Err(Error::Unsupported(format!("media.tv.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        let Some(mut link) = self.link.borrow_mut().take_if(|l| l.sub == subscription) else { return Ok(()) };
        if link.ready {
            link.buf.extend_from_slice(data);
            *self.link.borrow_mut() = Some(link);
            return Ok(());
        }
        let greeted = self.greet(&mut link, data);
        let ready = link.ready;
        *self.link.borrow_mut() = Some(link);
        if greeted.is_err() {
            self.drop_link();
        } else if ready {
            host::changed();
        }
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let status = ask(&self.host, Some(&self.token), "GET", "FireTV/status", None).and_then(|a| a.json()).unwrap_or_else(|e| json!(e.to_string()));
        let screen = self.shell(adb::STATE);
        let adb = match self.link.borrow().as_ref() {
            Some(l) if l.ready => "ready",
            Some(_) => "waiting for the answer on the TV",
            None => "none",
        };
        Ok(json!({"status": status, "adb": adb, "screen": screen, "apps": self.apps()}))
    }

    fn close(&self) {
        self.drop_link();
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let note = Some("saisissez le code affiché par le téléviseur pour l'ajouter".to_string());
        if announced.is_some() {
            return Some(Found { model: "Fire TV".into(), note, ..Found::default() });
        }
        // Google Cast has the same port: only a Fire TV knows this app. Asked, not started.
        let a = host::request("GET", &format!("http://{host_}:{START_PORT}/apps/FireTVRemote"), &[], None, 2_000).ok()?;
        (a.status == 200 && String::from_utf8_lossy(&a.body).contains("FireTVRemote")).then(|| Found { model: "Fire TV".into(), note, ..Found::default() })
    }

    /// `start` (the TV shows a code), then `finish` with that code.
    fn pair(step: &str, input: Value) -> Result<Paired> {
        let lang = input["lang"].as_str().unwrap_or("fr");
        let host_ = input["host"].as_str().map(str::trim).filter(|h| valid_host(h)).ok_or_else(|| Error::Invalid("invalid address".into()))?;
        let refused = |e| match e {
            Error::Unreachable(_) => Error::Unreachable(say(
                lang,
                "Le Fire TV ne répond pas : allumez-le avec sa télécommande et vérifiez qu'il est sur le même réseau.",
                "The Fire TV does not answer: turn it on with its remote and check it is on the same network.",
                "El Fire TV no responde: enciéndalo con su mando y compruebe que está en la misma red.",
            )),
            _ => Error::Invalid(say(
                lang,
                "Le Fire TV refuse l'appairage : recommencez pour afficher un nouveau code.",
                "The Fire TV refuses the pairing: start again to show a new code.",
                "El Fire TV rechaza el emparejamiento: vuelva a empezar para mostrar un código nuevo.",
            )),
        };
        match step {
            "start" => {
                command(host_, None, "FireTV/pin/display", Some(&json!({"friendlyName": CLIENT_NAME})), None).map_err(refused)?;
                Ok(Paired::Next)
            }
            "cancel" => Ok(Paired::Next),
            "finish" => {
                let wrong = || {
                    Error::Invalid(say(
                        lang,
                        "Ce n'est pas le code affiché par le téléviseur.",
                        "This is not the code the TV shows.",
                        "Este no es el código que muestra el televisor.",
                    ))
                };
                let code: String = input["code"].as_str().unwrap_or_default().chars().filter(char::is_ascii_digit).collect();
                if code.len() != 4 {
                    return Err(wrong());
                }
                let answer = ask(host_, None, "POST", "FireTV/pin/verify", Some(&json!({"pin": code}))).map_err(refused)?.json()?;
                // The token, or nothing for a wrong code; « OK » is not one either.
                let token = answer["description"].as_str().filter(|t| !t.is_empty() && *t != "OK").ok_or_else(wrong)?;
                let (_, key) = host::tls_identity(CLIENT_NAME)?;
                let mut config = json!({"host": host_});
                if let Some(id) = input["device_id"].as_str().filter(|d| !d.is_empty()) {
                    config["device_id"] = json!(id);
                }
                let secret = json!({"token": token, "key": key});
                Ok(Paired::Done(PairedSource { config: config.to_string(), secret: secret.to_string(), name: "Fire TV".into() }))
            }
            other => Err(Error::Unsupported(format!("unknown step {other}"))),
        }
    }
}

module!(FireTv);
