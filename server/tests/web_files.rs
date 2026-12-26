//! How the web UI and the API are sent: the files of the build with their compressed copies, the
//! files of a version kept by the browser, the answers of the API compressed.

mod support;

use reqwest::header::{ACCEPT_ENCODING, CACHE_CONTROL, CONTENT_ENCODING, VARY};
use serde_json::{json, Value};
use std::io::Read;

async fn serve(web: &std::path::Path) -> String {
    let dir = breezone_server::scratch::dir().join(format!("breezone-web-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = support::config(&dir);
    cfg.web_dir = web.to_path_buf();
    let state = breezone_server::init_state(cfg).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let app = breezone_server::app(state);
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://127.0.0.1:{port}")
}

#[tokio::test]
async fn the_web_ui_is_sent_compressed_once_and_kept_by_the_browser() {
    let web = breezone_server::scratch::dir().join(format!("breezone-web-dist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&web);
    std::fs::create_dir_all(web.join("assets")).unwrap();
    std::fs::write(web.join("index.html"), "<html><head></head><body></body></html>").unwrap();
    let script = "console.log('Breezone');\n".repeat(200);
    std::fs::write(web.join("assets/index-abc123.js"), &script).unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    std::io::Write::write_all(&mut gz, script.as_bytes()).unwrap();
    std::fs::write(web.join("assets/index-abc123.js.gz"), gz.finish().unwrap()).unwrap();
    let base = serve(&web).await;
    let http = reqwest::Client::new();

    // The copy made at build time, as it is, kept a year.
    let r = http.get(format!("{base}/assets/index-abc123.js")).header(ACCEPT_ENCODING, "gzip").send().await.unwrap();
    assert_eq!(r.headers()[CONTENT_ENCODING], "gzip");
    assert_eq!(r.headers()[VARY], "accept-encoding");
    assert_eq!(r.headers()[CACHE_CONTROL], "public, max-age=31536000, immutable");
    let mut text = String::new();
    flate2::read::GzDecoder::new(&r.bytes().await.unwrap()[..]).read_to_string(&mut text).unwrap();
    assert_eq!(text, script);
    // A browser that takes no compression gets the file itself.
    let r = http.get(format!("{base}/assets/index-abc123.js")).send().await.unwrap();
    assert!(r.headers().get(CONTENT_ENCODING).is_none());
    assert_eq!(r.text().await.unwrap(), script);
    // The page is always asked again (it names the files of the version installed); a file
    // of a former version is not found, never kept.
    let r = http.get(format!("{base}/maison")).send().await.unwrap();
    assert_eq!(r.headers()[CACHE_CONTROL], "no-cache");
    let r = http.get(format!("{base}/assets/index-old.js")).send().await.unwrap();
    assert_eq!((r.status().as_u16(), r.headers()[CACHE_CONTROL].to_str().unwrap()), (404, "no-store"));

    // The answers of the API are compressed when they are worth it.
    let setup = http.post(format!("{base}/api/setup")).json(&json!({"username": "admin", "password": "motdepasse1"})).send().await.unwrap();
    let token = setup.json::<Value>().await.unwrap()["access_token"].as_str().unwrap().to_string();
    let r = http.get(format!("{base}/api/traits")).bearer_auth(&token).header(ACCEPT_ENCODING, "br, gzip").send().await.unwrap();
    assert_eq!(r.headers()[CONTENT_ENCODING], "br");
    let r = http.get(format!("{base}/api/version")).header(ACCEPT_ENCODING, "br, gzip").send().await.unwrap();
    assert!(r.headers().get(CONTENT_ENCODING).is_none(), "too small to be worth it");
    let _ = std::fs::remove_dir_all(&web);
}
