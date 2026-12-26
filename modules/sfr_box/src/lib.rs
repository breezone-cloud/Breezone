//! SFR Box (and RED): who is home by the devices on its network, and its connection, through its
//! local interface.
//!
//!   GET {box}/api/1.0/?method=ns.method[&token=…]
//!       → <rsp stat="ok"><ns …/></rsp> or <rsp stat="fail"><err code msg/></rsp>
//!   auth.getToken → a token, then auth.checkToken with
//!       hash = HMAC-SHA256(token, sha256(user)) + HMAC-SHA256(token, sha256(password)), in hex;
//!       codes 115 and 901: a token is wanted; 204: refused.

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Found, Result, State, Value};
use hmac::{Hmac, KeyInit, Mac};
use home_box::{Follow, Host, Line};
use sha2::{Digest, Sha256};
use std::cell::{Cell, RefCell};

const ADDRESS: &str = "192.168.1.1";
const TIMEOUT_MS: u32 = 10_000;

pub struct SfrBox {
    base: String,
    password: Option<String>,
    token: RefCell<Option<String>>,
    refused: Cell<bool>,
    follow: Follow,
}

/// What the box answers: the attributes of each element, or the code of its refusal.
enum Said {
    Elements(Vec<State>),
    Refused(u32),
}

fn ask(base: &str, method: &str, more: &str, timeout_ms: u32) -> Result<Said> {
    let a = host::request("GET", &format!("{base}/api/1.0/?method={method}{more}"), &[], None, timeout_ms)?;
    let text = String::from_utf8_lossy(&a.body);
    let foreign = || Error::Unreachable("no SFR Box answers at this address".into());
    let doc = roxmltree::Document::parse(text.trim()).map_err(|_| foreign())?;
    let root = doc.root_element();
    if root.tag_name().name() != "rsp" {
        return Err(foreign());
    }
    let elements: Vec<roxmltree::Node<'_, '_>> = root.children().filter(roxmltree::Node::is_element).collect();
    if root.attribute("stat") == Some("ok") {
        return Ok(Said::Elements(elements.iter().map(|e| e.attributes().map(|a| (a.name().to_string(), json!(a.value().trim()))).collect()).collect()));
    }
    Ok(Said::Refused(elements.first().and_then(|e| e.attribute("code")?.parse().ok()).unwrap_or(0)))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash(token: &str, user: &str, password: &str) -> Option<String> {
    let of = |v: &str| {
        let mut mac = Hmac::<Sha256>::new_from_slice(token.as_bytes()).ok()?;
        mac.update(hex(&Sha256::digest(v.as_bytes())).as_bytes());
        Some(hex(&mac.finalize().into_bytes()))
    };
    Some(format!("{}{}", of(user)?, of(password)?))
}

fn text(s: &State, k: &str) -> Option<String> {
    s.get(k).and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_string)
}

impl SfrBox {
    /// What anyone on the network may read.
    fn open_to_all(&self, method: &str) -> Result<State> {
        match ask(&self.base, method, "", TIMEOUT_MS)? {
            Said::Elements(e) => Ok(e.into_iter().next().unwrap_or_default()),
            Said::Refused(code) => Err(Error::Unreachable(format!("the SFR Box refuses {method} ({code})"))),
        }
    }

    fn login(&self) -> Result<String> {
        let refused = || Error::Invalid("the SFR Box refuses the password".into());
        let password = self.password.as_deref().ok_or_else(|| Error::Invalid("the SFR Box asks its password to list the devices of its network".into()))?;
        if self.refused.get() {
            return Err(refused());
        }
        let challenge = self.open_to_all("auth.getToken")?;
        if text(&challenge, "method").is_some_and(|m| m != "passwd" && m != "all") {
            return Err(Error::Invalid("the SFR Box only accepts its button: allow the password in its page, Maintenance › Administration".into()));
        }
        let token = text(&challenge, "token").ok_or_else(|| Error::Unreachable("the SFR Box gives no token".into()))?;
        let proof = hash(&token, "admin", password).ok_or_else(refused)?;
        match ask(&self.base, "auth.checkToken", &format!("&token={token}&hash={proof}"), TIMEOUT_MS)? {
            Said::Elements(e) => {
                let token = e.first().and_then(|a| text(a, "token")).unwrap_or(token);
                self.token.replace(Some(token.clone()));
                Ok(token)
            }
            Said::Refused(204) => {
                self.refused.set(true);
                Err(refused())
            }
            Said::Refused(code) => Err(Error::Unreachable(format!("the SFR Box refuses the login ({code})"))),
        }
    }

    /// The devices of its network: open to all on some firmwares, with a token on others.
    fn hosts(&self) -> Result<Vec<Host>> {
        for attempt in 0..3 {
            let token = self.token.borrow().clone().map(|t| format!("&token={t}")).unwrap_or_default();
            match ask(&self.base, "lan.getHostsList", &token, TIMEOUT_MS)? {
                Said::Elements(list) => return Ok(hosts(&list)),
                // A token lives five minutes.
                Said::Refused(115 | 204 | 901) if attempt < 2 => {
                    self.token.replace(None);
                    self.login()?;
                }
                Said::Refused(code) => return Err(Error::Unreachable(format!("the SFR Box refuses lan.getHostsList ({code})"))),
            }
        }
        Err(Error::Unreachable("the SFR Box does not keep the session".into()))
    }

    fn line(&self) -> Result<Line> {
        let wan = self.open_to_all("wan.getInfo")?;
        Ok(Line { online: Some(text(&wan, "status").as_deref() == Some("up")), ..Line::default() })
    }
}

fn hosts(list: &[State]) -> Vec<Host> {
    let of = |h: &State| {
        let mac = home_box::mac(&text(h, "mac")?)?;
        Some(Host {
            name: text(h, "name").unwrap_or_else(|| mac.clone()),
            ip: text(h, "ip"),
            phone: false,
            // Older firmwares only list those that are there.
            active: text(h, "status").is_none_or(|s| s == "online"),
            mac,
        })
    };
    list.iter().filter_map(of).collect()
}

impl Driver for SfrBox {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        Ok(SfrBox {
            base: format!("http://{}", home_box::address(&config, Some(ADDRESS))?),
            password: secret.as_ref().and_then(|s| s["password"].as_str()).filter(|p| !p.is_empty()).map(str::to_string),
            token: RefCell::default(),
            refused: Cell::new(false),
            follow: Follow::open(&config)?,
        })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.open_to_all("system.getInfo")?;
        let mut devices = self.line()?.devices();
        devices.extend(self.follow.devices(&self.hosts()?)?);
        // Its MAC address is hidden on some.
        let identity = text(&info, "mac_addr").and_then(|m| home_box::mac(&m)).or_else(|| text(&info, "serial_number"));
        let model = text(&info, "product_id").and_then(|p| p.split('-').next().map(|m| format!("SFR Box ({m})"))).unwrap_or_else(|| "SFR Box".into());
        Ok(Described { model, firmware: text(&info, "version_mainfirmware"), identity, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = self.line()?.states();
        out.extend(self.follow.states(&self.hosts()?));
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let h = host_.split(':').next().unwrap_or(host_);
        let Said::Elements(e) = ask(&format!("http://{h}"), "system.getInfo", "", 3_000).ok()? else { return None };
        let info = e.first().filter(|i| i.contains_key("product_id"))?;
        Some(Found {
            model: "SFR Box".into(),
            note: Some("mot de passe administrateur de la SFR Box".into()),
            device_id: text(info, "mac_addr").and_then(|m| home_box::mac(&m)).or_else(|| text(info, "serial_number")),
            firmware: text(info, "version_mainfirmware"),
            ..Found::default()
        })
    }
}

module!(SfrBox);

#[cfg(test)]
mod tests;
