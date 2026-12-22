//! What a camera tells: the answers of a connection kept open, and the topics of each maker, as
//! `onvif-parsers` (Home Assistant) knows them.

use breezone_module_sdk::json;
use breezone_module_sdk::Value;
use roxmltree::{Document, Node};

/// More than this waiting for its end is not an answer.
const MAX_BYTES: usize = 2 << 20;

#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    /// The names its source goes by (video source, its configuration).
    pub sources: Vec<String>,
    /// "motion" | "person" | "vehicle" | "animal" | "line_crossing" | "intrusion" | "ring"
    pub event: &'static str,
    pub active: bool,
    /// Tells a moment, not a state: nothing says it is over.
    pub moment: bool,
}

pub fn named<'a, 'i>(n: Node<'a, 'i>, tag: &str) -> Option<Node<'a, 'i>> {
    n.descendants().find(|c| c.tag_name().name() == tag)
}

pub fn text(n: Node<'_, '_>, tag: &str) -> Option<String> {
    named(n, tag)?.text().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

fn yes(v: &str) -> bool {
    matches!(v.to_lowercase().as_str(), "true" | "1" | "active")
}

/// "tns1:RuleEngine/CellMotionDetector/Motion" without the prefixes, which each camera chooses.
fn plain(topic: &str) -> String {
    topic.trim().trim_end_matches(['/', '.']).split('/').map(|p| p.rsplit(':').next().unwrap_or(p)).collect::<Vec<_>>().join("/")
}

/// The events of a `PullMessages` answer.
pub fn told(xml: &str) -> Vec<Told> {
    let Ok(doc) = Document::parse(xml) else { return vec![] };
    doc.descendants().filter(|n| n.tag_name().name() == "NotificationMessage").flat_map(message).collect()
}

fn items<'a>(message: Node<'a, '_>, part: &str) -> Vec<(&'a str, &'a str)> {
    let Some(part) = message.descendants().find(|n| n.tag_name().name() == part) else { return vec![] };
    part.children().filter(|n| n.tag_name().name() == "SimpleItem").filter_map(|i| Some((i.attribute("Name")?, i.attribute("Value")?))).collect()
}

fn message(n: Node<'_, '_>) -> Vec<Told> {
    let topic = plain(&text(n, "Topic").unwrap_or_default());
    let sources: Vec<String> = items(n, "Source")
        .into_iter()
        .filter(|(k, _)| matches!(*k, "VideoSourceToken" | "VideoSourceConfigurationToken" | "VideoSource" | "Source"))
        .map(|(_, v)| v.to_string())
        .collect();
    let data = items(n, "Data");
    // What it was when asked, not something that happens now.
    let initial = n.descendants().any(|m| m.attribute("PropertyOperation") == Some("Initialized"));
    let one = |event: &'static str, active: bool, moment: bool| Told { sources: sources.clone(), event, active, moment };
    // Tapo: one topic for many things, told apart by the name of the value.
    let named: Vec<Told> = data
        .iter()
        .filter_map(|(k, v)| {
            let event = match *k {
                "IsPeople" => "person",
                "IsVehicle" => "vehicle",
                "IsPet" => "animal",
                "IsLineCross" => "line_crossing",
                "IsIntrusion" => "intrusion",
                _ => return None,
            };
            Some(one(event, yes(v), false))
        })
        .collect();
    if !named.is_empty() {
        return named;
    }
    // Ajax: what is seen now, among several.
    if topic == "RuleEngine/ObjectDetection/Object" {
        let seen = data.iter().find(|(k, _)| *k == "ClassTypes").map(|(_, v)| *v).unwrap_or_default();
        return [("Human", "person"), ("Vehicle", "vehicle"), ("Pet", "animal")]
            .into_iter()
            .map(|(class, event)| one(event, seen.split([' ', ',']).any(|c| c == class), false))
            .collect();
    }
    let event = match topic.as_str() {
        "RuleEngine/CellMotionDetector/Motion"
        | "RuleEngine/MotionRegionDetector/Motion"
        | "RuleEngine/MotionDetector/Detection"
        | "RuleEngine/PirMotionDetector/Detection"
        | "VideoSource/MotionAlarm"
        | "Device/Trigger/MotionDetector" => "motion",
        "RuleEngine/FieldDetector/ObjectsInside" => "intrusion",
        "RuleEngine/FaceDetector/Face" | "RuleEngine/MyRuleDetector/PeopleDetect" | "RuleEngine/MyRuleDetector/FaceDetect" | "UserAlarm/IVA/HumanShapeDetect" => "person",
        "RuleEngine/MyRuleDetector/VehicleDetect" => "vehicle",
        "RuleEngine/MyRuleDetector/DogCatDetect" => "animal",
        "RuleEngine/MyRuleDetector/Visitor" | "RuleEngine/RingDetector/Detection" => "ring",
        "RuleEngine/LineDetector/Crossed" if initial => return vec![],
        "RuleEngine/LineDetector/Crossed" => return vec![one("line_crossing", true, true)],
        _ => return vec![],
    };
    if initial && event == "ring" {
        return vec![];
    }
    data.first().map(|(_, v)| vec![one(event, yes(v), false)]).unwrap_or_default()
}

/// Whether the topics a camera has (`GetEventProperties`) tell a visitor who rings.
pub fn rings(xml: &str) -> bool {
    Document::parse(xml).is_ok_and(|d| d.descendants().any(|n| matches!(n.tag_name().name(), "Visitor" | "RingDetector")))
}

/// The HTTP answers of a connection kept open, in the pieces they come in.
#[derive(Default)]
pub struct Reader(Vec<u8>);

#[derive(Debug, PartialEq)]
pub struct Reply {
    pub status: u16,
    pub body: String,
    /// The camera ends the connection after it.
    pub closes: bool,
}

fn find(data: &[u8], what: &[u8]) -> Option<usize> {
    data.windows(what.len()).position(|w| w == what)
}

impl Reader {
    /// The answer the bytes read end, if they do; an error when it is not one.
    pub fn feed(&mut self, data: &[u8]) -> Result<Option<Reply>, ()> {
        self.0.extend_from_slice(data);
        if self.0.len() > MAX_BYTES {
            return Err(());
        }
        let Some(end) = find(&self.0, b"\r\n\r\n") else { return Ok(None) };
        let head = String::from_utf8_lossy(&self.0[..end]).to_lowercase();
        let status = head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).ok_or(())?;
        let header = |name: &str| head.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(':').map(str::trim));
        let start = end + 4;
        if status == 100 {
            self.0.drain(..start);
            return self.feed(&[]);
        }
        let (body, used) = if header("transfer-encoding").is_some_and(|t| t.contains("chunked")) {
            let Some(got) = unchunk(&self.0[start..])? else { return Ok(None) };
            (got.0, start + got.1)
        } else {
            let length: usize = match header("content-length") {
                Some(l) => l.parse().map_err(|_| ())?,
                // Neither: an old camera ends the connection to say so; its envelope does too.
                None => {
                    let body = &self.0[start..];
                    let last = body.iter().rposition(|b| *b == b'<').map(|i| body[i..].trim_ascii_end());
                    if !last.is_some_and(|t| t.starts_with(b"</") && t.ends_with(b"Envelope>")) {
                        return Ok(None);
                    }
                    body.len()
                }
            };
            if self.0.len() < start + length {
                return Ok(None);
            }
            (self.0[start..start + length].to_vec(), start + length)
        };
        let closes = header("connection").map_or(head.starts_with("http/1.0"), |c| c.contains("close"));
        self.0.drain(..used);
        Ok(Some(Reply { status, body: String::from_utf8_lossy(&body).into_owned(), closes }))
    }
}

/// The text of a chunked body and the bytes it took, once whole.
fn unchunk(data: &[u8]) -> Result<Option<(Vec<u8>, usize)>, ()> {
    let (mut out, mut at) = (vec![], 0);
    loop {
        let Some(line) = find(&data[at..], b"\r\n") else { return Ok(None) };
        let size = std::str::from_utf8(&data[at..at + line]).ok().and_then(|s| usize::from_str_radix(s.split(';').next()?.trim(), 16).ok()).filter(|s| *s <= MAX_BYTES).ok_or(())?;
        let start = at + line + 2;
        if data.len() < start + size + 2 {
            return Ok(None);
        }
        out.extend_from_slice(&data[start..start + size]);
        at = start + size + 2;
        if size == 0 {
            return Ok(Some((out, at)));
        }
    }
}

/// What the network search heard: "host:port" of its ONVIF service, and what it calls itself.
pub fn announced(xml: &str, from: &str) -> Option<(String, String, Value)> {
    let doc = Document::parse(xml).ok()?;
    let m = named(doc.root(), "ProbeMatch")?;
    let service =
        text(m, "XAddrs")?.split_whitespace().filter_map(|x| x.strip_prefix("http://")?.split('/').next().map(str::to_string)).find(|a| a.split(':').next() == Some(from))?;
    let scopes = text(m, "Scopes").unwrap_or_default();
    // Printers answer the same question.
    if !scopes.contains("onvif://") {
        return None;
    }
    let scope = |k: &str| scopes.split_whitespace().find_map(|s| s.split(&format!("onvif.org/{k}/")).nth(1)).map(unescape).unwrap_or_default();
    let (name, hardware) = (scope("name"), scope("hardware"));
    let title = if hardware.is_empty() || name.contains(&hardware) { name } else { format!("{name} {hardware}").trim().to_string() };
    Some((service, title, json!(scopes)))
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).replace('_', " ")
}
