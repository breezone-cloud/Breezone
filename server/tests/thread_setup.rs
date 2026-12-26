//! The routes to Thread networks kept by the `thread` service of the radio image, as Breezone
//! reads them from the folder they share, and the Thread network of the border router chosen for
//! Matter: for an admin only.

mod support;

use reqwest::{Method, StatusCode};
use serde_json::{json, Value};

async fn serve(router: axum::Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

async fn token(http: &reqwest::Client, base: &str, path: &str, user: &str) -> String {
    let v: Value = http.post(format!("{base}{path}")).json(&json!({"username": user, "password": "motdepasse1"})).send().await.unwrap().json().await.unwrap();
    v["access_token"].as_str().unwrap_or_else(|| panic!("{v}")).to_string()
}

async fn call(http: &reqwest::Client, base: &str, token: &str, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = http.request(method, format!("{base}{path}")).bearer_auth(token);
    if let Some(b) = body {
        req = req.json(&b);
    }
    let resp = req.send().await.unwrap();
    let status = resp.status();
    (status, serde_json::from_str(&resp.text().await.unwrap()).unwrap_or(Value::Null))
}

#[tokio::test]
async fn the_thread_routes_are_read_from_the_shared_folder_by_an_admin_only() {
    let dir = breezone_server::scratch::dir().join(format!("breezone-thread-setup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let shared = dir.join("thread");
    std::fs::create_dir_all(&shared).unwrap();
    // The only test of this binary: the variable is read by the handler.
    std::env::set_var("BREEZONE_THREAD_SETUP", &shared);
    let state = breezone_server::init_state(support::config(&dir.join("data"))).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = token(&http, &base, "/api/setup", "admin").await;

    // No service: nothing, and no error.
    let (s, v) = call(&http, &base, &admin, Method::GET, "/api/thread", None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v, json!({"available": false, "routes": []}));

    // A file left without the service running is not believed.
    std::fs::write(shared.join("routes"), "fd12::/64 fe80::1 eth0 1800\n").unwrap();
    let (_, v) = call(&http, &base, &admin, Method::GET, "/api/thread", None).await;
    assert_eq!(v["routes"], json!([]), "{v}");

    // Running, with no route yet, then with two.
    std::fs::write(shared.join("ready"), "").unwrap();
    std::fs::write(shared.join("routes"), "").unwrap();
    let (_, v) = call(&http, &base, &admin, Method::GET, "/api/thread", None).await;
    assert_eq!(v, json!({"available": true, "routes": []}));
    std::fs::write(shared.join("routes"), "fd12:3456:789a:1::/64 fe80::1c2 eth0 1800\nnot a route\nfd34::/64 fe80::2 eth0 -\n").unwrap();
    let (_, v) = call(&http, &base, &admin, Method::GET, "/api/thread", None).await;
    assert_eq!(
        v["routes"],
        json!([
            {"prefix": "fd12:3456:789a:1::/64", "router": "fe80::1c2", "interface": "eth0", "expires_in": 1800},
            {"prefix": "fd34::/64", "router": "fe80::2", "interface": "eth0", "expires_in": null}
        ]),
        "{v}"
    );

    // Someone who is not an admin does not read them.
    let (s, v) = call(&http, &base, &admin, Method::POST, "/api/users", Some(json!({"username": "tom", "password": "motdepasse1", "role": "user"}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let tom = token(&http, &base, "/api/auth/login", "tom").await;
    let (s, _) = call(&http, &base, &tom, Method::GET, "/api/thread", None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A border router's API (OpenThread REST): its active dataset and its border agent id, in
/// hexadecimal.
async fn border_router() -> u16 {
    use axum::routing::get;
    // Channel 15, network name "Maison", network key.
    let dataset = "000300000f03064d6169736f6e0510ffeeddccbbaa99887766554433221100";
    serve(axum::Router::new().route("/node/dataset/active", get(move || async move { dataset })).route("/node/ba-id", get(|| async { "\"0123456789ABCDEF0123456789ABCDEF\"" })))
        .await
}

#[tokio::test]
async fn the_thread_network_of_the_border_router_chosen_for_matter_goes_to_an_admin_only() {
    let dir = breezone_server::scratch::dir().join(format!("breezone-thread-credentials-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = breezone_server::init_state(support::config(&dir.join("data"))).await.unwrap();
    let db = state.db.clone();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = token(&http, &base, "/api/setup", "admin").await;

    // No border router chosen for Matter: nothing.
    let (s, v) = call(&http, &base, &admin, Method::GET, "/api/thread/credentials", None).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    let matter = breezone_server::db::insert_source(&db, "matter", "Matter", r#"{"host":"127.0.0.1:1"}"#).await.unwrap();
    let (s, _) = call(&http, &base, &admin, Method::GET, "/api/thread/credentials", None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // One chosen: its network, read from it, and never kept by a cache.
    let router = border_router().await;
    let config = format!(r#"{{"host":"127.0.0.1:1","thread_border_router":"127.0.0.1:{router}"}}"#);
    assert!(breezone_server::db::update_source(&db, matter, "Matter", &config, true).await.unwrap());
    let resp = http.get(format!("{base}/api/thread/credentials")).bearer_auth(&admin).send().await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers()["cache-control"], "private, no-store");
    let v: Value = resp.json().await.unwrap();
    assert_eq!(v, json!({"network": "Maison", "dataset": "000300000f03064d6169736f6e0510ffeeddccbbaa99887766554433221100", "border_agent": "0123456789abcdef0123456789abcdef"}));
    // Nor kept in the base: only the address of the border router is.
    let kept: Vec<String> = sqlx::query_scalar("SELECT config FROM sources").fetch_all(&db).await.unwrap();
    assert!(kept.iter().all(|c| !c.contains("ffeeddccbbaa")), "{kept:?}");

    // A Matter source turned off gives nothing; nor does a border router that does not answer.
    assert!(breezone_server::db::update_source(&db, matter, "Matter", &config, false).await.unwrap());
    let (s, _) = call(&http, &base, &admin, Method::GET, "/api/thread/credentials", None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert!(breezone_server::db::update_source(&db, matter, "Matter", r#"{"host":"127.0.0.1:1","thread_border_router":"127.0.0.1:1"}"#, true).await.unwrap());
    let (s, v) = call(&http, &base, &admin, Method::GET, "/api/thread/credentials", None).await;
    assert_eq!(s, StatusCode::BAD_GATEWAY, "{v}");
    assert!(breezone_server::db::update_source(&db, matter, "Matter", &config, true).await.unwrap());

    // Someone who is not an admin does not get it.
    let (s, v) = call(&http, &base, &admin, Method::POST, "/api/users", Some(json!({"username": "tom", "password": "motdepasse1", "role": "user"}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let tom = token(&http, &base, "/api/auth/login", "tom").await;
    let (s, v) = call(&http, &base, &tom, Method::GET, "/api/thread/credentials", None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert!(!v.to_string().contains("ffeeddccbbaa"));

    // Another installation (another Breezone) knows nothing of this one's network.
    let other_dir = dir.join("other");
    let other = breezone_server::init_state(support::config(&other_dir.join("data"))).await.unwrap();
    let other_base = format!("http://127.0.0.1:{}", serve(breezone_server::app(other)).await);
    let other_admin = token(&http, &other_base, "/api/setup", "admin").await;
    let (s, v) = call(&http, &other_base, &other_admin, Method::GET, "/api/thread/credentials", None).await;
    assert_eq!(s, StatusCode::NOT_FOUND, "{v}");
    let _ = std::fs::remove_dir_all(&dir);
}
