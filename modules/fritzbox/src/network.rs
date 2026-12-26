//! The network of a FRITZ!Box: the devices it has there, its connection and the Wi-Fi of its
//! guests, through TR-064 (SOAP, port 49000), which AVM documents. A user of the box with the right
//! to its settings; nothing else is asked of the box when it has not.
//!
//!   GET  /tr64desc.xml                                    → the services: type, controlURL
//!   POST {control} Hosts:1#X_AVM-DE_GetHostListPath       → the path of the list of the devices
//!   POST {control} WLANConfiguration:<last>#GetInfo, SetEnable   the Wi-Fi of the guests
//!   POST /igdupnp/control/WANIPConn1 #GetStatusInfo       → connected (no password)
//!   POST /igdupnp/control/WANCommonIFC1 #GetAddonInfos    → bytes per second (no password)

use breezone_module_sdk::{host, Error, Result};
use home_box::{Host, Line};
use md5::{Digest, Md5};
use std::cell::RefCell;
use std::collections::HashMap;

const PORT: u16 = 49000;
const TIMEOUT_MS: u32 = 10_000;

#[derive(Debug, Clone)]
struct Service {
    kind: String,
    control: String,
}

pub struct Network {
    base: String,
    user: String,
    password: String,
    hosts: Service,
    guest: Option<Service>,
    /// The last challenge of the box, and how many answers were made with it.
    challenge: RefCell<Option<(HashMap<String, String>, u32)>>,
}

fn md5_hex(s: &str) -> String {
    Md5::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn fields(answer: &host::Answer) -> Option<HashMap<String, String>> {
    let all = answer.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("www-authenticate"));
    let mut rest = all.map(|h| h.value.trim()).find(|v| v.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("digest ")))?.get(7..)?;
    let mut out = HashMap::new();
    while let Some((key, after)) = rest.split_once('=') {
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"').unwrap_or((quoted, "")),
            None => after.split_once(',').unwrap_or((after, "")),
        };
        out.insert(key.trim_matches([',', ' ']).to_lowercase(), value.trim().to_string());
        rest = next;
    }
    out.contains_key("nonce").then_some(out)
}

/// The `Authorization` of a `POST` of `uri`, the `count`th with this challenge.
fn authorization(user: &str, password: &str, uri: &str, challenge: &HashMap<String, String>, count: u32) -> String {
    let get = |k: &str| challenge.get(k).map(String::as_str).unwrap_or_default();
    let (realm, nonce) = (get("realm"), get("nonce"));
    let cnonce = &md5_hex(&format!("{nonce}{count}{}", host::now()))[..16];
    let (ha1, ha2) = (md5_hex(&format!("{user}:{realm}:{password}")), md5_hex(&format!("POST:{uri}")));
    let response = md5_hex(&format!("{ha1}:{nonce}:{count:08x}:{cnonce}:auth:{ha2}"));
    format!(r#"Digest username="{user}", realm="{realm}", nonce="{nonce}", uri="{uri}", response="{response}", algorithm=MD5, qop=auth, nc={count:08x}, cnonce="{cnonce}""#)
}

fn envelope(kind: &str, action: &str, args: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/" xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><u:{action} xmlns:u="{kind}">{args}</u:{action}></s:Body></s:Envelope>"#
    )
}

/// The text of the first element of this name.
fn first(xml: &str, tag: &str) -> Option<String> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let text = doc.descendants().find(|n| n.tag_name().name() == tag)?.text().unwrap_or_default().trim().to_string();
    Some(text)
}

/// The guests' Wi-Fi is the last one of a box that has several.
fn services(xml: &str) -> Option<(Service, Option<Service>)> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let all: Vec<Service> = doc
        .descendants()
        .filter(|n| n.tag_name().name() == "service")
        .filter_map(|n| {
            let text = |t: &str| n.children().find(|c| c.tag_name().name() == t).and_then(|c| c.text()).map(|s| s.trim().to_string());
            Some(Service { kind: text("serviceType")?, control: text("controlURL")? })
        })
        .collect();
    let mut wifis: Vec<&Service> = all.iter().filter(|s| s.kind.contains(":WLANConfiguration:")).collect();
    wifis.sort_by_key(|s| s.kind.rsplit(':').next().and_then(|n| n.parse::<u32>().ok()));
    let guest = (wifis.len() > 1).then(|| wifis[wifis.len() - 1].clone());
    Some((all.iter().find(|s| s.kind.contains(":Hosts:"))?.clone(), guest))
}

impl Network {
    /// The network of the box at `base`; `None` when it does not give it.
    pub fn open(base: &str, user: &str, password: &str) -> Option<Self> {
        let host_ = base.split("://").last()?.split([':', '/']).next()?;
        let base = format!("http://{host_}:{PORT}");
        let a = host::request("GET", &format!("{base}/tr64desc.xml"), &[], None, 5_000).ok().filter(|a| a.status == 200)?;
        let (hosts, guest) = services(&String::from_utf8_lossy(&a.body))?;
        Some(Network { base, user: user.into(), password: password.into(), hosts, guest, challenge: RefCell::default() })
    }

    fn post(&self, control: &str, kind: &str, action: &str, args: &str, auth: Option<&str>) -> Result<host::Answer> {
        let soap = format!("{kind}#{action}");
        let mut headers = vec![("Content-Type", "text/xml; charset=\"utf-8\""), ("SOAPAction", soap.as_str())];
        headers.extend(auth.map(|a| ("Authorization", a)));
        host::request("POST", &format!("{}{control}", self.base), &headers, Some(envelope(kind, action, args).as_bytes()), TIMEOUT_MS)
    }

    /// An action of a service, its answer in XML.
    fn call(&self, s: &Service, action: &str, args: &str) -> Result<String> {
        for attempt in 0..2 {
            let auth = self.challenge.borrow_mut().as_mut().map(|(c, count)| {
                *count += 1;
                authorization(&self.user, &self.password, &s.control, c, *count)
            });
            let asked = auth.is_some();
            let a = self.post(&s.control, &s.kind, action, args, auth.as_deref())?;
            match a.status {
                200..=299 => return Ok(String::from_utf8_lossy(&a.body).to_string()),
                401 if attempt == 0 => {
                    self.challenge.replace(fields(&a).map(|c| (c, 0)));
                }
                401 => return Err(Error::Invalid(format!("the FRITZ!Box refuses its settings to the user `{}`", self.user))),
                code => {
                    let why = first(&String::from_utf8_lossy(&a.body), "errorCode").unwrap_or_default();
                    // 606: the right to the settings is missing.
                    if why == "606" {
                        return Err(Error::Invalid(format!("the FRITZ!Box refuses its settings to the user `{}`", self.user)));
                    }
                    host::log("debug", &format!("{action}: HTTP {code} {why}, signed: {asked}"));
                    return Err(Error::Unreachable(format!("the FRITZ!Box answers {code} to {action}")));
                }
            }
        }
        Err(Error::Unreachable("the FRITZ!Box gives no challenge".into()))
    }

    pub fn hosts(&self) -> Result<Vec<Host>> {
        let xml = self.call(&self.hosts, "X_AVM-DE_GetHostListPath", "")?;
        let link = first(&xml, "NewX_AVM-DE_HostListPath").unwrap_or_default();
        // The box may write its own name in the link: only its path counts.
        let path = link.split_once("://").and_then(|(_, r)| r.find('/').map(|i| r[i..].to_string())).unwrap_or(link);
        let a = host::request("GET", &format!("{}{path}", self.base), &[], None, TIMEOUT_MS)?;
        list(&String::from_utf8_lossy(&a.body)).filter(|_| a.status == 200).ok_or_else(|| Error::Unreachable(format!("the FRITZ!Box answers {} to its device list", a.status)))
    }

    /// What it tells without a password (when its UPnP status is on), and the guests' Wi-Fi.
    pub fn line(&self) -> Line {
        let igd = |control: &str, kind: &str, action: &str| {
            let kind = format!("urn:schemas-upnp-org:service:{kind}:1");
            self.post(&format!("/igdupnp/control/{control}"), &kind, action, "", None).ok().filter(|a| a.status == 200).map(|a| String::from_utf8_lossy(&a.body).to_string())
        };
        let status = igd("WANIPConn1", "WANIPConnection", "GetStatusInfo");
        let rates = igd("WANCommonIFC1", "WANCommonInterfaceConfig", "GetAddonInfos");
        let bits = |tag: &str| rates.as_deref().and_then(|x| first(x, tag)).and_then(|v| v.parse::<f64>().ok()).map(|b| b * 8.0);
        let guest = self.guest.as_ref().and_then(|s| self.call(s, "GetInfo", "").ok()).and_then(|x| first(&x, "NewEnable")).map(|v| v == "1");
        Line {
            online: status.and_then(|x| first(&x, "NewConnectionStatus")).map(|s| s == "Connected"),
            download: bits("NewByteReceiveRate"),
            upload: bits("NewByteSendRate"),
            wifi: None,
            guest_wifi: guest,
        }
    }

    pub fn set_guest_wifi(&self, on: bool) -> Result<()> {
        let s = self.guest.as_ref().ok_or_else(|| Error::Unsupported("this FRITZ!Box has no guest Wi-Fi".into()))?;
        self.call(s, "SetEnable", &format!("<NewEnable>{}</NewEnable>", u8::from(on))).map(|_| ())
    }
}

fn list(xml: &str) -> Option<Vec<Host>> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let items = doc.descendants().filter(|n| n.tag_name().name() == "Item");
    Some(
        items
            .filter_map(|n| {
                let text = |t: &str| n.children().find(|c| c.tag_name().name() == t).and_then(|c| c.text()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
                if text("X_AVM-DE_Guest").as_deref() == Some("1") {
                    return None;
                }
                let mac = text("MACAddress").and_then(|m| home_box::mac(&m))?;
                Some(Host { name: text("HostName").unwrap_or_else(|| mac.clone()), ip: text("IPAddress"), phone: false, active: text("Active").as_deref() == Some("1"), mac })
            })
            .collect(),
    )
}
