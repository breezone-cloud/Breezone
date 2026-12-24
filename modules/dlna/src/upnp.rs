//! The description of a renderer, its SOAP calls, and what it says it plays.

use crate::TIMEOUT_MS;
use breezone_module_sdk::{host, json, Error, Result, State};
use roxmltree::{Document, Node};

pub const AV: &str = "AVTransport";
pub const RC: &str = "RenderingControl";

#[derive(Debug, Clone, PartialEq)]
struct Service {
    name: &'static str,
    kind: String,
    control: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Renderer {
    pub location: String,
    pub udn: String,
    pub name: String,
    pub maker: String,
    pub model: String,
    pub max_volume: i64,
    services: Vec<Service>,
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn unhex(s: &str) -> Option<String> {
    let bytes: Option<Vec<u8>> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect();
    Some(String::from_utf8_lossy(&bytes?).into_owned())
}

fn text(n: Node<'_, '_>, tag: &str) -> String {
    n.children().find(|c| c.tag_name().name() == tag).and_then(|c| c.text()).unwrap_or_default().trim().to_string()
}

fn origin(url: &str) -> Option<&str> {
    let start = url.find("://")? + 3;
    Some(url[start..].find('/').map_or(url, |i| &url[..start + i]))
}

/// An address written in the document at `url`: whole, from the root, or next to it.
pub fn join(url: &str, path: &str) -> String {
    let base = origin(url).unwrap_or(url);
    if path.contains("://") {
        path.to_string()
    } else if path.starts_with('/') {
        format!("{base}{path}")
    } else {
        let folder = url.rfind('/').filter(|i| *i > base.len()).map_or(base, |i| &url[..i]);
        format!("{folder}/{path}")
    }
}

/// The `LOCATION` of an SSDP answer, when it is on the host that answered.
pub fn location(answer: &str, host_: &str) -> Option<String> {
    let url = answer.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case("location")).map(|(_, v)| v.trim())?;
    let at = origin(url)?.split_once("://")?.1;
    (url.starts_with("http://") && at.split(':').next() == Some(host_)).then(|| url.to_string())
}

fn fetch(url: &str) -> Result<String> {
    let a = host::request("GET", url, &[], None, TIMEOUT_MS)?;
    match a.status {
        200 => Ok(String::from_utf8_lossy(&a.body).into_owned()),
        s => Err(Error::Unreachable(format!("DLNA: HTTP {s} for {url}"))),
    }
}

fn parse(xml: &str) -> Result<Document<'_>> {
    // Some end their documents with a zero.
    Document::parse(xml.trim_end_matches('\0').trim_start()).map_err(|e| Error::Unreachable(format!("DLNA: unreadable answer ({e})")))
}

/// The renderer at an address, or at that of its description.
pub fn find(address: &str) -> Result<Renderer> {
    let Some(rest) = address.strip_prefix("http://") else { return search(address) };
    match describe(address) {
        // Many change their port when they restart: it says the new one.
        Err(e @ Error::Unreachable(_)) => search(rest.split(['/', ':']).next().unwrap_or(rest)).map_err(|_| e),
        r => r,
    }
}

fn search(host_: &str) -> Result<Renderer> {
    let s = host::udp(&format!("udp://{host_}:1900"))?;
    let ask = format!("M-SEARCH * HTTP/1.1\r\nHOST: {host_}:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: urn:schemas-upnp-org:device:MediaRenderer:1\r\n\r\n");
    let answer = host::send(s, ask.as_bytes()).and_then(|()| host::receive(s, 3_000));
    host::unsubscribe(s);
    let answer = answer.map_err(|_| Error::Unreachable(format!("DLNA : {host_} n'indique pas sa description ; donnez son adresse complète (http://…/description.xml)")))?;
    let at = location(&String::from_utf8_lossy(&answer), host_).ok_or_else(|| Error::Unreachable("DLNA: no description".into()))?;
    describe(&at)
}

pub fn describe(url: &str) -> Result<Renderer> {
    origin(url).ok_or_else(|| Error::Invalid(format!("{url}: not an address")))?;
    let xml = fetch(url)?;
    let doc = parse(&xml)?;
    // The renderer may be inside another device (a television, a NAS).
    let device = doc
        .descendants()
        .filter(|n| n.tag_name().name() == "device")
        .find(|d| text(*d, "deviceType").contains(":MediaRenderer:"))
        .ok_or_else(|| Error::Unsupported(format!("{url}: not a DLNA player")))?;
    let mut max_volume = 100;
    let mut services = vec![];
    for s in device.children().filter(|c| c.tag_name().name() == "serviceList").flat_map(|l| l.children()).filter(|c| c.tag_name().name() == "service") {
        let kind = text(s, "serviceType");
        let Some(name) = [AV, RC].into_iter().find(|n| kind.contains(&format!(":{n}:"))) else { continue };
        if name == RC {
            max_volume = fetch(&join(url, &text(s, "SCPDURL"))).ok().and_then(|x| loudest(&x)).unwrap_or(100);
        }
        services.push(Service { name, control: join(url, &text(s, "controlURL")), kind });
    }
    if !services.iter().any(|s| s.name == AV) {
        return Err(Error::Unsupported(format!("{url}: a DLNA player that cannot be driven")));
    }
    let name = text(device, "friendlyName");
    Ok(Renderer {
        location: url.to_string(),
        udn: text(device, "UDN").trim_start_matches("uuid:").to_string(),
        name: if name.is_empty() { "DLNA".into() } else { name },
        maker: text(device, "manufacturer"),
        model: text(device, "modelName"),
        max_volume,
        services,
    })
}

/// The top of the scale of its volume.
fn loudest(scpd: &str) -> Option<i64> {
    let doc = parse(scpd).ok()?;
    let v = doc.descendants().filter(|n| n.tag_name().name() == "stateVariable").find(|v| text(*v, "name") == "Volume")?;
    let range = v.children().find(|c| c.tag_name().name() == "allowedValueRange")?;
    text(range, "maximum").parse().ok().filter(|m| *m > 0)
}

impl Renderer {
    pub fn title(&self) -> String {
        let t = if self.model.to_lowercase().starts_with(&self.maker.to_lowercase()) { self.model.clone() } else { format!("{} {}", self.maker, self.model) };
        if t.trim().is_empty() {
            "DLNA".into()
        } else {
            t.trim().to_string()
        }
    }

    /// A module of its own drives it better, or it is not a player for the home.
    pub fn driven_elsewhere(&self) -> bool {
        let (maker, model) = (self.maker.to_lowercase(), self.model.to_lowercase());
        let tv = model.contains("tv") || self.name.to_lowercase().contains("[tv]");
        ["sonos", "bose", "denon", "marantz", "heos", "yamaha", "google", "roku"].iter().any(|m| maker.starts_with(m))
            || maker.starts_with("xbmc")
            || model == "kodi"
            || (tv && ["samsung", "lg", "philips"].iter().any(|m| maker.contains(m)))
    }

    /// Calls an action of a service of its first instance: what it answers, by name.
    pub fn soap(&self, service: &str, action: &str, args: &[(&str, &str)]) -> Result<Vec<(String, String)>> {
        let s = self.services.iter().find(|s| s.name == service).ok_or_else(|| Error::Unsupported(format!("DLNA: no {service}")))?;
        let args: String = [("InstanceID", "0")].iter().chain(args).map(|(k, v)| format!("<{k}>{}</{k}>", escape(v))).collect();
        let kind = &s.kind;
        let body = format!(
            r#"<?xml version="1.0" encoding="utf-8"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:{action} xmlns:u="{kind}">{args}</u:{action}></s:Body></s:Envelope>"#
        );
        let soap_action = format!("\"{kind}#{action}\"");
        let a = host::request("POST", &s.control, &[("Content-Type", "text/xml; charset=\"utf-8\""), ("SOAPAction", &soap_action)], Some(body.as_bytes()), TIMEOUT_MS)?;
        let xml = String::from_utf8_lossy(&a.body).into_owned();
        let doc = parse(&xml);
        if a.status != 200 {
            let said = doc.ok().and_then(|d| {
                let code = d.descendants().find(|n| n.tag_name().name() == "errorCode")?.text()?.to_string();
                Some(match code.trim() {
                    "701" => "DLNA : le lecteur ne peut pas faire cela maintenant".to_string(),
                    "714" | "716" => "DLNA : le lecteur ne sait pas lire ce fichier".to_string(),
                    c => format!("DLNA: {action} refused ({c})"),
                })
            });
            return Err(Error::Invalid(said.unwrap_or_else(|| format!("DLNA: {action}: HTTP {}", a.status))));
        }
        let doc = doc?;
        let answer = doc.descendants().find(|n| n.tag_name().name() == format!("{action}Response"));
        Ok(answer.map(|r| r.children().filter(Node::is_element).map(|c| (c.tag_name().name().to_string(), c.text().unwrap_or_default().to_string())).collect()).unwrap_or_default())
    }
}

pub fn value(answer: &[(String, String)], key: &str) -> Option<String> {
    answer.iter().find(|(k, _)| k == key).map(|(_, v)| v.trim().to_string()).filter(|v| !v.is_empty() && v != "NOT_IMPLEMENTED")
}

/// The title, the artist, the album and the cover of a DIDL-Lite.
pub fn track(didl: &str, location: &str) -> State {
    let mut s = State::new();
    let Ok(doc) = parse(didl) else { return s };
    let get = |tag: &str| doc.descendants().find(|n| n.tag_name().name() == tag).and_then(|n| n.text()).map(str::trim).filter(|t| !t.is_empty());
    for (key, tags) in [("title", ["title", "title"]), ("artist", ["artist", "creator"]), ("album", ["album", "album"])] {
        if let Some(v) = tags.iter().find_map(|t| get(t)) {
            s.insert(key.into(), json!(v));
        }
    }
    if let Some(art) = get("albumArtURI") {
        s.insert("art".into(), json!(join(location, art)));
    }
    s
}
