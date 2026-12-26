//! Moving the Zigbee coordinator from Breezone: a request left in the folder shared with the radio
//! container, which rewrites the address alone.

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
async fn the_coordinator_moves_through_the_shared_folder_and_only_for_an_admin() {
    let dir = breezone_server::scratch::dir().join(format!("breezone-zigbee-setup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let shared = dir.join("radio-setup");
    std::fs::create_dir_all(&shared).unwrap();
    // The only test of this binary: the variable is read by the handlers.
    std::env::set_var("BREEZONE_ZIGBEE_SETUP", &shared);
    std::env::set_var("BREEZONE_ZIGBEE_HOST", "zigbee:8080");
    let state = breezone_server::init_state(support::config(&dir.join("data"))).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = token(&http, &base, "/api/setup", "admin").await;
    let path = "/api/zigbee/setup/coordinator";
    let to = |a: &str| Some(json!({"coordinator": a}));

    // No container yet.
    let (s, _) = call(&http, &base, &admin, Method::PUT, path, to("192.168.1.77")).await;
    assert_eq!(s, StatusCode::CONFLICT);

    // The container is there, configured, with a coordinator on the network.
    for (name, text) in [("ready", ""), ("configured", ""), ("coordinator", "COORDINATOR=192.168.1.40:6638\n")] {
        std::fs::write(shared.join(name), text).unwrap();
    }
    let (s, v) = call(&http, &base, &admin, Method::GET, "/api/zigbee/setup", None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!((&v["coordinator"], &v["moving"]), (&json!("192.168.1.40:6638"), &json!(false)), "{v}");
    // Just started: Zigbee2MQTT does not answer yet, it is not an error.
    assert_eq!(v["starting"], json!(true), "{v}");
    // Started long ago: unreachable is unreachable.
    std::fs::File::options().write(true).open(shared.join("configured")).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(600)).unwrap();
    let (_, v) = call(&http, &base, &admin, Method::GET, "/api/zigbee/setup", None).await;
    assert_eq!(v["starting"], json!(false), "{v}");

    for bad in ["", "a b", "x\nTOKEN=y", "$(id)", ":6638"] {
        let (s, v) = call(&http, &base, &admin, Method::PUT, path, to(bad)).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{bad:?}: {v}");
    }
    assert!(!shared.join("move").exists());

    let (s, v) = call(&http, &base, &admin, Method::PUT, path, to(" slzb-mr1.local:7638 ")).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["moving"], json!(true), "{v}");
    assert_eq!(std::fs::read_to_string(shared.join("move")).unwrap(), "COORDINATOR=slzb-mr1.local:7638\n");

    // Someone who is not an admin neither reads nor moves it.
    let (s, v) = call(&http, &base, &admin, Method::POST, "/api/users", Some(json!({"username": "tom", "password": "motdepasse1", "role": "user"}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let tom = token(&http, &base, "/api/auth/login", "tom").await;
    let (s, _) = call(&http, &base, &tom, Method::GET, "/api/zigbee/setup", None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = call(&http, &base, &tom, Method::PUT, path, to("10.0.0.1")).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert_eq!(std::fs::read_to_string(shared.join("move")).unwrap(), "COORDINATOR=slzb-mr1.local:7638\n");

    // A USB stick: nothing to move.
    std::fs::write(shared.join("coordinator"), "COORDINATOR=\n").unwrap();
    let (s, _) = call(&http, &base, &admin, Method::PUT, path, to("10.0.0.1")).await;
    assert_eq!(s, StatusCode::CONFLICT);

    // Several networks, each on a coordinator of its own (the two radios of an SLZB-MR1U).
    std::fs::write(shared.join("coordinator"), "COORDINATOR=192.168.1.40:6638\n").unwrap();
    std::fs::remove_file(shared.join("move")).unwrap();
    let start = |c: &str| Some(json!({"coordinator": c, "name": "SLZB-MR1U · CC2652P7"}));
    // A container from before has room for one network only.
    let (_, v) = call(&http, &base, &admin, Method::GET, "/api/zigbee/setup", None).await;
    assert_eq!(v["more"], json!(false), "{v}");
    let (s, _) = call(&http, &base, &admin, Method::POST, "/api/zigbee/setup", start("192.168.1.40:7638")).await;
    assert_eq!(s, StatusCode::CONFLICT);
    for n in 2..=4 {
        std::fs::create_dir_all(shared.join(format!("network-{n}"))).unwrap();
    }
    let (_, v) = call(&http, &base, &admin, Method::GET, "/api/zigbee/setup", None).await;
    assert_eq!(v["more"], json!(true), "{v}");
    // A coordinator has one network: the same, with or without its port.
    let (s, _) = call(&http, &base, &admin, Method::POST, "/api/zigbee/setup", start("192.168.1.40")).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, v) = call(&http, &base, &admin, Method::POST, "/api/zigbee/setup", start("192.168.1.40:7638")).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let second = &v["networks"][1];
    assert_eq!((&second["id"], &second["host"], &second["name"]), (&json!(2), &json!("zigbee:8081"), &json!("SLZB-MR1U · CC2652P7")), "{v}");
    assert_eq!((&second["coordinator"], &second["configured"], &second["starting"]), (&json!("192.168.1.40:7638"), &json!(false), &json!(true)), "{v}");
    let request = std::fs::read_to_string(shared.join("network-2/request")).unwrap();
    // Another channel than the first network's.
    assert!(request.starts_with("COORDINATOR=192.168.1.40:7638\nCHANNEL=15\n"), "{request}");
    assert_eq!(second["token"].as_str(), request.lines().find_map(|l| l.strip_prefix("TOKEN=")), "{request}");
    // The first network is told as before.
    assert_eq!((&v["coordinator"], &v["host"]), (&json!("192.168.1.40:6638"), &json!("zigbee:8080")), "{v}");
    let (s, _) = call(&http, &base, &admin, Method::POST, "/api/zigbee/setup", start("192.168.1.40:7638")).await;
    assert_eq!(s, StatusCode::CONFLICT);

    // Its coordinator moves once it runs, not onto that of another network.
    let move_second = |c: &str| Some(json!({"coordinator": c, "network": 2}));
    let (s, _) = call(&http, &base, &admin, Method::PUT, path, move_second("10.0.0.9")).await;
    assert_eq!(s, StatusCode::CONFLICT);
    std::fs::write(shared.join("network-2/configured"), "").unwrap();
    std::fs::write(shared.join("network-2/coordinator"), "COORDINATOR=192.168.1.40:7638\n").unwrap();
    let (s, _) = call(&http, &base, &admin, Method::PUT, path, move_second("192.168.1.40")).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, v) = call(&http, &base, &admin, Method::PUT, path, move_second("10.0.0.9")).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(std::fs::read_to_string(shared.join("network-2/move")).unwrap(), "COORDINATOR=10.0.0.9\n");
    assert!(!shared.join("move").exists());
    let (s, _) = call(&http, &base, &tom, Method::POST, "/api/zigbee/setup", start("10.0.0.20")).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let _ = std::fs::remove_dir_all(&dir);
}
