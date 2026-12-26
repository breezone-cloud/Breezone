//! The relay of the local network: only what Breezone signed, only pictures, sounds and videos,
//! with the ranges asked.

mod support;

use axum::http::{header, HeaderMap, StatusCode as Code};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use breezone_server::api::relay;
use reqwest::StatusCode;

async fn serve(router: Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

/// A music server of the local network: a cover, a track that answers ranges, a page.
fn music_server() -> Router {
    Router::new()
        .route("/cover.jpg", get(|| async { ([(header::CONTENT_TYPE, "image/jpeg")], vec![0xffu8, 0xd8, 0xff, 0xe0]) }))
        .route(
            "/parts/a.flac",
            get(|headers: HeaderMap| async move {
                let all: Vec<u8> = (0..100u8).collect();
                match headers.get(header::RANGE).and_then(|r| r.to_str().ok()) {
                    Some("bytes=10-19") => {
                        (Code::PARTIAL_CONTENT, [(header::CONTENT_TYPE, "audio/flac"), (header::CONTENT_RANGE, "bytes 10-19/100")], all[10..20].to_vec()).into_response()
                    }
                    _ => ([(header::CONTENT_TYPE, "audio/flac")], all).into_response(),
                }
            }),
        )
        .route("/admin", get(|| async { ([(header::CONTENT_TYPE, "text/html")], "<h1>admin</h1>") }))
}

#[tokio::test]
async fn the_relay_streams_what_breezone_signed_only() {
    let dir = breezone_server::scratch::dir().join(format!("breezone-relay-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = support::config(&dir);
    let state = breezone_server::init_state(cfg).await.unwrap();
    let key = *state.data_key;
    let port = serve(breezone_server::app(state)).await;
    let upstream = serve(music_server()).await;
    let base = format!("http://127.0.0.1:{port}");
    let http = reqwest::Client::new();
    let now = breezone_server::db::now();
    let link = |path: &str| relay::link(&key, &format!("http://127.0.0.1:{upstream}{path}"), now).unwrap();

    // A cover, as it is.
    let r = http.get(format!("{base}{}", link("/cover.jpg"))).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(r.headers()["content-type"], "image/jpeg");
    assert_eq!(r.headers()["x-content-type-options"], "nosniff");
    assert_eq!(r.bytes().await.unwrap().as_ref(), [0xff, 0xd8, 0xff, 0xe0]);

    // A track, by the range the player asks.
    let track = link("/parts/a.flac");
    assert!(track.ends_with("/a.flac"), "its name for its kind: {track}");
    let r = http.get(format!("{base}{track}")).header("Range", "bytes=10-19").send().await.unwrap();
    assert_eq!(r.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(r.headers()["content-range"], "bytes 10-19/100");
    assert_eq!(r.bytes().await.unwrap().as_ref(), (10..20u8).collect::<Vec<_>>());

    // A page is not relayed, nor a link Breezone did not sign, nor one past its time.
    assert_eq!(http.get(format!("{base}{}", link("/admin"))).send().await.unwrap().status(), StatusCode::BAD_GATEWAY);
    let zeros = "0".repeat(32);
    let mut parts: Vec<&str> = track.split('/').collect();
    parts[4] = &zeros; // "", media, relay, until, signature, address, name
    let forged = parts.join("/");
    assert_eq!(http.get(format!("{base}{forged}")).send().await.unwrap().status(), StatusCode::NOT_FOUND);
    let old = relay::link(&key, &format!("http://127.0.0.1:{upstream}/cover.jpg"), now - 3 * 24 * 3600).unwrap();
    assert_eq!(http.get(format!("{base}{old}")).send().await.unwrap().status(), StatusCode::NOT_FOUND);
    let _ = std::fs::remove_dir_all(&dir);
}
