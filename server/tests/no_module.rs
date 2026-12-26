//! What is answered when no module is installed. The modules known are those of the whole process:
//! nothing in this file may install one.

use reqwest::StatusCode;
use serde_json::{json, Value};

#[tokio::test]
async fn without_the_module_no_phone_tells_who_is_home() {
    let dir = breezone_server::scratch::dir().join(format!("breezone-no-module-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = breezone_server::init_state(breezone_server::config::Config::for_tests(dir)).await.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, breezone_server::app(state)).await.unwrap() });
    let http = reqwest::Client::new();

    let admin: Value = http.post(format!("{base}/api/setup")).json(&json!({"username": "admin", "password": "motdepasse1"})).send().await.unwrap().json().await.unwrap();
    let answer = http.put(format!("{base}/api/presence/phone")).bearer_auth(admin["access_token"].as_str().unwrap()).send().await.unwrap();
    assert_eq!(answer.status(), StatusCode::CONFLICT);
    assert_eq!(answer.json::<Value>().await.unwrap()["code"], "module");
}
