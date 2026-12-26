//! The live video of a doorbell or a camera: Ring's signalling, over a WebSocket. Breezone
//! receives the video itself (WebRTC).
//!
//!   POST prd-api-us.prd.rings.solutions/api/v1/clap/ticket/request/signalsocket   → {ticket}
//!   wss://api.prod.signalling.ring.devices.a2z.com/ws?…&token={ticket}
//!     → live_view {sdp}                 ← session_created {session_id}, sdp {sdp}, ice {ice}
//!     → activate_session                (without it, Ring stops after 70 s)
//!     → ping, every 5 s                 ← pong, notification, close {reason}

use crate::api;
use breezone_module_sdk::{host, json, serde_json, Error, Result, Value};
use std::cell::RefCell;

const SIGNALLING: &str = "wss://api.prod.signalling.ring.devices.a2z.com:443/ws?api_version=4.0&auth_type=ring_solutions";
/// Tells Breezone its address on the Internet: one of those the Ring app asks.
pub const STUN: &str = "stun.kinesisvideo.us-east-1.amazonaws.com:443";
/// A camera on battery wakes up first.
const ANSWER_S: i64 = 20;
const PING_MS: u32 = 5000;
/// The addresses of Ring may come just after its answer.
const SOON_MS: u32 = 500;

struct Session {
    subscription: u32,
    camera: i64,
    dialog: String,
    id: Option<String>,
}

/// What Ring says that matters here.
enum Said {
    Answer(String),
    Candidate(String),
    Over(String),
}

thread_local! {
    /// One instance of the module, one session.
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

impl Session {
    fn open(reference: &str, offer: &str) -> Result<Session> {
        let camera = reference.parse().map_err(|_| Error::Unsupported(format!("{reference}: no live video")))?;
        let ticket = api::ticket("clap/ticket/request/signalsocket", "POST")?;
        let ticket = ticket["ticket"].as_str().ok_or_else(|| Error::Unreachable("Ring: no ticket for the live video".into()))?;
        let url = format!("{SIGNALLING}&client_id=ring_site-{}&token={}", api::uuid()?, api::encode(ticket));
        let subscription = host::subscribe_with(&url, &[("User-Agent", api::AGENT)], false)?;
        let session = Session { subscription, camera, dialog: api::uuid()?, id: None };
        session.send("live_view", json!({"stream_options": {"audio_enabled": true, "video_enabled": true}, "sdp": offer, "type": "offer"}))?;
        Ok(session)
    }

    fn send(&self, method: &str, mut body: Value) -> Result<()> {
        body["doorbot_id"] = json!(self.camera);
        if let Some(id) = &self.id {
            body["session_id"] = json!(id);
        }
        host::send(self.subscription, json!({"method": method, "dialog_id": self.dialog, "body": body}).to_string().as_bytes())
    }

    fn heard(&mut self, data: &[u8]) -> Option<Said> {
        let m: Value = serde_json::from_slice(data).ok()?;
        let body = &m["body"];
        // Another camera, another session.
        if body["doorbot_id"].as_i64().is_some_and(|d| d != self.camera) {
            return None;
        }
        let method = m["method"].as_str()?;
        if matches!(method, "session_created" | "session_started") && self.id.is_none() {
            self.id = body["session_id"].as_str().map(str::to_string);
            return None;
        }
        if body["session_id"].as_str().is_some_and(|s| self.id.as_deref().is_some_and(|id| id != s)) {
            return None;
        }
        match method {
            "sdp" => Some(Said::Answer(body["sdp"].as_str()?.to_string())),
            "ice" => Some(Said::Candidate(body["ice"].as_str()?.to_string())),
            "ping" => {
                let _ = self.send("pong", json!({}));
                None
            }
            "close" => Some(Said::Over(body["reason"]["text"].as_str().unwrap_or("closed by Ring").to_string())),
            _ => None,
        }
    }

    fn offer(&mut self) -> Result<Value> {
        let until = host::now() + ANSWER_S;
        let mut candidates = vec![];
        while host::now() < until {
            let left = ((until - host::now()).max(1) * 1000) as u32;
            match self.heard(&host::receive(self.subscription, left)?) {
                Some(Said::Answer(sdp)) => {
                    self.send("activate_session", json!({}))?;
                    self.send("stream_options", json!({"audio_enabled": true, "video_enabled": true}))?;
                    return Ok(json!({"answer": sdp, "candidates": candidates, "next_ms": SOON_MS}));
                }
                Some(Said::Candidate(c)) => candidates.push(c),
                Some(Said::Over(why)) => return Err(Error::Unreachable(format!("Ring: {why}"))),
                None => {}
            }
        }
        Err(Error::Unreachable("Ring: the camera does not answer".into()))
    }

    fn keep(&mut self) -> Result<Value> {
        let mut candidates = vec![];
        // All that came since: then nothing more within the shortest wait.
        while let Ok(data) = host::receive(self.subscription, 0) {
            match self.heard(&data) {
                Some(Said::Candidate(c)) => candidates.push(c),
                Some(Said::Over(why)) => return Err(Error::Unreachable(format!("Ring: {why}"))),
                _ => {}
            }
        }
        self.send("ping", json!({}))?;
        Ok(json!({"candidates": candidates, "next_ms": PING_MS}))
    }

    fn close(self) {
        let _ = self.send("close", json!({"reason": {"code": 0, "text": ""}}));
        host::unsubscribe(self.subscription);
    }
}

pub fn step(reference: &str, step: &str, input: &str) -> Result<Value> {
    SESSION.with_borrow_mut(|kept| match step {
        "offer" => {
            let mut session = Session::open(reference, input)?;
            match session.offer() {
                Ok(answer) => {
                    *kept = Some(session);
                    Ok(answer)
                }
                Err(e) => {
                    session.close();
                    Err(e)
                }
            }
        }
        "keep" => kept.as_mut().ok_or_else(|| Error::Invalid("no live video open".into()))?.keep(),
        "close" => {
            if let Some(session) = kept.take() {
                session.close();
            }
            Ok(json!({}))
        }
        other => Err(Error::Unsupported(other.into())),
    })
}
