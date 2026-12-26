//! The notifications on the phones: a session registers its phone, a rule's message reaches the
//! relay encrypted for each phone of the administrators, and a phone without the app is forgotten.

mod support;

use axum::http::StatusCode as Code;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use breezone_server::{automations, db, AppState};
use reqwest::{Method, StatusCode};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

const PHONE: &str = "phone-token-aaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const OTHER: &str = "phone-token-bbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const REMOVED: &str = "phone-token-gonegonegonegonegonegonegone";
const BROKEN: &str = "phone-token-brokenbrokenbrokenbrokenbrok";

async fn serve(router: axum::Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

struct Home {
    state: AppState,
    base: String,
    http: reqwest::Client,
    /// What the relay was given.
    relayed: Arc<Mutex<Vec<Value>>>,
}

impl Home {
    async fn new(name: &str) -> Self {
        Self::of(name, breezone_server::config::Config::for_tests).await
    }

    async fn of(name: &str, config: impl Fn(std::path::PathBuf) -> breezone_server::config::Config) -> Self {
        let relayed: Arc<Mutex<Vec<Value>>> = Arc::default();
        let kept = Arc::clone(&relayed);
        let relay = serve(axum::Router::new().route(
            "/v1/send",
            axum::routing::post(move |axum::Json(v): axum::Json<Value>| {
                let status = match v["token"].as_str() {
                    Some(REMOVED) => Code::GONE,
                    Some(BROKEN) => Code::BAD_GATEWAY,
                    _ => Code::NO_CONTENT,
                };
                kept.lock().unwrap().push(v);
                async move { status }
            }),
        ))
        .await;
        let dir = breezone_server::scratch::dir().join(format!("breezone-push-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cfg = config(dir);
        cfg.push_relay = Some(format!("http://127.0.0.1:{relay}"));
        let state = breezone_server::init_state(cfg).await.unwrap();
        let port = serve(breezone_server::app(state.clone())).await;
        Home { state, base: format!("http://127.0.0.1:{port}"), http: reqwest::Client::new(), relayed }
    }

    async fn call(&self, token: &str, method: Method, path: &str, body: Value) -> (StatusCode, Value) {
        let mut req = self.http.request(method, format!("{}{path}", self.base)).bearer_auth(token);
        if !body.is_null() {
            req = req.json(&body);
        }
        let r = req.send().await.unwrap();
        (r.status(), r.json().await.unwrap_or(Value::Null))
    }

    async fn sign_in(&self, user: &str) -> String {
        let body = json!({"username": user, "password": "motdepasse1", "device_name": format!("Téléphone de {user}")});
        let v: Value = self.http.post(format!("{}/api/auth/login", self.base)).json(&body).send().await.unwrap().json().await.unwrap();
        v["access_token"].as_str().unwrap_or_else(|| panic!("{v}")).to_string()
    }

    async fn admin(&self) -> String {
        let v: Value =
            self.http.post(format!("{}/api/setup", self.base)).json(&json!({"username": "admin", "password": "motdepasse1"})).send().await.unwrap().json().await.unwrap();
        v["access_token"].as_str().unwrap().to_string()
    }

    async fn register(&self, session: &str, token: &str, key: &[u8; 32]) -> Value {
        let (s, v) = self.call(session, Method::PUT, "/api/push", json!({"platform": "android", "token": token, "key": STANDARD.encode(key)})).await;
        assert_eq!(s, StatusCode::OK, "{v}");
        v
    }

    fn take(&self) -> Vec<Value> {
        std::mem::take(&mut *self.relayed.lock().unwrap())
    }
}

/// Reads a message as the app does.
fn open(sent: &Value, key: &[u8; 32]) -> Option<Value> {
    let raw = STANDARD.decode(sent["data"].as_str().unwrap()).unwrap();
    let (nonce, sealed) = raw.split_at(12);
    let cipher = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).unwrap());
    let mut sealed = sealed.to_vec();
    let plain = cipher.open_in_place(Nonce::try_assume_unique_for_key(nonce).unwrap(), Aad::from(sent["ref"].as_str().unwrap()), &mut sealed).ok()?;
    Some(serde_json::from_slice(plain).unwrap())
}

#[tokio::test]
async fn a_message_reaches_each_phone_encrypted() {
    let home = Home::new("all").await;
    let first = home.admin().await;
    let second = home.sign_in("admin").await;
    let (_, before) = home.call(&first, Method::GET, "/api/push", Value::Null).await;
    assert_eq!(before, json!({"available": true, "receives": true, "phone": null}));
    let registered = home.register(&first, PHONE, &[1; 32]).await;
    home.register(&second, OTHER, &[2; 32]).await;

    automations::notify(&home.state, "Congélateur", "La porte est restée ouverte", "test", None).await.unwrap();
    let mut sent = home.take();
    sent.sort_by_key(|v| v["token"].to_string());
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0]["ref"], registered["phone"]["ref"]);
    let read = open(&sent[0], &[1; 32]).unwrap();
    assert_eq!((&read["title"], &read["body"]), (&json!("Congélateur"), &json!("La porte est restée ouverte")));
    assert!(open(&sent[0], &[2; 32]).is_none(), "the key of the other phone does not read it");
    assert!(open(&sent[1], &[2; 32]).is_some());
    // The relay is told nothing else.
    let mut fields: Vec<&String> = sent[0].as_object().unwrap().keys().collect();
    fields.sort();
    assert_eq!(fields, ["data", "platform", "ref", "token"]);
    assert!(!sent[0].to_string().contains("Congélateur"));

    // The key is not kept in clear.
    let kept = db::push_phones(&home.state.db).await.unwrap();
    assert!(kept.iter().all(|p| p.key != STANDARD.encode([1; 32]) && p.key != STANDARD.encode([2; 32])));
}

#[tokio::test]
async fn a_user_gets_nothing_of_the_home_but_their_test() {
    let home = Home::new("user").await;
    let admin = home.admin().await;
    let (s, v) = home.call(&admin, Method::POST, "/api/users", json!({"username": "invite", "password": "motdepasse1", "role": "user"})).await;
    assert!(s.is_success(), "{v}");
    let guest = home.sign_in("invite").await;
    let view = home.register(&guest, OTHER, &[2; 32]).await;
    assert_eq!(view["receives"], false);
    automations::notify(&home.state, "Alarme", "Désarmée", "test", None).await.unwrap();
    assert!(home.take().is_empty(), "the messages of the home are for its administrators");
    let (s, _) = home.call(&guest, Method::POST, "/api/push/test", Value::Null).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    assert_eq!(home.take()[0]["token"], OTHER);
    // The administrator's phone is not registered: the guest's is not shown in its place.
    let (_, seen) = home.call(&admin, Method::GET, "/api/push", Value::Null).await;
    assert_eq!(seen["phone"], Value::Null);
    let (s, _) = home.call(&admin, Method::POST, "/api/push/test", Value::Null).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_phone_goes_with_its_session_and_its_app() {
    let home = Home::new("gone").await;
    let first = home.admin().await;
    let second = home.sign_in("admin").await;
    // Signed in again on the same phone: one notification, not two.
    home.register(&first, PHONE, &[1; 32]).await;
    home.register(&second, PHONE, &[2; 32]).await;
    automations::notify(&home.state, "Règle", "Message", "test", None).await.unwrap();
    assert_eq!(home.take().len(), 1);
    // Firebase renewed the token: the reference the app knows stays.
    let (_, before) = home.call(&second, Method::GET, "/api/push", Value::Null).await;
    assert!(before["phone"]["last_sent_at"].is_i64(), "{before}");
    let after = home.register(&second, OTHER, &[2; 32]).await;
    assert_eq!(after["phone"]["ref"], before["phone"]["ref"]);
    // Signed out elsewhere: its phone receives nothing more.
    let (_, sessions) = home.call(&first, Method::GET, "/api/sessions", Value::Null).await;
    let id = sessions.as_array().unwrap().iter().find(|s| s["current"] == false).unwrap()["id"].as_i64().unwrap();
    home.call(&first, Method::DELETE, &format!("/api/sessions/{id}"), Value::Null).await;
    assert!(db::push_phones(&home.state.db).await.unwrap().is_empty());
    // The app removed from the phone: forgotten, and the rule did not fail.
    home.register(&first, REMOVED, &[1; 32]).await;
    automations::notify(&home.state, "Règle", "Message", "test", None).await.unwrap();
    assert!(db::push_phones(&home.state.db).await.unwrap().is_empty());
    // The relay out of order: the rule tells it, and the phone stays.
    home.register(&first, BROKEN, &[1; 32]).await;
    assert!(automations::notify(&home.state, "Règle", "Message", "test", None).await.is_err());
    let (_, view) = home.call(&first, Method::GET, "/api/push", Value::Null).await;
    assert_eq!(view["phone"]["last_error"], "HTTP 502");
    let (s, _) = home.call(&first, Method::DELETE, "/api/push", Value::Null).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_wrong_registration_is_refused() {
    let home = Home::new("wrong").await;
    let admin = home.admin().await;
    let good = json!({"platform": "ios", "token": PHONE, "key": STANDARD.encode([1; 32])});
    for (field, wrong) in
        [("platform", json!("web")), ("token", json!("short")), ("token", json!(format!("{PHONE} {PHONE}"))), ("key", json!("AAAA")), ("key", json!("pas du base64"))]
    {
        let mut body = good.clone();
        body[field] = wrong;
        let (s, v) = home.call(&admin, Method::PUT, "/api/push", body).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "{field}: {v}");
    }
    let (_, token) = home.call(&admin, Method::POST, "/api/tokens", json!({"name": "script"})).await;
    let (s, _) = home.call(token["token"].as_str().unwrap(), Method::PUT, "/api/push", good).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = home.call("nobody", Method::GET, "/api/push", Value::Null).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

/// A relay alone, as a Shelly switch serves it.
async fn shelly() -> u16 {
    use axum::routing::get;
    let info = json!({"id": "shelly1-a1b2", "app": "Plus1", "ver": "1.4.4", "gen": 2});
    let status = json!({"switch:0": {"id": 0, "output": false, "apower": 0.0, "aenergy": {"total": 0.0}}, "sys": {"uptime": 10}});
    serve(
        axum::Router::new()
            .route("/rpc/Shelly.GetDeviceInfo", get(move || async move { axum::Json(info) }))
            .route("/rpc/Shelly.GetStatus", get(move || async move { axum::Json(status) }))
            .route("/rpc/Switch.Set", get(|| async { axum::Json(json!({"was_on": false})) })),
    )
    .await
}

#[tokio::test]
async fn an_account_is_told_only_of_the_devices_it_sees() {
    let home = Home::of("sees", |dir| support::config(&dir)).await;
    let admin = home.admin().await;
    let source = json!({"driver": "shelly", "name": "Garage", "config": {"host": format!("127.0.0.1:{}", shelly().await)}});
    let (s, v) = home.call(&admin, Method::POST, "/api/sources", source).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let (_, devices) = home.call(&admin, Method::GET, "/api/devices", Value::Null).await;
    let relay = devices.as_array().unwrap().iter().find(|d| d["kind"] == "switch.relay").unwrap_or_else(|| panic!("{devices}"))["id"].as_i64().unwrap();

    let mut ids = vec![];
    for (name, grants, token) in [
        ("lea", json!([{"home": 0, "scope": "device", "ref": relay.to_string(), "permission": "read"}]), PHONE),
        ("bob", json!([{"home": 0, "scope": "part", "ref": "lights", "permission": "control"}]), OTHER),
    ] {
        let (s, v) = home.call(&admin, Method::POST, "/api/users", json!({"username": name, "password": "motdepasse1", "role": "user", "grants": grants})).await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        assert_eq!(v["notifications"], false, "a user gets nothing until an administrator says so");
        let id = v["id"].as_i64().unwrap();
        let (_, v) = home.call(&admin, Method::PUT, &format!("/api/users/{id}"), json!({"notifications": true})).await;
        assert_eq!(v["notifications"], true);
        let session = home.sign_in(name).await;
        assert_eq!(home.register(&session, token, &[1; 32]).await["receives"], true);
        ids.push(id);
    }
    let run = |actions: Value| {
        let (home, admin) = (&home, &admin);
        async move {
            let rule = json!({"name": "Garage", "when": {"kind": "time", "time": "07:30"}, "actions": actions});
            let (s, v) = home.call(admin, Method::POST, "/api/automations", rule).await;
            assert!(s.is_success(), "{v}");
            let (s, v) = home.call(admin, Method::POST, &format!("/api/automations/{}/run", v["id"]), Value::Null).await;
            assert!(s.is_success(), "{v}");
            let mut to: Vec<String> = vec![];
            // The run may go on after its answer.
            for _ in 0..50 {
                to.extend(home.take().iter().map(|v| v["token"].as_str().unwrap().to_string()));
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            to.sort();
            to
        }
    };
    let told = json!({"kind": "notify", "message": "Message"});
    let garage = json!([{"kind": "device", "device_id": relay, "trait": "switch.relay", "action": "set", "params": {"on": true}}, told]);
    assert_eq!(run(garage.clone()).await, [PHONE], "bob does not see this device");
    assert_eq!(run(json!([told])).await, [PHONE, OTHER], "about no device: every account that gets them");

    // The access taken back, the notifications follow.
    home.call(&admin, Method::PUT, &format!("/api/users/{}", ids[0]), json!({"grants": []})).await;
    assert!(run(garage).await.is_empty());
}

#[tokio::test]
async fn an_administrator_chooses_the_accounts_and_the_phones() {
    let home = Home::new("chooses").await;
    let admin = home.admin().await;
    let phone = home.sign_in("admin").await;
    let sent = || async {
        automations::notify(&home.state, "Règle", "Message", "test", None).await.unwrap();
        home.take().len()
    };
    let account = || async { home.call(&admin, Method::GET, "/api/users", Value::Null).await.1[0].clone() };
    home.register(&phone, PHONE, &[1; 32]).await;
    let seen = account().await;
    let (id, session) = (seen["id"].as_i64().unwrap(), seen["phones"][0]["id"].as_i64().unwrap());
    assert_eq!((seen["phones"].as_array().unwrap().len(), &seen["phones"][0]["notifications"]), (1, &json!(true)));
    assert_eq!(sent().await, 1);

    let path = format!("/api/users/{id}/phones/{session}");
    let (s, v) = home.call(&admin, Method::PUT, &path, json!({"notifications": false})).await;
    assert_eq!((s, &v["phones"][0]["notifications"]), (StatusCode::OK, &json!(false)));
    assert_eq!(sent().await, 0);
    // A renewed token leaves it off; the owner turns it on again from the phone.
    assert_eq!(home.register(&phone, OTHER, &[1; 32]).await["phone"]["enabled"], false);
    let (_, v) = home.call(&phone, Method::PUT, "/api/push", json!({"platform": "android", "token": OTHER, "key": STANDARD.encode([1; 32]), "enabled": true})).await;
    assert_eq!(v["phone"]["enabled"], true);
    assert_eq!(sent().await, 1);

    // The whole account.
    home.call(&admin, Method::PUT, &format!("/api/users/{id}"), json!({"notifications": false})).await;
    assert_eq!(sent().await, 0);
    assert_eq!(home.call(&phone, Method::GET, "/api/push", Value::Null).await.1["receives"], false);

    // A phone that never turned them on, or of someone else; a user has no say in it.
    home.call(&phone, Method::DELETE, "/api/push", Value::Null).await;
    assert_eq!(home.call(&admin, Method::PUT, &path, json!({"notifications": true})).await.0, StatusCode::CONFLICT);
    home.call(&admin, Method::POST, "/api/users", json!({"username": "lea", "password": "motdepasse1", "role": "user"})).await;
    let lea = home.sign_in("lea").await;
    home.register(&lea, PHONE, &[2; 32]).await;
    assert_eq!(home.call(&lea, Method::PUT, &path, json!({"notifications": true})).await.0, StatusCode::FORBIDDEN);
    let theirs = home.call(&admin, Method::GET, "/api/users", Value::Null).await.1.as_array().unwrap().iter().find(|u| u["username"] == "lea").unwrap()["phones"][0]["id"].clone();
    assert_eq!(home.call(&admin, Method::PUT, &format!("/api/users/{id}/phones/{theirs}"), json!({"notifications": false})).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_phone_tells_whether_its_owner_is_home() {
    let home = Home::of("presence", |dir| support::config(&dir)).await;
    let admin = home.admin().await;
    let (_, v) = home.call(&admin, Method::POST, "/api/users", json!({"username": "lea", "password": "motdepasse1", "role": "user"})).await;
    let id = v["id"].as_i64().unwrap();
    let sign_in = |from: &'static str| {
        let home = &home;
        async move {
            let body = json!({"username": "lea", "password": "motdepasse1", "device_name": "Pixel (Android)"});
            let v: Value = home.http.post(format!("{}/api/auth/login", home.base)).header("x-forwarded-for", from).json(&body).send().await.unwrap().json().await.unwrap();
            (v["access_token"].as_str().unwrap().to_string(), v["refresh_token"].as_str().unwrap().to_string())
        }
    };
    let account = || async { home.call(&admin, Method::GET, "/api/users", Value::Null).await.1.as_array().unwrap().iter().find(|u| u["id"] == id).unwrap().clone() };
    let sources = || async { db::list_sources(&home.state.db).await.unwrap().len() };

    let (away, _) = sign_in("8.8.8.8").await;
    let (phone, refresh) = sign_in("10.255.255.7").await;
    let (s, v) = home.call(&phone, Method::PUT, "/api/presence/phone", Value::Null).await;
    assert_eq!((s, &v["phone"]["address"], &v["phone"]["away_after"]), (StatusCode::OK, &json!("10.255.255.7"), &json!(10)), "{v}");
    assert_eq!(home.call(&away, Method::GET, "/api/presence/phone", Value::Null).await.1["phone"], Value::Null, "each phone for itself");
    assert_eq!(sources().await, 1);
    assert_eq!(home.call(&admin, Method::GET, "/api/sources", Value::Null).await.1, json!([]), "set with its owner, not among the modules");

    // Told here rather than by the network: the machine of the tests may not be allowed to ping.
    // It was there and no longer answers: its owner left. Told by hand since, it holds.
    let session = db::presence_phones(&home.state.db).await.unwrap()[0].session_id;
    db::note_presence_phone(&home.state.db, session, Some(true), Some(true)).await.unwrap();
    db::set_presence(&home.state.db, id, true).await.unwrap();
    breezone_server::presence::follow_with(&home.state, |_| None).await.unwrap();
    assert_eq!(account().await["home"], true, "a server that cannot look for it says nothing");
    breezone_server::presence::follow_with(&home.state, |_| Some(false)).await.unwrap();
    assert_eq!(account().await["home"], false);
    home.call(&phone, Method::PUT, "/api/presence", json!({"home": true})).await;
    breezone_server::presence::follow_with(&home.state, |_| Some(false)).await.unwrap();
    assert_eq!(account().await["home"], true);

    // An administrator changes where it is looked for; the notifications are left alone.
    let path = format!("/api/users/{id}/phones/{session}");
    let (s, v) = home.call(&admin, Method::PUT, &path, json!({"presence": {"address": "10.255.255.8", "away_after": 15}})).await;
    let mine = v["phones"].as_array().unwrap().iter().find(|p| p["id"] == session).unwrap();
    assert_eq!((s, &mine["presence"]["address"], &mine["presence"]["away_after"], &mine["address"]), (StatusCode::OK, &json!("10.255.255.8"), &json!(15), &json!("10.255.255.7")));
    assert_eq!(home.call(&admin, Method::PUT, &path, json!({"presence": {"address": "8.8.8.8"}})).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(home.call(&phone, Method::PUT, &path, json!({"presence": null})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(sources().await, 1);
    home.call(&admin, Method::PUT, &path, json!({"presence": null})).await;
    assert_eq!(sources().await, 0);

    // Signed out, nothing looks for it any more.
    home.call(&phone, Method::PUT, "/api/presence/phone", Value::Null).await;
    assert_eq!(sources().await, 1);
    home.call(&phone, Method::POST, "/api/auth/logout", json!({"refresh_token": refresh})).await;
    breezone_server::presence::follow(&home.state).await.unwrap();
    assert_eq!(sources().await, 0);
}

#[tokio::test]
async fn a_phone_says_by_itself_whether_it_is_home() {
    let home = Home::of("report", |dir| support::config(&dir)).await;
    let admin = home.admin().await;
    home.call(&admin, Method::POST, "/api/users", json!({"username": "lea", "password": "motdepasse1", "role": "user"})).await;
    let phone = home.sign_in("lea").await;
    const PATH: &str = "/api/presence/phone";
    let sources = || async { db::list_sources(&home.state.db).await.unwrap() };
    let lea = || async {
        home.call(&admin, Method::GET, "/api/presence", Value::Null).await.1["people"].as_array().unwrap().iter().find(|p| p["username"] == "lea").map(|p| p["home"].clone())
    };

    assert_eq!(home.call(&phone, Method::POST, PATH, json!({"home": true})).await.0, StatusCode::NOT_FOUND, "not turned on");
    // Turned on away from home: its address is not needed.
    let (s, v) = home.call(&phone, Method::PUT, PATH, Value::Null).await;
    assert_eq!((s, &v["phone"]["address"], &v["phone"]["there"]), (StatusCode::OK, &json!(""), &Value::Null), "{v}");
    assert_eq!(home.http.get(format!("{}/media/instance", home.base)).send().await.unwrap().text().await.unwrap(), v["instance"].as_str().unwrap());
    assert!(sources().await.is_empty());

    // Home, it gives its address; away, the one it has there is not listened to.
    let (s, v) = home.call(&phone, Method::POST, PATH, json!({"home": true, "address": "10.255.255.7"})).await;
    assert_eq!((s, &v["phone"]["address"], &v["phone"]["there"]), (StatusCode::OK, &json!("10.255.255.7"), &json!(true)), "{v}");
    assert_eq!((sources().await.len(), lea().await), (1, Some(json!(true))));
    home.call(&phone, Method::POST, PATH, json!({"home": true, "address": "10.255.255.9"})).await;
    let (_, v) = home.call(&phone, Method::POST, PATH, json!({"home": false, "address": "192.168.50.2"})).await;
    assert_eq!((&v["phone"]["address"], &v["phone"]["there"]), (&json!("10.255.255.9"), &json!(false)));
    assert_eq!((sources().await.len(), lea().await), (1, Some(json!(false))));
    // An address outside of a home is never looked for.
    let (_, v) = home.call(&phone, Method::POST, PATH, json!({"home": true, "address": "8.8.8.8"})).await;
    assert_eq!(v["phone"]["address"], "10.255.255.9");

    // The rules may follow that person alone, once known.
    let rule = |user: &str| json!({"name": "Léa part", "triggers": [{"kind": "presence", "home": false, "user": user}], "conditions": [], "actions": [{"kind": "notify", "message": "x"}]});
    let (s, v) = home.call(&admin, Method::POST, "/api/automations", rule("lea")).await;
    assert!(s.is_success(), "{v}");
    assert_eq!(home.call(&admin, Method::POST, "/api/automations", rule("bob")).await.0, StatusCode::BAD_REQUEST);
    home.call(&phone, Method::DELETE, PATH, Value::Null).await;
    assert_eq!(home.call(&phone, Method::GET, PATH, Value::Null).await.1["phone"], Value::Null);
    assert!(sources().await.is_empty());
}

#[tokio::test]
async fn the_place_of_the_home_is_told_to_those_who_see_it() {
    let home = Home::of("place", |dir| support::config(&dir)).await;
    let admin = home.admin().await;
    let id = db::home_installation(&home.state.db).await.unwrap().unwrap();
    home.call(&admin, Method::POST, "/api/users", json!({"username": "lea", "password": "motdepasse1", "role": "user"})).await;
    let guest = home.sign_in("lea").await;
    let path = format!("/api/installations/{id}/position");
    let at = json!({"latitude": 45.89912, "longitude": 6.12881});
    assert_eq!(home.call(&guest, Method::PUT, &path, at.clone()).await.0, StatusCode::NOT_FOUND);
    assert_eq!(home.call(&admin, Method::PUT, &path, json!({"latitude": 95.0, "longitude": 6.0})).await.0, StatusCode::BAD_REQUEST);
    let (search, asked) = (format!("{path}/search"), json!({"query": "1 rue de la Paix, Annecy", "country": "FR"}));
    assert_eq!(home.call(&guest, Method::POST, &search, asked.clone()).await.0, StatusCode::NOT_FOUND);
    assert_eq!(home.call(&admin, Method::POST, &search, asked).await.0, StatusCode::CONFLICT, "this server asks nothing of the internet");
    let (s, v) = home.call(&admin, Method::PUT, &path, at.clone()).await;
    assert_eq!((s, &v["pin"]), (StatusCode::OK, &at));
    assert_eq!(home.call(&admin, Method::GET, "/api/presence/phone", Value::Null).await.1["place"], at);
    assert_eq!(home.call(&guest, Method::GET, "/api/presence/phone", Value::Null).await.1["place"], Value::Null, "not a home they see");
    // The services of the weather only get the neighbourhood.
    let place = home.state.weather.place(None).await.unwrap();
    assert_eq!((place.lat, place.lon), (45.9, 6.13));
    let shown = home.call(&admin, Method::GET, "/api/status", Value::Null).await.1.to_string();
    assert!(!shown.contains("45.899"), "the exact point is not in what everyone gets");
    db::set_installation_pin(&home.state.db, id, None).await.unwrap();
    assert_eq!(home.call(&admin, Method::GET, &path, Value::Null).await.1["pin"], Value::Null);
}

#[tokio::test]
async fn a_phone_signing_in_again_takes_its_session_back() {
    let home = Home::of("again", |dir| support::config(&dir)).await;
    let admin = home.admin().await;
    for name in ["lea", "bob"] {
        home.call(&admin, Method::POST, "/api/users", json!({"username": name, "password": "motdepasse1", "role": "user"})).await;
    }
    let post = |path: &'static str, body: Value| {
        let home = &home;
        async move {
            let v: Value = home.http.post(format!("{}{path}", home.base)).header("x-forwarded-for", "10.255.255.7").json(&body).send().await.unwrap().json().await.unwrap();
            (v["access_token"].as_str().unwrap_or_default().to_string(), v["refresh_token"].as_str().unwrap_or_default().to_string())
        }
    };
    let sign_in =
        |user: &'static str, device: Value| post("/api/auth/login", json!({"username": user, "password": "motdepasse1", "device_name": "Pixel 9a (Android)", "device_id": device}));
    let phones = |user: &'static str| {
        let (home, admin) = (&home, &admin);
        async move {
            let users = home.call(admin, Method::GET, "/api/users", Value::Null).await.1;
            users.as_array().unwrap().iter().find(|u| u["username"] == user).unwrap()["phones"].as_array().unwrap().clone()
        }
    };
    let (one, two) = (json!("a".repeat(64)), json!("b".repeat(64)));

    let (phone, old) = sign_in("lea", one.clone()).await;
    home.register(&phone, PHONE, &[1; 32]).await;
    assert_eq!(home.call(&phone, Method::PUT, "/api/presence/phone", Value::Null).await.0, StatusCode::OK);
    // The same model beside it, and the same phone for someone else: each its own.
    sign_in("lea", two.clone()).await;
    let (bob, _) = sign_in("bob", one.clone()).await;
    let before = phones("lea").await;
    assert_eq!(before.len(), 2);
    let kept = before.iter().find(|p| p["notifications"] == true).unwrap()["id"].clone();

    let (again, token) = sign_in("lea", one.clone()).await;
    let after = phones("lea").await;
    assert_eq!(after.len(), 2);
    let mine = after.iter().find(|p| p["id"] == kept).unwrap();
    assert_eq!((&mine["notifications"], &mine["presence"]["address"]), (&json!(true), &json!("10.255.255.7")));
    assert_eq!(home.call(&again, Method::GET, "/api/me", Value::Null).await.0, StatusCode::OK);
    assert_eq!(home.call(&bob, Method::GET, "/api/me", Value::Null).await.0, StatusCode::OK);
    assert_eq!(phones("bob").await.len(), 1);
    assert_eq!(post("/api/auth/refresh", json!({"refresh_token": old})).await.1, "", "the session before is over");
    assert_ne!(post("/api/auth/refresh", json!({"refresh_token": token})).await.1, "");

    // An older app says nothing of its phone, nor is anything else than an identifier listened to.
    let (_, older) = sign_in("lea", Value::Null).await;
    sign_in("lea", json!("x")).await;
    sign_in("lea", json!("x")).await;
    assert_eq!(phones("lea").await.len(), 5);
    // Updated, it does when it renews its session: signing in again no longer adds one.
    post("/api/auth/refresh", json!({"refresh_token": older, "device_id": "c".repeat(64)})).await;
    sign_in("lea", json!("c".repeat(64))).await;
    assert_eq!(phones("lea").await.len(), 5);
}
