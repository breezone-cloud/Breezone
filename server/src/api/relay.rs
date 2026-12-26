//! The covers and the tracks of the local network, relayed by Breezone: a page served over https
//! may not show nor play what a music server or a speaker gives over plain http (the browser
//! blocks it), and a phone away from home does not reach those addresses at all.
//!
//! Only the addresses Breezone signed are relayed (`/media/relay/{until}/{sig}/{address}/{name}`):
//! those of a page of a catalogue and of the covers of the devices, each of the local network and
//! reached as a module reaches one (resolved once, the address checked, no redirection). What comes
//! back is a picture, a sound or a video, streamed as it comes (nothing is kept here), with the
//! ranges the player asks for.

use crate::AppState;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

/// How long a link lasts (as the short-lived token of a music server): about two days, the hour
/// rounded so that a link stays the same for an hour (the browser keeps the picture).
const LASTS_S: i64 = 48 * 3600;
/// The longest address relayed.
const MAX_URL: usize = 2000;
/// The headers of the player passed on, and those of the answer given back.
const ASKED: &[header::HeaderName] = &[header::RANGE, header::IF_NONE_MATCH, header::IF_MODIFIED_SINCE];
const GIVEN: &[header::HeaderName] =
    &[header::CONTENT_TYPE, header::CONTENT_LENGTH, header::CONTENT_RANGE, header::ACCEPT_RANGES, header::ETAG, header::LAST_MODIFIED, header::CACHE_CONTROL];

fn signature(key: &[u8; 32], until: i64, url: &str) -> String {
    let mut h = Sha256::new();
    h.update(key);
    h.update(b"relay:");
    h.update(until.to_string().as_bytes());
    h.update(b":");
    h.update(url.as_bytes());
    hex::encode(&h.finalize()[..16])
}

/// An address of the local network by its form: a private or link-local address, the machine
/// itself, or a `.local` name. Those of the Internet are left as they are.
fn local_host(host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        Ok(IpAddr::V6(v6)) => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00 || (v6.segments()[0] & 0xffc0) == 0xfe80,
        Err(_) => host.to_ascii_lowercase().ends_with(".local"),
    }
}

/// The name a link ends with, the file's own (`a.flac`): the speakers and the players tell its kind
/// by it.
fn name_of(url: &reqwest::Url) -> String {
    let last = url.path_segments().and_then(|mut s| s.next_back()).unwrap_or_default();
    let name: String = last.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')).take(80).collect();
    if name.is_empty() || name.starts_with('.') {
        "file".into()
    } else {
        name
    }
}

/// An address `link` would sign: only what Breezone or its modules found may hold one, never what a
/// user, a browser or another server tells (they would have this server fetch it).
pub fn on_the_network(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| u.scheme() == "http" && u.host_str().is_some_and(local_host))
}

/// Takes out of the state of a device the covers on the local network `known` does not know.
pub fn drop_covers(state: &mut serde_json::Map<String, Value>, known: impl Fn(&str) -> bool) {
    let foreign = |v: &Value| v.as_str().is_some_and(|u| on_the_network(u) && !known(u));
    if state.get("art").is_some_and(foreign) {
        state.remove("art");
    }
    if let Some(Value::Array(list)) = state.get_mut("favorite_arts") {
        // Beside each favourite: "" without a cover.
        list.iter_mut().filter(|v| foreign(v)).for_each(|v| *v = Value::from(""));
    }
    if let Some(Value::Array(streams)) = state.get_mut("stream_states") {
        for s in streams.iter_mut().filter_map(Value::as_object_mut) {
            if s.get("art").is_some_and(foreign) {
                s.remove("art");
            }
        }
    }
}

/// The relayed link of `url` at `now`, when it is an address of the local network over http.
pub fn link(key: &[u8; 32], url: &str, now: i64) -> Option<String> {
    let parsed = reqwest::Url::parse(url).ok()?;
    if parsed.scheme() != "http" || url.len() > MAX_URL || !local_host(parsed.host_str()?) {
        return None;
    }
    let until = (now + LASTS_S) / 3600 * 3600 + 3600;
    Some(format!("/media/relay/{until}/{}/{}/{}", signature(key, until, url), URL_SAFE_NO_PAD.encode(url), name_of(&parsed)))
}

/// What a client is given for an address: a link of Breezone itself made its path again (`own`,
/// the address speakers reach it at), one of the local network relayed, any other as it is.
pub fn shown(key: &[u8; 32], url: &str, own: Option<&str>, now: i64) -> String {
    if let Some(path) = own.and_then(|o| url.strip_prefix(o)).filter(|p| p.starts_with("/media/")) {
        return path.to_string();
    }
    link(key, url, now).unwrap_or_else(|| url.to_string())
}

/// The covers in the state of a device, as a client gets them: `art`, `favorite_arts`, and those of
/// each stream of a speaker of several.
pub fn covers(key: &[u8; 32], state: &mut Value, own: Option<&str>, now: i64) {
    let one = |v: &mut Value| {
        if let Some(u) = v.as_str().filter(|u| u.starts_with("http://")) {
            *v = Value::String(shown(key, u, own, now));
        }
    };
    if let Some(v) = state.get_mut("art") {
        one(v);
    }
    if let Some(Value::Array(list)) = state.get_mut("favorite_arts") {
        list.iter_mut().for_each(one);
    }
    if let Some(Value::Array(streams)) = state.get_mut("stream_states") {
        for s in streams {
            if let Some(v) = s.get_mut("art") {
                one(v);
            }
        }
    }
}

/// The addresses `url` may be reached at: all of the local network (the machine itself in
/// development only), looked up once so that a name cannot point elsewhere afterwards.
async fn reachable(url: &reqwest::Url) -> Option<Vec<SocketAddr>> {
    let host = url.host_str()?.trim_start_matches('[').trim_end_matches(']').to_string();
    let port = url.port_or_known_default()?;
    let addrs: Vec<SocketAddr> = match host.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, port)],
        Err(_) => tokio::net::lookup_host((host.as_str(), port)).await.ok()?.collect(),
    };
    #[cfg(feature = "wasm")]
    let loopback = crate::modules::wasm::loopback_allowed();
    #[cfg(not(feature = "wasm"))]
    let loopback = false;
    let allowed = |ip: IpAddr| match ip {
        _ if ip.is_loopback() => loopback,
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xfe00) == 0xfc00 || (v6.segments()[0] & 0xffc0) == 0xfe80,
    };
    (!addrs.is_empty() && addrs.iter().all(|a| allowed(a.ip()))).then_some(addrs)
}

/// What may come back: a picture, a sound, a video (or bytes a player tells by their name).
fn playable(kind: Option<&HeaderValue>) -> bool {
    let kind = kind.and_then(|k| k.to_str().ok()).unwrap_or_default().to_ascii_lowercase();
    ["image/", "audio/", "video/"].iter().any(|p| kind.starts_with(p)) || kind.starts_with("application/octet-stream") || kind.starts_with("application/ogg")
}

/// A relayed link: the signed address fetched, its answer streamed.
pub async fn serve(State(state): State<AppState>, Path((until, sig, data, _name)): Path<(i64, String, String, String)>, asked: HeaderMap) -> Response {
    let gone = || StatusCode::NOT_FOUND.into_response();
    let Some(url) = URL_SAFE_NO_PAD.decode(&data).ok().and_then(|b| String::from_utf8(b).ok()) else { return gone() };
    if until < crate::db::now() || signature(&state.data_key, until, &url) != sig {
        return gone();
    }
    let Ok(parsed) = reqwest::Url::parse(&url) else { return gone() };
    let Some(addrs) = reachable(&parsed).await else { return gone() };
    let host = parsed.host_str().unwrap_or_default().to_string();
    let mut builder =
        reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).no_proxy().connect_timeout(Duration::from_secs(10)).read_timeout(Duration::from_secs(30));
    if host.parse::<IpAddr>().is_err() {
        builder = builder.resolve_to_addrs(&host, &addrs);
    }
    let Ok(client) = builder.build() else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
    let mut request = client.get(parsed);
    for h in ASKED {
        if let Some(v) = asked.get(h) {
            request = request.header(h, v);
        }
    }
    let Ok(answer) = request.send().await else { return StatusCode::BAD_GATEWAY.into_response() };
    let status = answer.status();
    let ok = match status.as_u16() {
        200 | 206 => playable(answer.headers().get(header::CONTENT_TYPE)),
        304 | 416 => true,
        _ => false,
    };
    if !ok {
        return StatusCode::BAD_GATEWAY.into_response();
    }
    let mut out = Response::builder().status(status.as_u16());
    for h in GIVEN {
        if let Some(v) = answer.headers().get(h) {
            out = out.header(h, v);
        }
    }
    if !answer.headers().contains_key(header::CACHE_CONTROL) {
        out = out.header(header::CACHE_CONTROL, "private, max-age=3600");
    }
    // Bytes only: never a page of this origin.
    out = out.header(header::X_CONTENT_TYPE_OPTIONS, "nosniff").header(header::CONTENT_SECURITY_POLICY, "sandbox");
    let body = futures_util::stream::unfold(answer, |mut a| async move {
        match a.chunk().await {
            Ok(Some(bytes)) => Some((Ok::<_, reqwest::Error>(bytes), a)),
            Ok(None) => None,
            Err(e) => Some((Err(e), a)),
        }
    });
    out.body(Body::from_stream(body)).unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 32] = [7; 32];

    #[test]
    fn only_the_local_network_over_http_is_relayed() {
        let plex = "http://192.168.1.10:32400/library/parts/1/2/a.flac?X-Plex-Token=t";
        let l = link(&KEY, plex, 1_000_000).unwrap();
        let parts: Vec<&str> = l.trim_start_matches("/media/relay/").split('/').collect();
        let until: i64 = parts[0].parse().unwrap();
        assert!(until > 1_000_000 + LASTS_S && until % 3600 == 0, "two days, the hour rounded");
        assert_eq!(parts[1], signature(&KEY, until, plex));
        assert_eq!(URL_SAFE_NO_PAD.decode(parts[2]).unwrap(), plex.as_bytes());
        assert_eq!(parts[3], "a.flac", "its name, for its kind");
        assert_eq!(link(&KEY, plex, 1_000_100), Some(l), "the same link for an hour");
        for kept in ["https://192.168.1.10/a.jpg", "http://i.example.com/a.jpg", "/media/x/y", "ftp://192.168.1.2/a"] {
            assert_eq!(link(&KEY, kept, 0), None, "{kept}");
        }
        assert!(link(&KEY, "http://nas.local:32400/a", 0).is_some());
        assert!(link(&KEY, "http://[fd00::1]:1400/getaa?s=1", 0).is_some());
    }

    #[test]
    fn the_covers_of_a_state_are_relayed_and_its_own_links_made_paths() {
        let own = "http://192.168.1.5:8427";
        let mut s = serde_json::json!({
            "art": "http://192.168.1.27:1400/getaa?s=1&u=x",
            "favorite_arts": ["https://cdn.example/a.jpg", "", "http://192.168.1.5:8427/media/relay/1/2/3/a.jpg"],
            "stream_states": [{"art": "http://192.168.1.10:32400/photo/x"}, {}],
            "title": "http://192.168.1.27/not-a-cover"
        });
        covers(&KEY, &mut s, Some(own), 0);
        assert!(s["art"].as_str().unwrap().starts_with("/media/relay/"));
        assert_eq!(s["favorite_arts"], serde_json::json!(["https://cdn.example/a.jpg", "", "/media/relay/1/2/3/a.jpg"]));
        assert!(s["stream_states"][0]["art"].as_str().unwrap().starts_with("/media/relay/"));
        assert_eq!(s["title"], "http://192.168.1.27/not-a-cover", "covers only");
    }

    #[test]
    fn what_comes_back_is_a_picture_a_sound_or_a_video() {
        for (kind, ok) in [("image/jpeg", true), ("audio/flac", true), ("video/mp4", true), ("application/octet-stream", true), ("text/html", false), ("application/json", false)] {
            assert_eq!(playable(Some(&HeaderValue::from_static(kind))), ok, "{kind}");
        }
        assert!(!playable(None));
    }
}
