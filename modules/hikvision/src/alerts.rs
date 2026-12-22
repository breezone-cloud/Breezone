//! The stream of events of a camera (`/ISAPI/Event/notification/alertStream`): an HTTP answer that
//! never ends, made of `EventNotificationAlert` documents and, on some models, of pictures.

/// The text of the first `<tag>` of an XML document (its attributes ignored).
pub fn text(xml: &str, tag: &str) -> Option<String> {
    let inner = blocks(xml, tag).into_iter().next()?;
    let clean = inner.trim().replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
    (!clean.is_empty()).then_some(clean)
}

/// What each `<tag>…</tag>` of an XML document holds, in order.
pub fn blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut out = vec![];
    let mut rest = xml;
    while let Some(at) = rest.find(&open) {
        rest = &rest[at + open.len()..];
        // `<id` is not the beginning of `<idle>`.
        if !rest.starts_with(['>', ' ', '\t', '\r', '\n']) {
            continue;
        }
        let Some(start) = rest.find('>') else { break };
        let Some(end) = rest[start..].find(&close) else { break };
        out.push(&rest[start + 1..start + end]);
        rest = &rest[start + end + close.len()..];
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Alert {
    pub channel: Option<i64>,
    /// "motion" | "person" | "vehicle" | "animal" | "line_crossing" | "intrusion"
    pub event: &'static str,
    pub active: bool,
}

/// What an event says of a camera; none for those that say nothing of what it sees (a disk, the
/// network, the « video loss » a camera repeats as a heartbeat).
pub fn alert(xml: &str) -> Option<Alert> {
    let kind = text(xml, "eventType")?.to_lowercase();
    let event = match kind.as_str() {
        "vmd" | "pir" => "motion",
        "linedetection" => "line_crossing",
        "fielddetection" | "regionentrance" | "regionexiting" => "intrusion",
        "facedetection" => "person",
        _ => return None,
    };
    let target = text(xml, "targetType").or_else(|| text(xml, "detectionTarget")).unwrap_or_default().to_lowercase();
    let event = match target.as_str() {
        "human" => "person",
        "vehicle" => "vehicle",
        "animal" => "animal",
        _ => event,
    };
    let channel = ["channelID", "dynChannelID"].iter().find_map(|t| text(xml, t)?.parse().ok());
    // A camera that gives no state only speaks while it lasts.
    Some(Alert { channel, event, active: text(xml, "eventState").is_none_or(|s| s.eq_ignore_ascii_case("active")) })
}

const BEGIN: &[u8] = b"<EventNotificationAlert";
const END: &[u8] = b"</EventNotificationAlert>";
/// More than this waiting for its end is not an event (nor a picture a camera sends).
const MAX_BYTES: usize = 4 << 20;

fn find(data: &[u8], what: &[u8]) -> Option<usize> {
    data.windows(what.len()).position(|w| w == what)
}

/// The answer as it comes, in pieces.
#[derive(Default)]
pub struct Stream {
    raw: Vec<u8>,
    body: Vec<u8>,
    chunked: bool,
    open: bool,
}

impl Stream {
    /// The bytes read: the documents they end, or the HTTP status that refused the stream (0 when
    /// it is not one).
    pub fn feed(&mut self, data: &[u8]) -> Result<Vec<String>, u16> {
        self.raw.extend_from_slice(data);
        if self.raw.len() + self.body.len() > MAX_BYTES {
            return Err(0);
        }
        if !self.open {
            let Some(end) = find(&self.raw, b"\r\n\r\n") else { return Ok(vec![]) };
            let head = String::from_utf8_lossy(&self.raw[..end]).to_lowercase();
            let status = head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            if status != 200 {
                return Err(status);
            }
            self.chunked = head.contains("transfer-encoding: chunked");
            self.open = true;
            self.raw.drain(..end + 4);
        }
        if self.chunked {
            self.unchunk()?;
        } else {
            self.body.append(&mut self.raw);
        }
        Ok(self.documents())
    }

    fn unchunk(&mut self) -> Result<(), u16> {
        let mut at = 0;
        while let Some(line) = find(&self.raw[at..], b"\r\n") {
            let size = std::str::from_utf8(&self.raw[at..at + line]).ok().and_then(|s| usize::from_str_radix(s.split(';').next()?.trim(), 16).ok()).ok_or(0u16)?;
            let start = at + line + 2;
            // The last chunk: the camera ends its answer.
            if size == 0 {
                return Err(0);
            }
            if size > MAX_BYTES {
                return Err(0);
            }
            if self.raw.len() < start + size + 2 {
                break;
            }
            self.body.extend_from_slice(&self.raw[start..start + size]);
            at = start + size + 2;
        }
        self.raw.drain(..at);
        Ok(())
    }

    fn documents(&mut self) -> Vec<String> {
        let mut out = vec![];
        loop {
            let Some(begin) = find(&self.body, BEGIN) else {
                // Boundaries and pictures: only what may be the start of a document is kept.
                let keep = self.body.len().saturating_sub(BEGIN.len() - 1);
                self.body.drain(..keep);
                return out;
            };
            let Some(end) = find(&self.body[begin..], END) else {
                self.body.drain(..begin);
                return out;
            };
            let end = begin + end + END.len();
            out.push(String::from_utf8_lossy(&self.body[begin..end]).into_owned());
            self.body.drain(..end);
        }
    }
}
