//! Whole parts of the home shared between nodes: the office shares its plugs and its energy, the
//! home shows them as its own devices, drives what the share lets it drive, and chooses what it
//! shows and in which rooms.

mod support;

use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

async fn serve(router: Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

/// A Shelly Pro 3EM with one relay, answering its local RPC API; `sets` counts the orders of
/// its relay.
async fn fake_shelly(relay: Arc<Mutex<bool>>, sets: Arc<AtomicU32>) -> u16 {
    let router = Router::new()
        .route("/rpc/Shelly.GetDeviceInfo", get(|| async { Json(json!({"id": "shellypro3em-c3d4", "app": "Pro3EM", "ver": "1.4.4", "gen": 2})) }))
        .route(
            "/rpc/Shelly.GetStatus",
            get(|State((relay, _)): State<(Arc<Mutex<bool>>, Arc<AtomicU32>)>| async move {
                Json(json!({
                    "em:0": {"id": 0, "a_act_power": 100.0, "b_act_power": 100.0, "c_act_power": 100.0, "total_act_power": 300.0, "a_voltage": 232.1},
                    "emdata:0": {"id": 0, "total_act": 1000.0, "total_act_ret": 0.0},
                    "switch:0": {"id": 0, "output": *relay.lock().unwrap(), "apower": 0.0, "aenergy": {"total": 900.0}},
                    "sys": {"uptime": 10}
                }))
            }),
        )
        .route(
            "/rpc/Switch.Set",
            get(|State((relay, sets)): State<(Arc<Mutex<bool>>, Arc<AtomicU32>)>, Query(q): Query<HashMap<String, String>>| async move {
                sets.fetch_add(1, Ordering::SeqCst);
                *relay.lock().unwrap() = q.get("on").map(String::as_str) == Some("true");
                Json(json!({"was_on": false}))
            }),
        )
        .with_state((relay, sets));
    serve(router).await
}

struct Server {
    base: String,
    http: reqwest::Client,
    token: String,
    state: breezone_server::AppState,
}

impl Server {
    async fn start(name: &str) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = breezone_server::scratch::dir().join(format!("breezone-fed-devices-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cfg = support::config(&dir);
        cfg.scan_port = 9;
        let state = breezone_server::init_state(cfg).await.unwrap();
        let port = serve(breezone_server::app(state.clone())).await;
        let http = reqwest::Client::new();
        let base = format!("http://127.0.0.1:{port}");
        let v: Value = http.post(format!("{base}/api/setup")).json(&json!({"username": "admin", "password": "motdepasse1"})).send().await.unwrap().json().await.unwrap();
        Self { base, http, token: v["access_token"].as_str().unwrap().into(), state }
    }

    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut req = self.http.request(method, format!("{}{path}", self.base)).bearer_auth(&self.token);
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status();
        (status, serde_json::from_str(&resp.text().await.unwrap()).unwrap_or(Value::Null))
    }

    async fn devices(&self) -> Vec<Value> {
        self.call(Method::GET, "/api/devices", None).await.1.as_array().cloned().unwrap_or_default()
    }
}

struct Sites {
    office: Server,
    home: Server,
    relay: Arc<Mutex<bool>>,
    /// The orders the relay received.
    sets: Arc<AtomicU32>,
    share_id: i64,
    node_id: i64,
    /// The office's room of the relay.
    office_room: i64,
}

impl Sites {
    /// The office has a Shelly (a meter and a relay, the relay in its « Bureau »), and shares
    /// `parts` with the home.
    async fn new(name: &str, parts: Value) -> Self {
        Self::reached(name, parts, false).await
    }

    /// `lossy`: the home reaches the office through a link that loses the answer of its first
    /// action.
    async fn reached(name: &str, parts: Value, lossy: bool) -> Self {
        let relay = Arc::new(Mutex::new(false));
        let sets = Arc::new(AtomicU32::new(0));
        let shelly = fake_shelly(Arc::clone(&relay), Arc::clone(&sets)).await;
        let office = Server::start(&format!("{name}-office")).await;
        let home = Server::start(&format!("{name}-home")).await;
        let public_url = if lossy { format!("http://127.0.0.1:{}", losing_first_answer(office.base.clone()).await) } else { office.base.clone() };

        let (s, source) = office.call(Method::POST, "/api/sources", Some(json!({"driver":"shelly","name":"Tableau","config":{"host": format!("127.0.0.1:{shelly}")}}))).await;
        assert_eq!(s, StatusCode::CREATED, "{source}");
        let (_, room) = office.call(Method::POST, "/api/rooms", Some(json!({"name":"Bureau"}))).await;
        let office_room = room["id"].as_i64().unwrap();
        let relay_id = office.devices().await.iter().find(|d| d["reference"] == "switch:0").unwrap()["id"].as_i64().unwrap();
        let (s, v) = office.call(Method::PUT, &format!("/api/devices/{relay_id}"), Some(json!({"room_id": office_room}))).await;
        assert_eq!(s, StatusCode::OK, "{v}");

        office.call(Method::PUT, "/api/node", Some(json!({"name":"Atelier","public_url": public_url}))).await;
        let (s, created) = office.call(Method::POST, "/api/shares", Some(json!({"label":"Maison","parts": parts}))).await;
        assert_eq!(s, StatusCode::CREATED, "{created}");
        let share_id = created["share"]["id"].as_i64().unwrap();
        let (s, node) = home.call(Method::POST, "/api/nodes", Some(json!({"token": created["token"]}))).await;
        assert_eq!(s, StatusCode::CREATED, "{node}");
        office.call(Method::POST, &format!("/api/shares/{share_id}/approve"), None).await;
        let sites = Self { node_id: node["id"].as_i64().unwrap(), office, home, relay, sets, share_id, office_room };
        sites.sync().await;
        sites
    }

    /// The home reads the office again and applies it to its devices.
    async fn sync(&self) {
        self.home.state.hub.poll_node(self.node_id).await;
        self.home.state.drivers.sync_nodes().await;
    }

    /// The device received from the office that has this trait.
    async fn home_device(&self, with_trait: &str) -> Option<Value> {
        self.home.devices().await.into_iter().find(|d| d["source"] == "breezone.node" && d["traits"].as_array().is_some_and(|t| t.iter().any(|t| t == with_trait)))
    }
}

/// Passes the requests on to `target`, but drops the connection instead of giving the answer of
/// the first action: done there, its answer lost on the way.
async fn losing_first_answer(target: String) -> u16 {
    let lost = Arc::new(AtomicBool::new(false));
    let http = reqwest::Client::new();
    let router = Router::new().fallback(move |req: axum::extract::Request| {
        let (lost, http, target) = (Arc::clone(&lost), http.clone(), target.clone());
        async move {
            let (parts, body) = req.into_parts();
            let body = axum::body::to_bytes(body, 1 << 20).await.unwrap();
            let path = parts.uri.path_and_query().map(|p| p.as_str().to_string()).unwrap_or_default();
            let mut out = http.request(parts.method.clone(), format!("{target}{path}")).body(body.to_vec());
            for (name, value) in parts.headers.iter().filter(|(n, _)| *n != axum::http::header::HOST && *n != axum::http::header::CONTENT_LENGTH) {
                out = out.header(name, value);
            }
            let answer = out.send().await.unwrap();
            if parts.method == Method::POST && path.ends_with("/actions") && !lost.swap(true, Ordering::SeqCst) {
                // The connection closes without an answer.
                panic!("the answer of the first action is lost on the way");
            }
            let mut resp = axum::response::Response::builder().status(answer.status());
            for (name, value) in answer.headers() {
                resp = resp.header(name, value);
            }
            resp.body(axum::body::Body::from(answer.bytes().await.unwrap())).unwrap()
        }
    });
    serve(router).await
}

#[tokio::test]
async fn an_action_whose_answer_is_lost_between_nodes_is_done_once() {
    let sites = Sites::reached("lossy", json!([{"part":"other","permission":"control"}]), true).await;
    let relay = sites.home_device("switch.relay@1").await.expect("the relay");
    // The live link tells the home what the office knows.
    tokio::spawn(Arc::clone(&sites.home.state.hub).run_node_links());
    let mut greeted = false;
    for _ in 0..100 {
        let (_, nodes) = sites.home.call(Method::GET, "/api/nodes", None).await;
        if nodes[0]["peer"]["version"].is_string() {
            greeted = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(greeted, "the nodes exchanged their capabilities");

    let (s, v) = sites.home.call(Method::POST, &format!("/api/devices/{}/actions", relay["id"]), Some(json!({"trait":"switch.relay","action":"set","params":{"on":true}}))).await;
    assert_eq!(s, StatusCode::OK, "sent again by the home, answered by the office: {v}");
    assert!(*sites.relay.lock().unwrap());
    assert_eq!(sites.sets.load(Ordering::SeqCst), 1, "the office ran the copy once");

    // The next action gets its own key: it runs.
    let (s, v) = sites.home.call(Method::POST, &format!("/api/devices/{}/actions", relay["id"]), Some(json!({"trait":"switch.relay","action":"set","params":{"on":false}}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert!(!*sites.relay.lock().unwrap());
    assert_eq!(sites.sets.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn the_parts_shared_by_a_node_are_devices_of_the_other_one() {
    let sites = Sites::new("parts", json!([{"part":"other","permission":"control"},{"part":"energy","permission":"read"}])).await;

    // The office tells what it shares.
    let (_, shares) = sites.office.call(Method::GET, "/api/shares", None).await;
    assert_eq!(shares[0]["parts"], json!([{"part":"energy","permission":"read"},{"part":"other","permission":"control"}]));
    assert_eq!(shares[0]["installations"], json!([]));

    // The home sees both devices, with their state, the relay in a room of its own.
    let relay = sites.home_device("switch.relay@1").await.expect("the relay");
    assert_eq!(relay["state"]["on"], false, "{relay}");
    let meter = sites.home_device("energy.meter@1").await.expect("the meter");
    assert_eq!(meter["state"]["power"], 300.0);
    let (_, rooms) = sites.home.call(Method::GET, "/api/rooms", None).await;
    let room = rooms.as_array().unwrap().iter().find(|r| r["name"] == "Atelier · Bureau").expect("the room of the relay");
    assert_eq!(relay["room_id"], room["id"]);
    // Its source is set in Settings › Servers, not among the modules.
    let (_, sources) = sites.home.call(Method::GET, "/api/sources", None).await;
    assert_eq!(sources, json!([]));
    let (_, nodes) = sites.home.call(Method::GET, "/api/nodes", None).await;
    let shared = &nodes[0]["shared"];
    assert_eq!(shared["parts"][1]["part"], "other");
    assert_eq!(shared["parts"][1]["count"], 1);
    assert_eq!(shared["rooms"][0]["name"], "Bureau");

    // Moved by hand to another room of the home: it stays there as the office changes.
    let (_, garage) = sites.home.call(Method::POST, "/api/rooms", Some(json!({"name":"Garage"}))).await;
    let (s, v) = sites.home.call(Method::PUT, &format!("/api/devices/{}", relay["id"]), Some(json!({"room_id": garage["id"]}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");

    // Driving the relay from the home switches it at the office.
    let (s, v) = sites.home.call(Method::POST, &format!("/api/devices/{}/actions", relay["id"]), Some(json!({"trait":"switch.relay","action":"set","params":{"on":true}}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert!(*sites.relay.lock().unwrap());
    sites.sync().await;
    let relay_now = sites.home_device("switch.relay@1").await.unwrap();
    assert_eq!(relay_now["state"]["on"], true);
    assert_eq!(relay_now["room_id"], garage["id"], "the room chosen by hand is kept");

    // Read-only parts are not driven.
    let (s, _) = sites.office.call(Method::PUT, &format!("/api/shares/{}", sites.share_id), Some(json!({"label":"Maison","parts":[{"part":"other","permission":"read"}]}))).await;
    assert_eq!(s, StatusCode::OK);
    sites.sync().await;
    let (s, _) = sites.home.call(Method::POST, &format!("/api/devices/{}/actions", relay["id"]), Some(json!({"trait":"switch.relay","action":"set","params":{"on":false}}))).await;
    assert_ne!(s, StatusCode::OK);
    assert!(*sites.relay.lock().unwrap(), "unchanged");
    // A part no longer shared goes away.
    assert!(sites.home.devices().await.iter().all(|d| d["id"] != meter["id"]), "energy no longer shared");
}

#[tokio::test]
async fn the_receiving_node_chooses_what_it_shows_and_where() {
    let sites = Sites::new("choices", json!([{"part":"other","permission":"control"},{"part":"energy","permission":"read"}])).await;
    let count = async || sites.home.devices().await.iter().filter(|d| d["source"] == "breezone.node").count();
    assert_eq!(count().await, 2);
    // Each says the server it comes from, as the installations of that server do.
    assert!(sites.home.devices().await.iter().filter(|d| d["source"] == "breezone.node").all(|d| d["node_id"] == sites.node_id));
    assert!(sites.home.devices().await.iter().filter(|d| d["source"] != "breezone.node").all(|d| d.get("node_id").is_none()));

    // Energy hidden: the meter goes.
    let path = format!("/api/nodes/{}/received", sites.node_id);
    let (s, v) = sites.home.call(Method::PUT, &path, Some(json!({"hidden_parts":["energy"]}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["shared"]["parts"][0]["shown"], false);
    assert_eq!(count().await, 1);

    // The office's « Bureau » goes to the home's « Salon ».
    let (_, salon) = sites.home.call(Method::POST, "/api/rooms", Some(json!({"name":"Salon"}))).await;
    let rooms = json!({ sites.office_room.to_string(): {"room": salon["id"]} });
    let (s, _) = sites.home.call(Method::PUT, &path, Some(json!({"rooms": rooms}))).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(count().await, 2, "energy shown again");
    let relay = sites.home.devices().await.into_iter().find(|d| d["source"] == "breezone.node" && d["room_id"] == salon["id"]);
    assert!(relay.is_some(), "the relay is in the Salon");

    // Its devices hidden.
    let rooms = json!({ sites.office_room.to_string(): "hidden" });
    sites.home.call(Method::PUT, &path, Some(json!({"rooms": rooms}))).await;
    assert_eq!(count().await, 1, "only the meter, which has no room");
    let (s, _) = sites.home.call(Method::PUT, &path, Some(json!({"hidden_parts":["garden"]}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_share_limited_to_rooms_gives_only_their_devices() {
    let sites = Sites::new("rooms", json!([{"part":"other","permission":"control"},{"part":"energy","permission":"read"}])).await;
    let (s, v) = sites
        .office
        .call(
            Method::PUT,
            &format!("/api/shares/{}", sites.share_id),
            Some(json!({"label":"Maison","parts":[{"part":"other","permission":"control"},{"part":"energy","permission":"read"}],"rooms":[sites.office_room]})),
        )
        .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["rooms"], json!([sites.office_room]));
    sites.sync().await;
    let shared: Vec<Value> = sites.home.devices().await.into_iter().filter(|d| d["source"] == "breezone.node").collect();
    assert_eq!(shared.len(), 1, "the meter has no room: not shared");
    // What the other node gets is the relay, with its own state: nothing of the meter.
    let relay = sites.office.devices().await.into_iter().find(|d| d["reference"] == "switch:0").unwrap();
    assert_eq!(shared[0]["kind"], relay["kind"]);
    assert_eq!(shared[0]["traits"], relay["traits"]);
    assert_eq!(shared[0]["state"]["on"], relay["state"]["on"]);
    let fields = |d: &Value| d["state"].as_object().map(|s| s.keys().cloned().collect::<std::collections::BTreeSet<_>>()).unwrap_or_default();
    assert!(fields(&shared[0]).is_subset(&fields(&relay)), "{} / {}", shared[0], relay);
    let (s, _) = sites
        .office
        .call(Method::PUT, &format!("/api/shares/{}", sites.share_id), Some(json!({"label":"Maison","parts":[{"part":"other","permission":"control"}],"rooms":[999]})))
        .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "unknown room");
    let (s, _) = sites.office.call(Method::PUT, &format!("/api/shares/{}", sites.share_id), Some(json!({"label":"Maison","parts":[]}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "no part");
}

#[tokio::test]
async fn removing_the_node_removes_its_devices() {
    let sites = Sites::new("remove", json!([{"part":"other","permission":"control"}])).await;
    assert_eq!(sites.home.devices().await.iter().filter(|d| d["source"] == "breezone.node").count(), 1);
    let (s, _) = sites.home.call(Method::DELETE, &format!("/api/nodes/{}", sites.node_id), None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    assert!(sites.home.devices().await.iter().all(|d| d["source"] != "breezone.node"));
}

#[tokio::test]
async fn the_climate_part_gives_every_installation_of_the_node() {
    use breezone_server::mock::{self, MockState};
    let mock: MockState = Arc::new(Mutex::new(mock::preset("bureau")));
    let ws = serve(mock::router_with_mac(Arc::clone(&mock), "AA:BB:CC:DD:EE:01")).await;
    let sites = Sites::new("climate", json!([{"part":"other","permission":"read"}])).await;
    // An installation added after the share: given as soon as the climate is.
    let (_, inst) = sites.office.call(Method::POST, "/api/installations", Some(json!({"name":"Atelier","host":"127.0.0.1","port":ws}))).await;
    sites.office.state.hub.poll_all().await;
    let remote = async || {
        let (_, status) = sites.home.call(Method::GET, "/api/status", None).await;
        status.as_array().unwrap().iter().filter(|i| i["access"] == "node").count()
    };
    sites.sync().await;
    assert_eq!(remote().await, 0, "no climate shared");
    let (s, v) =
        sites.office.call(Method::PUT, &format!("/api/shares/{}", sites.share_id), Some(json!({"label":"Maison","parts":[{"part":"climate","permission":"control"}]}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["installations"][0]["id"], inst["id"]);
    assert_eq!(v["permission"], "control");
    sites.sync().await;
    assert_eq!(remote().await, 1);
    // Hidden on the home: the installation goes, and comes back.
    let path = format!("/api/nodes/{}/received", sites.node_id);
    sites.home.call(Method::PUT, &path, Some(json!({"hidden_parts":["climate"]}))).await;
    assert_eq!(remote().await, 0);
    sites.home.call(Method::PUT, &path, Some(json!({"hidden_parts":[]}))).await;
    assert_eq!(remote().await, 1);

    // Limited to a room: its zone only, the answer to a command included, and no schedule (they
    // are those of the whole installation).
    let zone = sites.office.devices().await.into_iter().find(|d| d["reference"] == json!({"system_id": 1, "zone_id": 1})).unwrap();
    sites.office.call(Method::PUT, &format!("/api/devices/{}", zone["id"]), Some(json!({"room_id": sites.office_room}))).await;
    let share = json!({"label":"Maison","parts":[{"part":"climate","permission":"control"}],"rooms":[sites.office_room]});
    assert_eq!(sites.office.call(Method::PUT, &format!("/api/shares/{}", sites.share_id), Some(share)).await.0, StatusCode::OK);
    sites.sync().await;
    let zones = async || {
        let (_, status) = sites.home.call(Method::GET, "/api/status", None).await;
        let inst = status.as_array().unwrap().iter().find(|i| i["access"] == "node").unwrap().clone();
        (inst["id"].as_i64().unwrap(), inst["zones"].as_array().unwrap().iter().map(|z| z["zone_id"].as_i64().unwrap()).collect::<Vec<_>>())
    };
    let (id, shown) = zones().await;
    assert_eq!(shown, [1]);
    let (s, v) = sites.home.call(Method::PATCH, &format!("/api/installations/{id}/zones/1/1"), Some(json!({"on": true}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(zones().await.1, [1], "nothing more after a command");
    let op = json!({"op":"create","input":{"name":"Nuit","days":[1],"time":"03:00","zones":[{"system_id":1,"zone_id":2}],"action":{"on":true}}});
    let refused = sites.home.state.hub.schedule_remote(sites.node_id, inst["id"].as_i64().unwrap(), &serde_json::from_value(op).unwrap(), "admin").await.unwrap_err();
    assert!(refused.message.en.contains("limited to some rooms"), "{}", refused.message.en);
}

#[tokio::test]
async fn a_group_of_a_user_does_not_reach_another_home() {
    let sites = Sites::new("group", json!([{"part":"other","permission":"control"}])).await;
    let timer = json!({"delay_minutes": 1, "target": {"kind": "devices", "device_type": "switch", "trait": "switch.relay", "action": "set", "params": {"on": true}}});
    let grant = |home: i64| json!({"home": home, "scope": "all", "permission": "control"});
    let mut status = vec![];
    for (name, grants) in [("lea", json!([grant(0)])), ("tom", json!([grant(0), grant(sites.node_id)]))] {
        let (s, v) = sites.home.call(Method::POST, "/api/users", Some(json!({"username": name, "password": "motdepasse1", "role": "user", "grants": grants}))).await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        let login = sites.home.http.post(format!("{}/api/auth/login", sites.home.base)).json(&json!({"username": name, "password": "motdepasse1"}));
        let v: Value = login.send().await.unwrap().json().await.unwrap();
        let resp = sites.home.http.post(format!("{}/api/timers", sites.home.base)).bearer_auth(v["access_token"].as_str().unwrap()).json(&timer).send().await.unwrap();
        status.push(resp.status());
    }
    assert_eq!(status, [StatusCode::FORBIDDEN, StatusCode::CREATED]);
}

#[tokio::test]
async fn the_picture_of_a_shared_camera_comes_through_the_node() {
    // A camera at the office whose still image is a small PNG.
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot really a png, enough for the type";
    let camera = serve(Router::new().route("/snap.png", get(|| async { ([(axum::http::header::CONTENT_TYPE, "image/png")], PNG) }))).await;
    let sites = Sites::new("camera", json!([{"part":"cameras","permission":"read"}])).await;
    let (s, v) = sites
        .office
        .call(
            Method::POST,
            "/api/sources",
            Some(json!({"driver":"generic_camera","name":"Portail","config":{"name":"Portail","image_url": format!("http://127.0.0.1:{camera}/snap.png")}})),
        )
        .await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    sites.sync().await;

    let cam = sites.home_device("camera@1").await.expect("the camera, shared");
    let resp = sites.home.http.get(format!("{}/api/devices/{}/picture", sites.home.base, cam["id"])).bearer_auth(&sites.home.token).send().await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers()["content-type"], "image/png");
    assert_eq!(resp.bytes().await.unwrap().as_ref(), PNG);

    // The office no longer shares its cameras: no picture any more.
    let (s, _) = sites.office.call(Method::PUT, &format!("/api/shares/{}", sites.share_id), Some(json!({"label":"Maison","parts":[{"part":"energy","permission":"read"}]}))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = sites.home.call(Method::GET, &format!("/api/devices/{}/picture", cam["id"]), None).await;
    assert_ne!(s, StatusCode::OK);
}

#[tokio::test]
async fn the_live_view_of_a_shared_camera_comes_through_the_node() {
    // Two cameras at the office, one of which gives a live video (HLS).
    let camera = serve(
        Router::new()
            .route("/snap.png", get(|| async { ([(axum::http::header::CONTENT_TYPE, "image/png")], "png") }))
            .route("/live.m3u8", get(|| async { "#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:7\n#EXTINF:2.0,\nseg7.ts\n" }))
            .route("/seg7.ts", get(|| async { vec![0x47u8; 188] })),
    )
    .await;
    let sites = Sites::new("live", json!([{"part":"cameras","permission":"read"}])).await;
    for name in ["Portail", "Garage"] {
        let config = json!({"name": name, "image_url": format!("http://127.0.0.1:{camera}/snap.png")});
        let (s, v) = sites.office.call(Method::POST, "/api/sources", Some(json!({"driver":"generic_camera","name":name,"config":config}))).await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
    }
    // The form of this module takes RTSP only: the playlist is written as another one would give it.
    sqlx::query("UPDATE sources SET config = json_set(config, '$.stream_url', ?) WHERE name = 'Portail'")
        .bind(format!("http://127.0.0.1:{camera}/live.m3u8"))
        .execute(&sites.office.state.db)
        .await
        .unwrap();
    sites.sync().await;
    let cameras = sites.home.devices().await;
    let id = |name: &str| cameras.iter().find(|d| d["source"] == "breezone.node" && d["name"] == name).unwrap()["id"].as_i64().unwrap();

    let (s, opened) = sites.home.call(Method::POST, &format!("/api/devices/{}/live", id("Portail")), None).await;
    assert_eq!(s, StatusCode::OK, "{opened}");
    let url = opened["url"].as_str().unwrap();
    let read = |path: String| {
        let request = sites.home.http.get(format!("{}{path}", sites.home.base));
        async move { request.send().await.unwrap() }
    };
    let playlist = read(url.to_string()).await;
    assert_eq!(playlist.status(), StatusCode::OK);
    let playlist = playlist.text().await.unwrap();
    let segment = playlist.lines().find(|l| !l.starts_with('#')).unwrap().to_string();
    let segment = read(url.replace("index.m3u8", &segment)).await;
    assert_eq!(segment.headers()["content-type"], "video/mp2t");
    assert_eq!(segment.bytes().await.unwrap().len(), 188);

    // What the office answers is told with its name.
    let (s, v) = sites.home.call(Method::POST, &format!("/api/devices/{}/live", id("Garage")), None).await;
    assert_eq!(s, StatusCode::BAD_GATEWAY);
    assert!(v["error"].as_str().unwrap().contains("Atelier"), "{v}");

    // The office no longer shares its cameras: no live view any more, even before the home knows.
    let (s, _) = sites.office.call(Method::PUT, &format!("/api/shares/{}", sites.share_id), Some(json!({"label":"Maison","parts":[{"part":"energy","permission":"read"}]}))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = sites.home.call(Method::POST, &format!("/api/devices/{}/live", id("Portail")), None).await;
    assert_ne!(s, StatusCode::OK);
}

#[tokio::test]
async fn what_the_accounts_read_comes_through_the_node_that_shares_them() {
    use breezone_server::mock::{self, MockState};
    let mock: MockState = Arc::new(Mutex::new(mock::preset("bureau")));
    let ws = serve(mock::router_with_mac(Arc::clone(&mock), "AA:BB:CC:DD:EE:02")).await;
    let parts = json!([{"part":"climate","permission":"control"},{"part":"accounts","permission":"control"}]);
    let sites = Sites::new("accounts", parts.clone()).await;
    let (_, inst) = sites.office.call(Method::POST, "/api/installations", Some(json!({"name":"Atelier","host":"127.0.0.1","port":ws}))).await;
    let office_inst = inst["id"].as_i64().unwrap();
    sites.office.state.hub.poll_all().await;

    // The office's contract, a flat price, and what Enedis measured yesterday.
    let path = format!("/api/installations/{office_inst}/electricity");
    let (s, v) = sites.office.call(Method::PUT, &format!("{path}/contract"), Some(json!({"country":"FR","supplier":"EDF","offer":"custom","power_kva":9,"currency":"EUR"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let flat = json!({"subscription": 15.0, "profiles": [{"id":"base","name":"Base","slots":[{"start":"00:00","name":"Base","price":0.2}]}], "calendar": {"day_start":"00:00","weekdays":["base","base","base","base","base","base","base"]}});
    let (s, v) = sites.office.call(Method::PUT, &format!("{path}/prices/2020-01-01"), Some(flat)).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let db = &sites.office.state.db;
    sqlx::query("INSERT INTO accounts (kind, config, created_at, updated_at) VALUES ('linky', '{\"prm\":\"12345678901234\"}', 0, 0)").execute(db).await.unwrap();
    let tz = sites.office.state.cfg.timezone;
    let yesterday = (chrono::Utc::now().with_timezone(&tz) - chrono::Duration::days(1)).format("%Y-%m-%d").to_string();
    sqlx::query("INSERT INTO linky_days (prm, day, consumption) VALUES ('12345678901234', ?, 12000)").bind(&yesterday).execute(db).await.unwrap();

    // The share gives its accounts read only, whatever was asked.
    let (_, share) = sites.office.call(Method::GET, "/api/shares", None).await;
    let given = share.as_array().unwrap().iter().find(|s| s["id"] == sites.share_id).unwrap()["parts"].clone();
    assert!(given.as_array().unwrap().iter().any(|p| p["part"] == "accounts" && p["permission"] == "read"), "{given}");

    sites.sync().await;
    let (_, status) = sites.home.call(Method::GET, "/api/status", None).await;
    let home_inst = status.as_array().unwrap().iter().find(|i| i["access"] == "node").expect("the office's installation")["id"].as_i64().unwrap();
    let path = format!("/api/installations/{home_inst}/electricity");

    let (s, tariff) = sites.home.call(Method::GET, &path, None).await;
    assert_eq!(s, StatusCode::OK, "{tariff}");
    assert_eq!((tariff["contract"]["supplier"].clone(), tariff["can_edit"].clone()), (json!("EDF"), json!(false)), "{tariff}");
    let (_, price) = sites.home.call(Method::GET, &format!("{path}/price"), None).await;
    assert_eq!(price["now"]["price"], json!(0.2), "{price}");
    let (_, linky) = sites.home.call(Method::GET, &format!("/api/energy/linky?days=30&installation_id={home_inst}"), None).await;
    assert_eq!(linky["prm"], "…1234", "the number of the meter stays at the office: {linky}");
    let day = linky["days"].as_array().unwrap().iter().find(|d| d["day"] == json!(yesterday)).cloned().unwrap_or_default();
    assert_eq!(day["consumption"], json!(12.0), "{linky}");
    assert_eq!(linky["role"], "none", "only its own block at home");

    // Set at the office only.
    let (s, _) = sites.home.call(Method::PUT, &format!("{path}/contract"), Some(json!({"country":"FR","supplier":"Autre","offer":"custom","power_kva":6,"currency":"EUR"}))).await;
    assert_eq!(s, StatusCode::CONFLICT);

    // Hidden at home, then no longer shared: nothing comes through.
    let received = format!("/api/nodes/{}/received", sites.node_id);
    sites.home.call(Method::PUT, &received, Some(json!({"hidden_parts":["accounts"]}))).await;
    let (_, tariff) = sites.home.call(Method::GET, &path, None).await;
    assert!(tariff["contract"].is_null(), "{tariff}");
    sites.home.call(Method::PUT, &received, Some(json!({"hidden_parts":[]}))).await;
    let (s, v) =
        sites.office.call(Method::PUT, &format!("/api/shares/{}", sites.share_id), Some(json!({"label":"Maison","parts":[{"part":"climate","permission":"control"}]}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    sites.sync().await;
    let (_, tariff) = sites.home.call(Method::GET, &path, None).await;
    assert!(tariff["contract"].is_null(), "{tariff}");
    let (_, linky) = sites.home.call(Method::GET, &format!("/api/energy/linky?installation_id={home_inst}"), None).await;
    assert!(linky["prm"].is_null() && linky["days"].as_array().unwrap().is_empty(), "{linky}");
}
