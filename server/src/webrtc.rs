//! The video of a camera that speaks WebRTC only (Ring): the server is the one that watches, and
//! hands the H.264 it receives to the live view (`live`), without transcoding.
//!
//! The module of the camera carries the signalling ([`Signalling`]): it gives our offer to the
//! service, brings back its answer, and keeps the session open. The media come straight to the
//! server, over UDP. The sound is asked for (some services want it) and left out.

use crate::live::Failure;
use futures_util::future::BoxFuture;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};
use str0m::change::SdpAnswer;
use str0m::format::Codec;
use str0m::media::{Direction, KeyframeRequestKind, MediaKind, Mid};
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcConfig};
use tokio::net::UdpSocket;

/// A key frame is asked this often: a segment of the live view starts with one.
const KEY_FRAME_EVERY: Duration = Duration::from_secs(2);
/// A camera asleep takes a while to send its first frame.
const FIRST_FRAME: Duration = Duration::from_secs(25);
/// Without a frame for this long, the video is over.
const SILENCE: Duration = Duration::from_secs(15);
const STUN_WAIT: Duration = Duration::from_millis(500);
/// A key frame in full HD is cut in a few hundred packets.
const REORDERING: usize = 400;
/// The clock of a video over RTP.
pub const CLOCK: u32 = 90_000;

/// What the service said through the module.
#[derive(Debug, Default)]
pub struct Told {
    /// Its SDP answer, to our offer.
    pub answer: Option<String>,
    /// Where it may be reached (`candidate:…`), told apart from the answer.
    pub candidates: Vec<String>,
    /// When the module wants to be called again.
    pub next: Duration,
}

/// The exchange that opens and keeps a WebRTC session, carried by the module of the camera.
pub trait Signalling: Send {
    fn offer<'a>(&'a mut self, sdp: &'a str) -> BoxFuture<'a, Result<Told, Failure>>;
    fn keep(&mut self) -> BoxFuture<'_, Result<Told, Failure>>;
    fn close(&mut self) -> BoxFuture<'_, ()>;
    /// The server that tells our address on the Internet.
    fn stun(&mut self) -> BoxFuture<'_, Option<SocketAddr>>;
    /// Whether the media may come from this address.
    fn reaches(&self, ip: IpAddr) -> bool;
}

/// A frame of H.264, as it came (NAL units after start codes).
pub struct Frame {
    /// In [`CLOCK`] units, from the first frame.
    pub at: i64,
    pub data: std::sync::Arc<[u8]>,
}

fn unreachable(e: impl std::fmt::Display) -> Failure {
    Failure::Unreachable(e.to_string().chars().take(200).collect())
}

/// Our address seen from the Internet (STUN, RFC 5389), told by `server`.
async fn seen_from(socket: &UdpSocket, server: SocketAddr) -> Option<SocketAddr> {
    let id: [u8; 12] = rand::random();
    let mut ask = vec![0, 1, 0, 0, 0x21, 0x12, 0xa4, 0x42];
    ask.extend_from_slice(&id);
    let mut buf = [0u8; 600];
    for _ in 0..2 {
        socket.send_to(&ask, server).await.ok()?;
        if let Ok(Ok((n, from))) = tokio::time::timeout(STUN_WAIT, socket.recv_from(&mut buf)).await {
            if from == server {
                return mapped_address(&buf[..n], &id);
            }
        }
    }
    None
}

/// The XOR-MAPPED-ADDRESS (IPv4) of the answer to the request `id`.
fn mapped_address(answer: &[u8], id: &[u8; 12]) -> Option<SocketAddr> {
    if answer.get(..2)? != [1, 1] || answer.get(8..20)? != id {
        return None;
    }
    let mut rest = answer.get(20..)?;
    while rest.len() >= 4 {
        let (kind, len) = (u16::from_be_bytes([rest[0], rest[1]]), usize::from(u16::from_be_bytes([rest[2], rest[3]])));
        let value = rest.get(4..4 + len)?;
        if kind == 0x0020 && len == 8 && value[1] == 1 {
            let port = u16::from_be_bytes([value[2], value[3]]) ^ 0x2112;
            let ip = u32::from_be_bytes([value[4], value[5], value[6], value[7]]) ^ 0x2112_a442;
            return Some(SocketAddr::from((Ipv4Addr::from(ip), port)));
        }
        rest = rest.get(4 + len.next_multiple_of(4)..)?;
    }
    None
}

/// The answer as we read it: its media sent to us only (Ring answers `sendrecv` to a `recvonly`
/// offer), its addresses apart (each is checked first).
fn answer_of(sdp: &str) -> (String, Vec<String>) {
    let mut out = String::with_capacity(sdp.len());
    let mut candidates = vec![];
    for line in sdp.lines().map(str::trim_end).filter(|l| !l.is_empty()) {
        if let Some(c) = line.strip_prefix("a=candidate:") {
            candidates.push(format!("candidate:{c}"));
            continue;
        }
        out += match line {
            "a=sendrecv" => "a=sendonly",
            "a=end-of-candidates" => continue,
            l => l,
        };
        out += "\r\n";
    }
    (out, candidates)
}

/// Watches the camera until it stops or the future is dropped; the session is then closed.
pub async fn watch(mut session: Box<dyn Signalling>, ip: Ipv4Addr, mut frame: impl FnMut(Frame) -> Result<(), Failure> + Send) -> Result<(), Failure> {
    let socket = UdpSocket::bind((ip, 0)).await.map_err(unreachable)?;
    let here = socket.local_addr().map_err(unreachable)?;
    let mut rtc: Rtc =
        RtcConfig::new().clear_codecs().enable_opus(true, false).enable_pcmu(true, false).enable_h264(true).set_reordering_size_video(REORDERING).build(Instant::now());
    rtc.add_local_candidate(Candidate::host(here, "udp").map_err(unreachable)?);
    if let Some(server) = session.stun().await.filter(SocketAddr::is_ipv4) {
        if let Some(c) = seen_from(&socket, server).await.filter(|a| *a != here).and_then(|a| Candidate::server_reflexive(a, here, "udp").ok()) {
            rtc.add_local_candidate(c);
        }
    }
    let mut change = rtc.sdp_api();
    change.add_media(MediaKind::Audio, Direction::RecvOnly, None, None, None);
    let video = change.add_media(MediaKind::Video, Direction::RecvOnly, None, None, None);
    let (offer, pending) = change.apply().ok_or_else(|| Failure::Unreachable("no offer".into()))?;

    let told = session.offer(&offer.to_sdp_string()).await?;
    let (answer, mut candidates) = answer_of(&told.answer.ok_or_else(|| Failure::Unreachable("no answer to the offer".into()))?);
    let answer = SdpAnswer::from_sdp_string(&answer).map_err(unreachable)?;
    rtc.sdp_api().accept_answer(pending, answer).map_err(unreachable)?;
    candidates.extend(told.candidates);
    let allowed = |session: &dyn Signalling, list: Vec<String>| -> Vec<Candidate> {
        list.iter().filter_map(|c| Candidate::from_sdp_string(c.trim_start_matches("a=")).ok()).filter(|c| c.addr().is_ipv4() && session.reaches(c.addr().ip())).collect()
    };
    for c in allowed(&*session, candidates) {
        rtc.add_remote_candidate(c);
    }

    // The signalling lives apart: a call of the module never holds the media. It ends with this
    // future (`_watching` dropped), and closes the session.
    let (news, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let (_watching, mut over) = tokio::sync::oneshot::channel::<()>();
    let mut next = told.next;
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = &mut over => break,
                () = tokio::time::sleep(next) => {}
            }
            match session.keep().await {
                Ok(told) => {
                    next = told.next;
                    let _ = news.send(Ok(allowed(&*session, told.candidates)));
                }
                Err(e) => {
                    let _ = news.send(Err(e));
                    break;
                }
            }
        }
        let _ = tokio::time::timeout(Duration::from_secs(5), session.close()).await;
    });

    let mut buf = vec![0u8; 2048];
    let mut key_frames = tokio::time::interval(KEY_FRAME_EVERY);
    let mut first: Option<i64> = None;
    let mut last_frame = tokio::time::Instant::now();
    loop {
        // All it has to say, before anything else is asked of it.
        let wake = loop {
            match rtc.poll_output().map_err(unreachable)? {
                Output::Timeout(t) => break t,
                Output::Transmit(t) => {
                    let _ = socket.send_to(&t.contents, t.destination).await;
                }
                Output::Event(Event::IceConnectionStateChange(IceConnectionState::Disconnected)) => return Err(Failure::Unreachable("the camera left".into())),
                Output::Event(Event::MediaData(d)) if d.mid == video && d.params.spec().codec == Codec::H264 => {
                    if !d.contiguous {
                        ask_key_frame(&mut rtc, video);
                    }
                    let at = d.time.rebase(str0m::media::Frequency::NINETY_KHZ).numer() as i64;
                    last_frame = tokio::time::Instant::now();
                    frame(Frame { at: at - *first.get_or_insert(at), data: d.data })?;
                }
                Output::Event(_) => {}
            }
        };
        if !rtc.is_alive() {
            return Ok(());
        }
        let patience = if first.is_some() { SILENCE } else { FIRST_FRAME };
        tokio::select! {
            got = socket.recv_from(&mut buf) => {
                // An error of UDP is the refusal of one address: the others are still tried.
                if let Ok((n, source)) = got {
                    if let Ok(contents) = buf[..n].try_into() {
                        let input = Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination: here, contents });
                        if rtc.accepts(&input) {
                            rtc.handle_input(input).map_err(unreachable)?;
                        }
                    }
                }
            }
            () = tokio::time::sleep_until(wake.into()) => rtc.handle_input(Input::Timeout(Instant::now())).map_err(unreachable)?,
            _ = key_frames.tick() => ask_key_frame(&mut rtc, video),
            said = heard.recv() => match said {
                Some(Ok(more)) => {
                    for c in more {
                        rtc.add_remote_candidate(c);
                    }
                }
                Some(Err(e)) => return Err(e),
                None => return Ok(()),
            },
            () = tokio::time::sleep_until(last_frame + patience) => return Err(Failure::Unreachable("no video from the camera".into())),
        }
    }
}

/// Refused until the first packet of the video: nothing to ask then.
fn ask_key_frame(rtc: &mut Rtc, video: Mid) {
    if let Some(mut w) = rtc.writer(video) {
        let _ = w.request_keyframe(None, KeyframeRequestKind::Pli);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_address_as_a_stun_server_tells_it() {
        // RFC 5769, 2.2.
        let id = [0xb7, 0xe7, 0xa7, 0x01, 0xbc, 0x34, 0xd6, 0x86, 0xfa, 0x87, 0xdf, 0xae];
        let mut answer = vec![1, 1, 0, 0x1c, 0x21, 0x12, 0xa4, 0x42];
        answer.extend(id);
        answer.extend([0x80, 0x22, 0, 0x0b]);
        answer.extend(b"test vector ");
        answer.extend([0, 0x20, 0, 8, 0, 1, 0xa1, 0x47, 0xe1, 0x12, 0xa6, 0x43]);
        assert_eq!(mapped_address(&answer, &id), Some("192.0.2.1:32853".parse().unwrap()));
        assert_eq!(mapped_address(&answer, &[0; 12]), None, "the answer to another");
        for n in 0..answer.len() {
            assert_eq!(mapped_address(&answer[..n], &id), None);
        }
    }

    #[test]
    fn the_answer_only_sends_and_its_addresses_are_taken_apart() {
        let (sdp, candidates) = answer_of("v=0\r\na=sendrecv\r\na=candidate:1 1 udp 9 192.0.2.1 5000 typ host\na=end-of-candidates\r\na=mid:1\r\n");
        assert_eq!(sdp, "v=0\r\na=sendonly\r\na=mid:1\r\n");
        assert_eq!(candidates, ["candidate:1 1 udp 9 192.0.2.1 5000 typ host"]);
    }
}
