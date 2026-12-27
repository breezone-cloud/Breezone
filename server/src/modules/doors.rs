//! The devices that connect to Breezone, instead of the other way round (interface 1.17): a module
//! awaits one by its name (`accept://<protocol>/<name>`), the device opens a WebSocket at
//! `/link/<protocol>/<name>`. Nothing is open while no source awaits, and only that name gets in.

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Path};
use axum::http::uri::Authority;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

/// What the module gets when the device arrives (this byte, then its name), and when it leaves.
pub const ARRIVED: u8 = 1;
pub const LEFT: u8 = 0;

/// The name of a door for any device of the protocol nobody else awaits: the first one that
/// comes keeps it.
const ANY: &str = "*";

/// A device says something at least this often: it answers the pings.
const PING: Duration = Duration::from_secs(30);
const SILENT: u32 = 4;
const MAX_MESSAGE: usize = 1 << 20;

/// What a device has to match to get in.
#[derive(Debug, Default)]
pub struct Expected {
    /// The password of its `Authorization: Basic`, when it has one.
    pub password: Option<String>,
    /// The subprotocol of the WebSocket (`ocpp1.6`).
    pub subprotocol: Option<String>,
}

struct Door {
    id: u32,
    expected: Expected,
    messages: UnboundedSender<(u32, Vec<u8>)>,
    /// The device there now, by its number: a new connection takes the place of the one before.
    device: Mutex<(u64, Option<UnboundedSender<Vec<u8>>>)>,
}

type Key = (String, String);
static DOORS: LazyLock<Mutex<HashMap<Key, Arc<Door>>>> = LazyLock::new(Default::default);

/// Closes the door when the subscription ends.
struct Guard(Arc<Door>);

impl Drop for Guard {
    fn drop(&mut self) {
        let mut doors = DOORS.lock().unwrap_or_else(PoisonError::into_inner);
        doors.retain(|_, d| !Arc::ptr_eq(d, &self.0));
        self.0.device.lock().unwrap_or_else(PoisonError::into_inner).1 = None;
    }
}

/// The door of a device: its own, or the one open to any, which becomes its own.
fn find(protocol: &str, name: &str) -> Option<Arc<Door>> {
    let doors = DOORS.lock().unwrap_or_else(PoisonError::into_inner);
    let named = key(&format!("{protocol}/{name}")).filter(|k| k.1 != ANY);
    named.and_then(|k| doors.get(&k)).or_else(|| doors.get(&(protocol.to_string(), ANY.to_string()))).cloned()
}

/// The first device to come through a door open to any keeps it.
fn keep(door: &Arc<Door>, protocol: &str, name: &str) {
    let mut doors = DOORS.lock().unwrap_or_else(PoisonError::into_inner);
    let any = (protocol.to_string(), ANY.to_string());
    if let Some(named) = key(&format!("{protocol}/{name}")).filter(|k| k.1 != ANY && doors.get(&any).is_some_and(|d| Arc::ptr_eq(d, door))) {
        doors.remove(&any);
        doors.insert(named, Arc::clone(door));
    }
}

/// `ocpp/CP-1` of `accept://ocpp/CP-1`.
fn key(place: &str) -> Option<Key> {
    let (protocol, name) = place.split_once('/')?;
    let sound = |s: &str| !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'));
    (sound(protocol) && (sound(name) || name == ANY)).then(|| (protocol.to_string(), name.to_string()))
}

/// Awaits a device: what it says goes to `messages`, what comes on `outgoing` to it.
pub fn open(
    place: &str,
    expected: Expected,
    id: u32,
    messages: UnboundedSender<(u32, Vec<u8>)>,
    mut outgoing: UnboundedReceiver<Vec<u8>>,
) -> Result<tokio::task::JoinHandle<()>, String> {
    let key = key(place).ok_or_else(|| format!("accept://{place}: a protocol and a name (letters, digits, - _ . :)"))?;
    let door = Arc::new(Door { id, expected, messages, device: Mutex::default() });
    let mut doors = DOORS.lock().unwrap_or_else(PoisonError::into_inner);
    if doors.contains_key(&key) {
        return Err(format!("{}: another source already awaits this device", key.1));
    }
    doors.insert(key, Arc::clone(&door));
    drop(doors);
    let guard = Guard(door);
    Ok(tokio::spawn(async move {
        while let Some(data) = outgoing.recv().await {
            if let Some(device) = &guard.0.device.lock().unwrap_or_else(PoisonError::into_inner).1 {
                let _ = device.send(data);
            }
        }
    }))
}

fn local(ip: &str) -> bool {
    match ip.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        Ok(IpAddr::V6(v6)) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
            None => v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local(),
        },
        Err(_) => false,
    }
}

/// Whether a device is on the local network: the connection itself, and every address the proxies
/// add to it. A header alone proves nothing, anyone can write it.
fn from_here(headers: &HeaderMap, peer: Option<IpAddr>) -> bool {
    let told = |name: &str| headers.get_all(name).into_iter().flat_map(|v| v.to_str().unwrap_or("?").split(','));
    peer.is_some_and(|ip| local(&ip.to_string())) && told("x-forwarded-for").chain(told("x-real-ip")).map(str::trim).all(local)
}

/// Whether a page of another site opens the connection, from a browser of the local network. Some
/// devices have an `Origin` too: `file://`, or the address they were given.
fn from_a_page(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get("origin") else { return false };
    let Ok(origin) = origin.to_str() else { return true };
    if origin == "null" {
        return true;
    }
    let Ok(origin) = origin.parse::<Uri>() else { return false };
    let here = headers.get("host").and_then(|h| h.to_str().ok()?.parse::<Authority>().ok());
    matches!(origin.scheme_str(), Some("http" | "https")) && !here.is_some_and(|h| origin.host().is_some_and(|o| o.eq_ignore_ascii_case(h.host())))
}

fn password(headers: &HeaderMap) -> Option<String> {
    let value = headers.get("authorization")?.to_str().ok()?;
    let plain = base64::engine::general_purpose::STANDARD.decode(value.strip_prefix("Basic ")?.trim()).ok()?;
    // « name:password »; the name is already the one of the address.
    String::from_utf8_lossy(&plain).split_once(':').map(|(_, p)| p.to_string())
}

/// Compared in a time that does not tell how much of it is right.
fn same(given: &str, expected: &str) -> bool {
    given.len() == expected.len() && given.bytes().zip(expected.bytes()).fold(0, |d, (a, b)| d | (a ^ b)) == 0
}

/// `GET /link/{protocol}`: a device that does not say its name.
pub async fn enter_unnamed(
    Path(protocol): Path<String>,
    connect: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Response {
    enter(Path((protocol, String::new())), connect, headers, ws).await
}

/// `GET /link/{protocol}/{*name}`: some devices add their name to the address they were given,
/// even when it ends with it: the last part is the name.
pub async fn enter(
    Path((protocol, name)): Path<(String, String)>,
    connect: Option<axum::Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, axum::extract::ws::rejection::WebSocketUpgradeRejection>,
) -> Response {
    let name = name.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    // A name no door can have is as good as none: kept, it could not be awaited again.
    let name = if key(&format!("{protocol}/{name}")).is_some_and(|k| k.1 != ANY) { name.to_string() } else { String::new() };
    let Some(door) = find(&protocol, &name) else { return StatusCode::NOT_FOUND.into_response() };
    let peer = connect.map(|c| c.0 .0.ip());
    let allowed = match &door.expected.password {
        Some(p) => password(&headers).is_some_and(|given| same(&given, p)),
        // Without a password, from the local network only, and not from a web page seen there.
        None => from_here(&headers, peer) && !from_a_page(&headers),
    };
    if !allowed {
        let from = crate::auth::client_ip(&headers, peer);
        tracing::warn!("a device is refused at the door {} (from {from})", door.id);
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match ws {
        Ok(ws) => ws.protocols(door.expected.subprotocol.clone()).max_message_size(MAX_MESSAGE).max_frame_size(MAX_MESSAGE).on_upgrade(move |socket| async move {
            keep(&door, &protocol, &name);
            stay(socket, door, &name).await;
        }),
        Err(e) => e.into_response(),
    }
}

async fn stay(socket: WebSocket, door: Arc<Door>, name: &str) {
    let (mut sink, mut stream) = socket.split();
    let (tx, mut outgoing) = unbounded_channel::<Vec<u8>>();
    let number = {
        let mut device = door.device.lock().unwrap_or_else(PoisonError::into_inner);
        *device = (device.0 + 1, Some(tx));
        device.0
    };
    let mut open = door.messages.send((door.id, [&[ARRIVED], name.as_bytes()].concat())).is_ok();
    let mut silent = 0;
    let mut ping = tokio::time::interval_at(tokio::time::Instant::now() + PING, PING);
    while open {
        open = tokio::select! {
            said = stream.next() => {
                silent = 0;
                match said {
                    Some(Ok(Message::Text(t))) => door.messages.send((door.id, t.as_bytes().to_vec())).is_ok(),
                    Some(Ok(Message::Binary(b))) => door.messages.send((door.id, b.to_vec())).is_ok(),
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => true,
                    Some(Ok(Message::Close(_)) | Err(_)) | None => false,
                }
            }
            // Ended when another connection of the device, or none, took its place.
            sent = outgoing.recv() => match sent.map(String::from_utf8) {
                Some(Ok(text)) => sink.send(Message::Text(text.into())).await.is_ok(),
                Some(Err(e)) => sink.send(Message::Binary(e.into_bytes().into())).await.is_ok(),
                None => false,
            },
            _ = ping.tick() => {
                silent += 1;
                silent < SILENT && sink.send(Message::Ping(Vec::new().into())).await.is_ok()
            }
        };
    }
    let last = {
        let mut device = door.device.lock().unwrap_or_else(PoisonError::into_inner);
        let last = device.0 == number;
        if last {
            device.1 = None;
        }
        last
    };
    if last {
        let _ = door.messages.send((door.id, vec![LEFT]));
    }
    let _ = sink.close().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    use tokio_tungstenite::tungstenite::Message as Frame;

    async fn server() -> u16 {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let app = axum::Router::new()
            .route("/link/{protocol}", axum::routing::get(enter_unnamed))
            .route("/link/{protocol}/{*name}", axum::routing::get(enter))
            .into_make_service_with_connect_info::<SocketAddr>();
        tokio::spawn(async move { axum::serve(listener, app).await });
        port
    }

    fn request(port: u16, path: &str, headers: &[(&'static str, &str)]) -> tokio_tungstenite::tungstenite::handshake::client::Request {
        let mut r = format!("ws://127.0.0.1:{port}{path}").into_client_request().unwrap();
        for (k, v) in headers {
            r.headers_mut().insert(*k, v.parse().unwrap());
        }
        r
    }

    type Awaited = (tokio::task::JoinHandle<()>, UnboundedSender<Vec<u8>>, UnboundedReceiver<(u32, Vec<u8>)>);

    fn await_device(place: &str, expected: Expected) -> Awaited {
        let (messages, said) = unbounded_channel();
        let (out, outgoing) = unbounded_channel();
        (open(place, expected, 7, messages, outgoing).unwrap(), out, said)
    }

    #[tokio::test]
    async fn a_device_comes_talks_and_leaves() {
        let port = server().await;
        let (task, out, mut said) = await_device("test/CP-1", Expected { subprotocol: Some("ocpp1.6".into()), ..Expected::default() });
        let (messages, _) = unbounded_channel();
        assert!(open("test/CP-1", Expected::default(), 8, messages, unbounded_channel().1).is_err(), "already awaited");
        let (mut ws, answer) = tokio_tungstenite::connect_async(request(port, "/link/test/CP-1/CP-1", &[("sec-websocket-protocol", "ocpp2.0.1, ocpp1.6")])).await.unwrap();
        assert_eq!(answer.headers()["sec-websocket-protocol"], "ocpp1.6");
        assert_eq!(said.recv().await.unwrap(), (7, b"\x01CP-1".to_vec()));
        ws.send(Frame::Text("[2]".into())).await.unwrap();
        assert_eq!(said.recv().await.unwrap(), (7, b"[2]".to_vec()));
        out.send(b"[3]".to_vec()).unwrap();
        assert_eq!(ws.next().await.unwrap().unwrap(), Frame::Text("[3]".into()));
        // It comes again before the first connection is known to be lost.
        let (mut again, _) = tokio_tungstenite::connect_async(request(port, "/link/test/CP-1", &[("sec-websocket-protocol", "ocpp1.6")])).await.unwrap();
        assert_eq!(said.recv().await.unwrap(), (7, b"\x01CP-1".to_vec()));
        out.send(b"[4]".to_vec()).unwrap();
        assert_eq!(again.next().await.unwrap().unwrap(), Frame::Text("[4]".into()));
        drop(again);
        assert_eq!(said.recv().await.unwrap(), (7, vec![LEFT]));
        task.abort();
        let _ = task.await;
        assert!(tokio_tungstenite::connect_async(request(port, "/link/test/CP-1", &[])).await.is_err(), "nobody awaits it any more");
    }

    #[tokio::test]
    async fn the_first_to_come_keeps_a_door_open_to_any() {
        let port = server().await;
        let (_task, _out, mut said) = await_device("any/*", Expected::default());
        let _known = await_device("any/A", Expected::default());
        let _a = tokio_tungstenite::connect_async(request(port, "/link/any/A", &[])).await.unwrap();
        let _unnamed = tokio_tungstenite::connect_async(request(port, "/link/any", &[])).await.unwrap();
        assert_eq!(said.recv().await.unwrap(), (7, vec![ARRIVED]), "not A, which has its own door");
        let _b = tokio_tungstenite::connect_async(request(port, "/link/any/B", &[])).await.unwrap();
        assert_eq!(said.recv().await.unwrap(), (7, b"\x01B".to_vec()));
        assert!(tokio_tungstenite::connect_async(request(port, "/link/any/C", &[])).await.is_err(), "it is the one of B now");
        let (messages, _) = unbounded_channel();
        assert!(open("any/B", Expected::default(), 8, messages, unbounded_channel().1).is_err());
        let _next = await_device("any/*", Expected::default());
    }

    #[tokio::test]
    async fn a_name_that_cannot_be_awaited_again_is_not_told() {
        let port = server().await;
        let (_task, _out, mut said) = await_device("odd/*", Expected::default());
        for path in ["/link/odd/Borne%20garage", "/link/odd/*"] {
            let (ws, _) = tokio_tungstenite::connect_async(request(port, path, &[])).await.unwrap();
            assert_eq!(said.recv().await.unwrap(), (7, vec![ARRIVED]), "{path}");
            drop(ws);
            assert_eq!(said.recv().await.unwrap(), (7, vec![LEFT]));
        }
    }

    #[test]
    fn a_header_does_not_make_a_device_local() {
        let from = |peer: &str, headers: &[(&'static str, &str)]| {
            let mut h = HeaderMap::new();
            for (k, v) in headers {
                h.append(*k, v.parse().unwrap());
            }
            from_here(&h, peer.parse().ok())
        };
        assert!(from("192.168.1.20", &[]) && from("::ffff:192.168.1.20", &[]) && from("172.17.0.2", &[("x-forwarded-for", "192.168.1.20")]));
        assert!(!from("203.0.113.5", &[("x-forwarded-for", "192.168.1.20")]), "written by the device");
        assert!(!from("172.17.0.2", &[("x-forwarded-for", "192.168.1.20, 203.0.113.5")]));
        assert!(!from("172.17.0.2", &[("x-forwarded-for", "192.168.1.20"), ("x-forwarded-for", "203.0.113.5")]));
        assert!(!from("172.17.0.2", &[("x-forwarded-for", "192.168.1.20"), ("x-real-ip", "203.0.113.5")]));
        assert!(!from("", &[]), "unknown");
    }

    #[tokio::test]
    async fn a_web_page_does_not_pass_for_a_device() {
        let port = server().await;
        let (_task, _out, mut said) = await_device("page/*", Expected::default());
        for origin in ["http://example.org", "https://example.org", "null"] {
            assert!(tokio_tungstenite::connect_async(request(port, "/link/page/X", &[("origin", origin)])).await.is_err(), "{origin}");
        }
        assert!(said.try_recv().is_err(), "the door stays open to the device");
        for origin in ["file://", "http://127.0.0.1"] {
            let (ws, _) = tokio_tungstenite::connect_async(request(port, "/link/page/CP-1", &[("origin", origin)])).await.unwrap();
            assert_eq!(said.recv().await.unwrap(), (7, b"\x01CP-1".to_vec()), "{origin}");
            drop(ws);
            assert_eq!(said.recv().await.unwrap(), (7, vec![LEFT]));
        }
    }

    #[tokio::test]
    async fn who_may_enter() {
        let port = server().await;
        let _open = await_device("test/CP-2", Expected::default());
        let _closed = await_device("test/CP-3", Expected { password: Some("secret".into()), ..Expected::default() });
        let enters = |path: &'static str, headers: Vec<(&'static str, &'static str)>| async move { tokio_tungstenite::connect_async(request(port, path, &headers)).await.is_ok() };
        assert!(!enters("/link/test/CP-9", vec![]).await, "unknown");
        assert!(enters("/link/test/CP-2", vec![]).await);
        assert!(!enters("/link/test/CP-2", vec![("x-forwarded-for", "203.0.113.5")]).await, "from the Internet, only with a password");
        assert!(!enters("/link/test/CP-3", vec![]).await);
        assert!(!enters("/link/test/CP-3", vec![("authorization", "Basic Q1AtMzpub3Bl")]).await);
        assert!(enters("/link/test/CP-3", vec![("authorization", "Basic Q1AtMzpzZWNyZXQ="), ("x-forwarded-for", "203.0.113.5")]).await);
        assert!(key("ocpp/a b").is_none() && key("ocpp").is_none());
    }
}
