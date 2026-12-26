//! The stream of events (`eventManager.cgi?action=attach`), as it comes: an HTTP answer without an
//! end, in chunks or not, whose parts are `Code=VideoMotion;action=Start;index=0;data={…}` or
//! `Heartbeat`. The parts are cut at the boundaries: their lengths are wrong on some firmwares.

use breezone_module_sdk::{serde_json, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// From 0; a doorbell says -1.
    pub index: i64,
    pub what: &'static str,
    /// Started or over; none when it only says it happened.
    pub on: Option<bool>,
}

/// What a part says of a camera; none for the disks, the network, the clock…
pub fn event(part: &str) -> Option<Event> {
    let text = part[part.find("Code=")?..].trim();
    let (head, data) = text.split_once(";data=").unwrap_or((text, ""));
    let field = |k: &str| head.split(';').find_map(|f| f.trim().strip_prefix(k)?.strip_prefix('='));
    let data: Value = serde_json::from_str(data).unwrap_or(Value::Null);
    let object = data["Object"]["ObjectType"].as_str().unwrap_or_default().to_lowercase();
    let what = match (field("Code")?, object.as_str()) {
        ("VideoMotion", _) => "motion",
        ("SmartMotionHuman", _) | ("CrossLineDetection" | "CrossRegionDetection", "human") => "person",
        ("SmartMotionVehicle", _) | ("CrossLineDetection" | "CrossRegionDetection", "vehicle") => "vehicle",
        ("CrossLineDetection", _) => "line_crossing",
        ("CrossRegionDetection", _) => "intrusion",
        // The button of a doorbell; the other states are its door, or a call.
        ("BackKeyLight" | "PhoneCallDetect", _) => {
            let state = data["State"].as_i64().or(data["State"].as_str().and_then(|s| s.parse().ok()));
            matches!(state, Some(1 | 2)).then_some("ring")?
        }
        _ => return None,
    };
    let on = match field("action")?.to_lowercase().as_str() {
        "start" => Some(true),
        "stop" => Some(false),
        _ => None,
    };
    Some(Event { index: field("index")?.parse().ok()?, what, on })
}

/// More than this waiting for its end is not an event.
const MAX_BYTES: usize = 256 << 10;

fn find(data: &[u8], what: &[u8]) -> Option<usize> {
    data.windows(what.len()).position(|w| w == what)
}

#[derive(Default)]
pub struct Stream {
    raw: Vec<u8>,
    body: Vec<u8>,
    boundary: Vec<u8>,
    chunked: bool,
}

impl Stream {
    /// The bytes read: the parts they end, or the HTTP status that refused the stream (0 when it
    /// has ended).
    pub fn feed(&mut self, data: &[u8]) -> Result<Vec<String>, u16> {
        self.raw.extend_from_slice(data);
        if self.raw.len() + self.body.len() > MAX_BYTES {
            return Err(0);
        }
        if self.boundary.is_empty() {
            let Some(end) = find(&self.raw, b"\r\n\r\n") else { return Ok(vec![]) };
            let head = String::from_utf8_lossy(&self.raw[..end]).into_owned();
            let lower = head.to_lowercase();
            let status = head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            if status != 200 {
                return Err(status);
            }
            let given =
                lower.find("boundary=").and_then(|at| head.get(at + 9..)?.split([';', '\r', '\n']).next()).map(|b| b.trim().trim_matches('"').trim_start_matches("--").to_string());
            self.boundary = format!("--{}", given.filter(|b| !b.is_empty()).unwrap_or_else(|| "myboundary".into())).into_bytes();
            self.chunked = lower.contains("transfer-encoding: chunked");
            self.raw.drain(..end + 4);
        }
        if self.chunked {
            self.unchunk()?;
        } else {
            self.body.append(&mut self.raw);
        }
        Ok(self.parts())
    }

    fn unchunk(&mut self) -> Result<(), u16> {
        let mut at = 0;
        while let Some(line) = find(&self.raw[at..], b"\r\n") {
            let size = std::str::from_utf8(&self.raw[at..at + line]).ok().and_then(|s| usize::from_str_radix(s.split(';').next()?.trim(), 16).ok()).ok_or(0u16)?;
            if size == 0 || size > MAX_BYTES {
                return Err(0);
            }
            let start = at + line + 2;
            if self.raw.len() < start + size + 2 {
                break;
            }
            self.body.extend_from_slice(&self.raw[start..start + size]);
            at = start + size + 2;
        }
        self.raw.drain(..at);
        Ok(())
    }

    /// The parts that are whole. The last one is so when its text ends with a line, or with the
    /// brace of its data: the next boundary may come only with the next event.
    fn parts(&mut self) -> Vec<String> {
        let mut out = vec![];
        while let Some(begin) = find(&self.body, &self.boundary) {
            let start = begin + self.boundary.len();
            let next = find(&self.body[start..], &self.boundary).map(|n| start + n);
            let end = next.unwrap_or(self.body.len());
            let part = String::from_utf8_lossy(&self.body[start..end]).into_owned();
            let whole = next.is_some() || part.find("Code=").is_some_and(|at| ended(&part[at..])) || part.trim_end().ends_with("Heartbeat");
            if !whole {
                self.body.drain(..begin);
                return out;
            }
            out.push(part);
            self.body.drain(..end);
        }
        let keep = self.body.len().saturating_sub(self.boundary.len() - 1);
        self.body.drain(..keep);
        out
    }
}

fn ended(text: &str) -> bool {
    match text.split_once(";data=") {
        Some((_, data)) => serde_json::from_str::<Value>(data.trim()).is_ok(),
        None => text.ends_with('\n'),
    }
}
