//! The menu of an installation: its administrators arrange it and add dashboards to it, for
//! everyone; each user adds their own, which no one else sees. Nothing of it reaches another
//! installation.

mod support;

use breezone_server::mock::{self, MockState};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

async fn serve(router: axum::Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

struct Client {
    base: String,
    http: reqwest::Client,
    token: String,
}

impl Client {
    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut req = self.http.request(method, format!("{}{}", self.base, path)).bearer_auth(&self.token);
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status();
        (status, serde_json::from_str(&resp.text().await.unwrap()).unwrap_or(Value::Null))
    }
}

async fn token(http: &reqwest::Client, base: &str, path: &str, user: &str) -> String {
    let v: Value = http.post(format!("{base}{path}")).json(&json!({"username": user, "password": "motdepasse1"})).send().await.unwrap().json().await.unwrap();
    v["access_token"].as_str().unwrap_or_else(|| panic!("{v}")).to_string()
}

struct Homes {
    db: breezone_server::db::Db,
    http: reqwest::Client,
    base: String,
    admin: Client,
    /// Of the first installation only (one of its zones).
    user: Client,
    home: i64,
    studio: i64,
}

async fn two_homes(name: &str) -> Homes {
    let dir = breezone_server::scratch::dir().join(format!("breezone-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = support::config(&dir);
    cfg.scan_port = 9;
    let state = breezone_server::init_state(cfg).await.unwrap();
    let db = state.db.clone();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };
    let mut homes = Vec::new();
    for name in ["Maison", "Studio"] {
        let ws = serve(mock::router(Arc::new(Mutex::new(mock::preset("maison"))) as MockState)).await;
        let (_, v) = admin.call(Method::POST, "/api/installations", Some(json!({"name": name, "host": "127.0.0.1", "port": ws}))).await;
        homes.push(v["id"].as_i64().unwrap_or_else(|| panic!("{v}")));
    }
    let (home, studio) = (homes[0], homes[1]);
    let (_, devices) = admin.call(Method::GET, "/api/devices", None).await;
    let zone = devices.as_array().unwrap().iter().find(|d| d["installation_id"] == json!(home)).unwrap()["id"].to_string();
    admin
        .call(
            Method::POST,
            "/api/users",
            Some(json!({"username": "camille", "password": "motdepasse1", "role": "user", "grants": [{"scope": "device", "ref": zone, "permission": "control"}]})),
        )
        .await;
    let user = Client { token: token(&http, &base, "/api/auth/login", "camille").await, base: base.clone(), http: http.clone() };
    Homes { db, http, base, admin, user, home, studio }
}

#[tokio::test]
async fn the_menu_is_arranged_by_the_administrators_for_everyone() {
    let Homes { db, http, base, admin, user, home, studio } = two_homes("menu").await;
    let menu = format!("/api/installations/{home}/menu");
    let others = format!("/api/installations/{studio}/menu");

    // As it comes.
    let (s, v) = user.call(Method::GET, &menu, None).await;
    assert_eq!((s, v), (StatusCode::OK, json!({"items": [], "can_edit": false})));
    assert_eq!(http.get(format!("{base}{menu}")).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);

    // A dashboard is added, then the menu arranged: everyone gets it, only an administrator does it.
    let evening = json!({"name": "Soirée", "icon": "moon"});
    let (s, _) = user.call(Method::POST, &format!("{menu}/boards"), Some(evening.clone())).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, v) = admin.call(Method::POST, &format!("{menu}/boards"), Some(evening.clone())).await;
    assert_eq!((s, v["board"].clone()), (StatusCode::CREATED, evening), "{v}");
    let board = v["id"].as_str().unwrap().to_string();
    let places = json!({"items": [{"id": board}, {"id": "home_3d", "hidden": true}]});
    let (s, _) = user.call(Method::PUT, &menu, Some(places.clone())).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, v) = admin.call(Method::PUT, &menu, Some(places)).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (_, v) = user.call(Method::GET, &menu, None).await;
    assert_eq!(v["items"], json!([{"id": board, "hidden": false, "board": {"name": "Soirée", "icon": "moon"}}, {"id": "home_3d", "hidden": true}]), "{v}");
    let (s, v) = admin.call(Method::PUT, &format!("{menu}/boards/{board}"), Some(json!({"name": "Nuit", "icon": "star"}))).await;
    assert_eq!((s, v["board"]["name"].clone()), (StatusCode::OK, json!("Nuit")), "{v}");

    // It is a page to fill, of this installation only.
    let layout = json!({"version": 1, "blocks": [{"id": "w", "type": "weather", "size": "half", "config": {}}]});
    let page = |id: i64| format!("/api/installations/{id}/dashboard?page={board}");
    let (s, v) = admin.call(Method::PUT, &format!("/api/installations/{home}/dashboard/default?page={board}"), Some(layout.clone())).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (_, v) = user.call(Method::GET, &page(home), None).await;
    assert_eq!((v["source"].clone(), v["layout"].clone()), (json!("installation"), layout.clone()), "{v}");
    let (s, _) = user.call(Method::PUT, &page(home), Some(layout.clone())).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = admin.call(Method::GET, &page(studio), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "not a page of the other installation");
    let (_, v) = admin.call(Method::GET, &others, None).await;
    assert_eq!(v["items"], json!([]), "the other installation keeps its own menu");
    let (s, _) = user.call(Method::GET, &others, None).await;
    assert!(s.is_client_error(), "an installation this user is not given: {s}");
    let (s, _) = admin.call(Method::DELETE, &format!("{others}/boards/{board}"), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // The menu goes with the configuration.
    let file = breezone_server::backup::export(&db, "test").await.unwrap();
    assert_eq!(file["tables"]["menus"].as_array().map(Vec::len), Some(1), "{}", file["tables"]["menus"]);

    // Deleted, it takes everyone's layout of it.
    let (s, _) = user.call(Method::DELETE, &format!("{menu}/boards/{board}"), None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = admin.call(Method::DELETE, &format!("{menu}/boards/{board}"), None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (s, _) = user.call(Method::GET, &page(home), None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM dashboards").fetch_one(&db).await.unwrap();
    assert_eq!(left, 0);

    // The installation takes its menu with it.
    let (s, _) = admin.call(Method::DELETE, &format!("/api/installations/{home}"), None).await;
    assert!(s.is_success());
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM menus").fetch_one(&db).await.unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn a_dashboard_of_ones_own_is_seen_by_no_one_else() {
    let Homes { db, admin, user, home, studio, .. } = two_homes("own-boards").await;
    let menu = format!("/api/installations/{home}/menu");
    let boards = format!("{menu}/mine/boards");
    let (_, shared) = admin.call(Method::POST, &format!("{menu}/boards"), Some(json!({"name": "Soirée", "icon": "moon"}))).await;

    // No right needed but to see the installation; it goes after what everyone has.
    let (s, first) = user.call(Method::POST, &boards, Some(json!({"name": "Mes plantes", "icon": "tree"}))).await;
    assert_eq!((s, &first["mine"]), (StatusCode::CREATED, &json!(true)), "{first}");
    let (_, second) = user.call(Method::POST, &boards, Some(json!({"name": "Bureau", "icon": "sun"}))).await;
    let (s, v) = user.call(Method::PUT, &format!("{menu}/mine"), Some(json!({"items": [{"id": "lights"}, {"id": second["id"], "hidden": true}, {"id": first["id"]}]}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let mut hidden = second.clone();
    hidden["hidden"] = json!(true);
    assert_eq!(v, json!({"items": [shared, hidden, first], "can_edit": false}));
    let id = first["id"].as_str().unwrap();
    let (s, v) = user.call(Method::PUT, &format!("{boards}/{id}"), Some(json!({"name": "Jardin", "icon": "tree"}))).await;
    assert_eq!((s, &v["board"]["name"]), (StatusCode::OK, &json!("Jardin")), "{v}");

    // Filled by its user, for them only.
    let layout = json!({"version": 1, "blocks": [{"id": "w", "type": "weather", "size": "half", "config": {}}]});
    let page = |installation: i64| format!("/api/installations/{installation}/dashboard?page={id}");
    let (s, v) = user.call(Method::PUT, &page(home), Some(layout.clone())).await;
    assert_eq!((s, &v["source"], &v["can_set_default"]), (StatusCode::OK, &json!("mine"), &json!(false)), "{v}");

    // Not the administrator, whatever they try.
    let (_, v) = admin.call(Method::GET, &menu, None).await;
    assert_eq!(v["items"], json!([shared]), "{v}");
    assert_eq!(admin.call(Method::GET, &page(home), None).await.0, StatusCode::BAD_REQUEST);
    for path in [format!("{boards}/{id}"), format!("{menu}/boards/{id}")] {
        assert_eq!(admin.call(Method::DELETE, &path, None).await.0, StatusCode::NOT_FOUND, "{path}");
    }
    // Their own has no layout for everyone, even set by an administrator.
    let (_, own) = admin.call(Method::POST, &boards, Some(json!({"name": "À moi", "icon": "star"}))).await;
    let default = format!("/api/installations/{home}/dashboard/default?page={}", own["id"].as_str().unwrap());
    assert_eq!(admin.call(Method::PUT, &default, Some(layout)).await.0, StatusCode::BAD_REQUEST);
    // Arranging everyone's menu neither takes them in nor loses them.
    let (s, v) = admin.call(Method::PUT, &menu, Some(json!({"items": [{"id": own["id"]}, {"id": "lights"}, {"id": shared["id"]}]}))).await;
    assert_eq!((s, &v["items"]), (StatusCode::OK, &json!([{"id": "lights", "hidden": false}, shared, own])), "{v}");

    // Nor the other installation, or a user who does not see it.
    let others = format!("/api/installations/{studio}/menu");
    let (_, v) = admin.call(Method::GET, &others, None).await;
    assert_eq!(v["items"], json!([]), "the other installation has none of them");
    assert_eq!(admin.call(Method::GET, &page(studio), None).await.0, StatusCode::BAD_REQUEST);
    assert!(user.call(Method::POST, &format!("{others}/mine/boards"), Some(json!({"name": "X", "icon": "sun"}))).await.0.is_client_error());

    // Deleted, its blocks go; the user gone, all of theirs does.
    assert_eq!(user.call(Method::DELETE, &format!("{boards}/{id}"), None).await.0, StatusCode::NO_CONTENT);
    let count = |sql: &'static str| sqlx::query_scalar::<_, i64>(sql).fetch_one(&db);
    assert_eq!(count("SELECT COUNT(*) FROM dashboards").await.unwrap(), 0);
    let (_, users) = admin.call(Method::GET, "/api/users", None).await;
    let camille = users.as_array().unwrap().iter().find(|u| u["username"] == "camille").unwrap()["id"].to_string();
    assert!(admin.call(Method::DELETE, &format!("/api/users/{camille}"), None).await.0.is_success());
    assert_eq!(count("SELECT COUNT(*) FROM user_menus").await.unwrap(), 1, "the administrator's are left");
}
