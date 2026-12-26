//! Freebox: who is home by the devices on its network, its connection and its Wi-Fi, and what a
//! Freebox Delta drives (door contacts, motion detectors, shutters, alarm), through the local API
//! of Freebox OS.
//!
//!   GET  {box}/api_version                        → api_base_url, api_version, device_name, uid
//!   POST {api}/login/authorize/                   → app_token, track_id; accepted on the box
//!   GET  {api}/login/authorize/{track_id}         → status: pending, granted, denied, timeout
//!   GET  {api}/login/ → challenge ; POST {api}/login/session/ {app_id, password: HMAC-SHA1}
//!   then `X-Fbx-App-Auth: <session>` ; 403 `auth_required` once it expired
//!   GET  {api}/lan/browser/interfaces/, {api}/lan/browser/{interface}/
//!   GET  {api}/connection/ ; GET, PUT {api}/wifi/config/
//!   GET  {api}/home/tileset/all ; PUT {api}/home/endpoints/{node}/{endpoint}

mod home;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Paired, PairedSource, Result, State, Value};
use hmac::{Hmac, KeyInit, Mac};
use home::Node;
use home_box::{Follow, Host, Line};
use sha1::Sha1;
use std::cell::{Cell, RefCell};

const APP_ID: &str = "fr.breezone.hub";
const TIMEOUT_MS: u32 = 8_000;
/// How long a pairing waits for the box to be touched, in steps of 2 s.
const PROMPT_STEPS: u32 = 21;

pub struct Freebox {
    base: String,
    token: String,
    api: RefCell<Option<Api>>,
    session: RefCell<Option<String>>,
    follow: Follow,
    /// The Freebox drives home devices: asked at each reading only then.
    home: Cell<Option<bool>>,
    nodes: RefCell<Vec<Node>>,
}

#[derive(Debug, Clone)]
struct Api {
    url: String,
    name: String,
    uid: Option<String>,
}

/// What a box answers without a session.
fn version(base: &str) -> Result<Api> {
    let a = host::request("GET", &format!("{base}/api_version"), &[], None, TIMEOUT_MS)?;
    let v = a.json().ok().filter(|v| a.status == 200 && v["api_base_url"].is_string());
    let v = v.ok_or_else(|| Error::Unreachable("no Freebox answers at this address".into()))?;
    let major = v["api_version"].as_str().unwrap_or_default().split('.').next().unwrap_or_default().to_string();
    Ok(Api {
        url: format!("{base}{}v{major}", v["api_base_url"].as_str().unwrap_or("/api/")),
        name: v["box_model_name"].as_str().or(v["device_name"].as_str()).unwrap_or("Freebox").to_string(),
        uid: v["uid"].as_str().map(str::to_string),
    })
}

fn sign(token: &str, challenge: &str) -> String {
    let mut m = <Hmac<Sha1> as KeyInit>::new_from_slice(token.as_bytes()).expect("any key length");
    m.update(challenge.as_bytes());
    m.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

/// The result of an answer, or why it is refused.
fn result(status: u16, v: &Value) -> Result<Value> {
    if v["success"] == true {
        return Ok(v["result"].clone());
    }
    Err(match v["error_code"].as_str().unwrap_or_default() {
        "insufficient_rights" => Error::Invalid("Freebox: this needs a right Breezone does not have (Freebox OS › Settings › Access management › Applications)".into()),
        "invalid_token" => Error::Invalid("Freebox: Breezone is no longer among its applications, remove it then add it again".into()),
        "pending_token" => Error::Invalid("Freebox: accept Breezone on the screen of the box".into()),
        code => Error::Unreachable(format!("Freebox: {} ({code}, HTTP {status})", v["msg"].as_str().unwrap_or("unexpected answer"))),
    })
}

impl Freebox {
    fn of(base: String, token: String, follow: Follow) -> Self {
        Freebox { base, token, api: RefCell::default(), session: RefCell::default(), follow, home: Cell::new(None), nodes: RefCell::default() }
    }

    fn api(&self) -> Result<Api> {
        if self.api.borrow().is_none() {
            self.api.replace(Some(version(&self.base)?));
        }
        Ok(self.api.borrow().clone().expect("just read"))
    }

    fn login(&self) -> Result<String> {
        let api = self.api()?;
        let a = host::request("GET", &format!("{}/login/", api.url), &[], None, TIMEOUT_MS)?;
        let challenge = result(a.status, &a.json()?)?["challenge"].as_str().unwrap_or_default().to_string();
        let body = json!({"app_id": APP_ID, "password": sign(&self.token, &challenge)}).to_string();
        let a = host::request("POST", &format!("{}/login/session/", api.url), &[("Content-Type", "application/json")], Some(body.as_bytes()), TIMEOUT_MS)?;
        let session = result(a.status, &a.json()?)?["session_token"].as_str().map(str::to_string);
        let session = session.ok_or_else(|| Error::Unreachable("Freebox: no session".into()))?;
        self.session.replace(Some(session.clone()));
        Ok(session)
    }

    fn call(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value> {
        let url = format!("{}{path}", self.api()?.url);
        let body = body.map(|b| b.to_string());
        for attempt in 0..2 {
            let kept = self.session.borrow().clone();
            let session = match kept {
                Some(s) => s,
                None => self.login()?,
            };
            let a = host::request(method, &url, &[("X-Fbx-App-Auth", &session), ("Content-Type", "application/json")], body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
            let v = a.json()?;
            if attempt == 0 && matches!(v["error_code"].as_str(), Some("auth_required" | "invalid_session")) {
                self.session.replace(None);
                continue;
            }
            return result(a.status, &v);
        }
        Err(Error::Unreachable("Freebox: it does not keep the session".into()))
    }

    fn get(&self, path: &str) -> Result<Value> {
        self.call("GET", path, None)
    }

    fn hosts(&self) -> Result<Vec<Host>> {
        let mut out: Vec<Host> = vec![];
        for i in self.get("/lan/browser/interfaces/")?.as_array().into_iter().flatten() {
            // The network of the guests is one of them: they are not of the home.
            let Some(name) = i["name"].as_str().filter(|n| !n.contains("guest") && i["host_count"] != 0) else { continue };
            for h in self.get(&format!("/lan/browser/{name}/"))?.as_array().into_iter().flatten() {
                let Some(mac) = h["l2ident"]["id"].as_str().and_then(home_box::mac) else { continue };
                let v4 = |active: bool| h["l3connectivities"].as_array().into_iter().flatten().find(|c| c["af"] == "ipv4" && (!active || c["active"] == true));
                out.push(Host {
                    name: h["primary_name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&mac).to_string(),
                    ip: v4(true).or_else(|| v4(false)).and_then(|c| c["addr"].as_str()).map(str::to_string),
                    phone: h["host_type"] == "smartphone",
                    active: h["active"] == true,
                    mac,
                });
            }
        }
        Ok(out)
    }

    fn line(&self) -> Result<Line> {
        let c = self.get("/connection/")?;
        // Reading the Wi-Fi needs no right; a box without Wi-Fi does not answer.
        let wifi = self.get("/wifi/config/").ok().and_then(|w| w["enabled"].as_bool());
        let bits = |k: &str| c[k].as_f64().map(|bytes| bytes * 8.0);
        Ok(Line { online: c["state"].as_str().map(|s| s == "up"), download: bits("rate_down"), upload: bits("rate_up"), wifi, guest_wifi: None })
    }

    /// The devices of the home a Delta drives; most boxes have none.
    fn home(&self) -> Result<Vec<Node>> {
        if self.home.get() == Some(false) {
            return Ok(vec![]);
        }
        let nodes = match self.get("/home/tileset/all") {
            Ok(v) => home::nodes(&v),
            // Not a Delta, or its right is off.
            Err(e) if self.home.get().is_none() => {
                host::log("info", &format!("no home devices: {e:?}"));
                vec![]
            }
            Err(e) => return Err(e),
        };
        self.home.set(Some(!nodes.is_empty()));
        self.nodes.replace(nodes.clone());
        Ok(nodes)
    }
}

impl Driver for Freebox {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = home_box::address(&config, None)?;
        let token = secret.and_then(|s| s.as_str().or(s["app_token"].as_str()).map(str::to_string)).filter(|t| !t.is_empty());
        let token = token.ok_or_else(|| Error::Invalid("Freebox: Breezone is not paired with it, remove it then add it again".into()))?;
        Ok(Freebox::of(format!("http://{host_}"), token, Follow::open(&config)?))
    }

    fn describe(&self) -> Result<Described> {
        self.api.replace(None);
        self.home.set(None);
        let api = self.api()?;
        let mut devices = self.line()?.devices();
        devices.extend(self.follow.devices(&self.hosts()?)?);
        devices.extend(self.home()?.iter().map(Node::device));
        Ok(Described { model: api.name, firmware: None, identity: api.uid, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = self.line()?.states();
        out.extend(self.follow.states(&self.hosts()?));
        out.extend(self.home()?.iter().filter_map(|n| Some((n.reference(), n.state()?))));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if (reference, trait_name, action) == (home_box::WIFI, "generic.switch", "set") {
            return self.call("PUT", "/wifi/config/", Some(json!({"enabled": home_box::on(params)?}))).map(|_| ());
        }
        if self.nodes.borrow().is_empty() {
            self.home()?;
        }
        let node = self.nodes.borrow().iter().find(|n| n.reference() == reference).cloned();
        let (endpoint, value) = node
            .and_then(|n| n.command(trait_name, action, params).map(|(e, v)| ((n.id, e), v)))
            .ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
        self.call("PUT", &format!("/home/endpoints/{}/{}", endpoint.0, endpoint.1), Some(json!({"value": value}))).map(|_| ())
    }

    fn diagnostic(&self) -> Result<Value> {
        let hosts = self.hosts()?;
        Ok(json!({
            "box": self.api()?.name,
            "devices": hosts.iter().map(|h| json!({"name": h.name, "there": h.active, "phone": h.phone})).collect::<Vec<_>>(),
            "home": self.get("/home/tileset/all").map(|v| home::kinds(&v)).unwrap_or(Value::Null),
        }))
    }

    /// Asks the box, then waits for « ✓ » to be touched on its screen.
    fn pair(step: &str, input: Value) -> Result<Paired> {
        if step != "link" {
            return Err(Error::Unsupported(format!("unknown step {step}")));
        }
        let host_ = home_box::address(&input, None)?;
        let api = version(&format!("http://{host_}"))?;
        let app = json!({"app_id": APP_ID, "app_name": "Breezone", "app_version": "1", "device_name": "Breezone"}).to_string();
        let a = host::request("POST", &format!("{}/login/authorize/", api.url), &[("Content-Type", "application/json")], Some(app.as_bytes()), TIMEOUT_MS)?;
        let asked = result(a.status, &a.json()?)?;
        let token = asked["app_token"].as_str().unwrap_or_default().to_string();
        let track = asked["track_id"].as_i64().unwrap_or_default();
        for _ in 0..PROMPT_STEPS {
            host::wait(2_000);
            let a = host::request("GET", &format!("{}/login/authorize/{track}", api.url), &[], None, TIMEOUT_MS)?;
            match result(a.status, &a.json()?)?["status"].as_str() {
                Some("granted") => return Ok(Paired::Done(PairedSource { config: json!({"host": host_, "device_id": api.uid}).to_string(), secret: token, name: api.name })),
                Some("denied") => return Err(Error::Invalid("Freebox: Breezone was refused on the screen of the box".into())),
                Some("pending") => {}
                _ => break,
            }
        }
        Ok(Paired::Waiting(
            match input["lang"].as_str() {
                Some("en") => "Click « Add » again, then accept Breezone on the screen of the Freebox within 40 seconds (with the arrow, or ✓).",
                Some("es") => "Haga clic de nuevo en «Añadir» y acepte Breezone en la pantalla de la Freebox en 40 segundos (con la flecha, o ✓).",
                _ => "Cliquez à nouveau sur « Ajouter », puis acceptez Breezone sur l'écran de la Freebox dans les 40 secondes (avec la flèche, ou ✓).",
            }
            .into(),
        ))
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        let h = host_.split(':').next().unwrap_or(host_);
        announced?;
        let api = version(&format!("http://{h}")).ok()?;
        Some(Found {
            model: api.name,
            host: Some(h.into()),
            note: Some("acceptez Breezone sur l'écran de la Freebox pour l'ajouter".into()),
            device_id: api.uid,
            ..Found::default()
        })
    }
}

module!(Freebox);

#[cfg(test)]
mod tests;
