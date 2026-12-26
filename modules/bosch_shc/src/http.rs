//! HTTP over a TLS connection where Breezone shows its certificate.

use breezone_module_sdk::{host, Error, Result};

const ANSWER_S: i64 = 10;

pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

/// The next whole answer, taken off the stream.
pub fn take(buf: &mut Vec<u8>) -> Option<Answer> {
    let head = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    let text = String::from_utf8_lossy(&buf[..head]).to_string();
    let status = text.split(' ').nth(1)?.parse().ok()?;
    let header = |name: &str| text.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_ascii_lowercase());
    let start = head + 4;
    if header("transfer-encoding").is_some_and(|t| t.contains("chunked")) {
        let (mut at, mut body) = (start, vec![]);
        loop {
            let line = buf[at..].windows(2).position(|w| w == b"\r\n")?;
            let size = String::from_utf8_lossy(&buf[at..at + line]).to_string();
            let n = usize::from_str_radix(size.split(';').next()?.trim(), 16).ok()?;
            at += line + 2;
            let end = at.checked_add(n)?;
            body.extend(buf.get(at..end)?);
            at = end + 2;
            if buf.len() < at {
                return None;
            }
            if n == 0 {
                buf.drain(..at);
                return Some(Answer { status, body });
            }
        }
    }
    let end = start + header("content-length").and_then(|l| l.parse().ok()).unwrap_or(0);
    let body = buf.get(start..end)?.to_vec();
    buf.drain(..end);
    Some(Answer { status, body })
}

/// A connection to a port of the controller, opened again when it closed it.
pub struct Connection {
    host: String,
    identity: (String, String),
    pub socket: Option<u32>,
    pub buffer: Vec<u8>,
}

impl Connection {
    pub fn new(host: &str, identity: &(String, String)) -> Self {
        Connection { host: host.into(), identity: identity.clone(), socket: None, buffer: vec![] }
    }

    pub fn close(&mut self) {
        if let Some(s) = self.socket.take() {
            host::unsubscribe(s);
        }
        self.buffer.clear();
    }

    pub fn send(&mut self, method: &str, path: &str, body: Option<&str>) -> Result<u32> {
        let s = match self.socket {
            Some(s) => s,
            None => {
                let s = host::subscribe_tls(&format!("tls://{}:8444", self.host), &self.identity.0, &self.identity.1)?;
                self.socket = Some(s);
                s
            }
        };
        let body = body.unwrap_or_default();
        let head = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}:8444\r\napi-version: 3.2\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            self.host,
            body.len()
        );
        host::send(s, format!("{head}{body}").as_bytes())?;
        Ok(s)
    }

    fn once(&mut self, method: &str, path: &str, body: Option<&str>) -> Result<Answer> {
        let s = self.send(method, path, body)?;
        let until = host::now() + ANSWER_S;
        while host::now() <= until {
            let data = host::receive(s, ANSWER_S as u32 * 1000)?;
            self.buffer.extend(data);
            if let Some(a) = take(&mut self.buffer) {
                return Ok(a);
            }
        }
        Err(Error::Unreachable("the Bosch controller does not answer".into()))
    }

    pub fn ask(&mut self, method: &str, path: &str, body: Option<&str>) -> Result<Answer> {
        // The controller closes an idle connection without a word: another one then.
        let kept = self.socket.is_some();
        let r = self.once(method, path, body);
        let r = if r.is_err() && kept {
            self.close();
            self.once(method, path, body)
        } else {
            r
        };
        r.inspect_err(|_| self.close())
    }
}
