//! The plan of the home: the administrators draw it, everyone reads it without the devices they may
//! not see, and what is deleted leaves it.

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

fn plan(room: i64, devices: &[i64]) -> Value {
    json!({
        "version": 1,
        "site": {"w": 30, "d": 20, "north": 0, "items": []},
        "buildings": [{"id": "b1", "name": "Maison", "x": 5, "y": 5, "rot": 0, "roof": "flat", "ground": 0, "levels": [{
            "id": "l1", "name": "Rez-de-chaussée", "h": 2.5, "slab": 0.2,
            "rooms": [{"id": "r1", "name": "Salon", "room_id": room, "poly": [[0, 0], [6, 0], [6, 5], [0, 5]]}],
        }]}],
        "devices": devices.iter().map(|d| json!({"device_id": d, "level": "l1", "x": 1, "y": 1, "h": 1})).collect::<Vec<_>>(),
    })
}

fn placed(view: &Value) -> Vec<i64> {
    view["plan"]["devices"].as_array().unwrap_or_else(|| panic!("{view}")).iter().map(|d| d["device_id"].as_i64().unwrap()).collect()
}

/// What the furniture of the land, then of the floor, shows.
fn linked(view: &Value) -> Vec<Option<i64>> {
    [&view["plan"]["site"], &view["plan"]["buildings"][0]["levels"][0]].iter().flat_map(|x| x["items"].as_array().unwrap()).map(|i| i["device_id"].as_i64()).collect()
}

#[tokio::test]
async fn the_plan_is_drawn_by_the_administrators_and_shows_each_their_devices() {
    let dir = breezone_server::scratch::dir().join(format!("breezone-home-plan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = support::config(&dir);
    cfg.scan_port = 9;
    let state = breezone_server::init_state(cfg).await.unwrap();
    let db = state.db.clone();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };
    // Two installations: the devices of the one a user is not given must not reach them.
    for name in ["Maison", "Studio"] {
        let ws = serve(mock::router(Arc::new(Mutex::new(mock::preset("maison"))) as MockState)).await;
        let (s, v) = admin.call(Method::POST, "/api/installations", Some(json!({"name": name, "host": "127.0.0.1", "port": ws}))).await;
        assert!(s.is_success(), "{v}");
    }
    let (_, devices) = admin.call(Method::GET, "/api/devices", None).await;
    let all: Vec<(i64, i64)> = devices.as_array().unwrap().iter().filter_map(|d| Some((d["id"].as_i64()?, d["installation_id"].as_i64()?))).collect();
    let mine = all[0];
    let other = *all.iter().find(|d| d.1 != mine.1).unwrap_or_else(|| panic!("{devices}"));
    let (_, room) = admin.call(Method::POST, "/api/rooms", Some(json!({"name": "Salon"}))).await;
    let room = room["id"].as_i64().unwrap();

    admin
        .call(
            Method::POST,
            "/api/users",
            Some(json!({"username": "camille", "password": "motdepasse1", "role": "user", "grants": [{"scope": "device", "ref": mine.0.to_string(), "permission": "read"}]})),
        )
        .await;
    let user = Client { token: token(&http, &base, "/api/auth/login", "camille").await, base: base.clone(), http: http.clone() };

    // Not drawn yet.
    let (s, v) = user.call(Method::GET, "/api/home/plan", None).await;
    assert_eq!((s, v), (StatusCode::OK, json!({"plan": null, "unreadable": false, "revision": 0, "can_edit": false})));
    let anonymous = http.get(format!("{base}/api/home/plan")).send().await.unwrap();
    assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

    // Only an administrator draws it; a wrong one is refused.
    let mut drawn = plan(room, &[mine.0, other.0]);
    // A car and a lamp that show a device each.
    drawn["site"]["items"] = json!([{"id": "i1", "kind": "car", "x": 2, "y": 2, "device_id": other.0}]);
    drawn["buildings"][0]["levels"][0]["items"] = json!([{"id": "i2", "kind": "piece-3", "x": 2, "y": 2, "device_id": mine.0}]);
    let drawn = drawn;
    let (s, _) = user.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": 0}))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let mut wrong = drawn.clone();
    wrong["site"]["w"] = json!(-4);
    let (s, _) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": wrong, "revision": 0}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, v) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": 0}))).await;
    assert_eq!((s, v["can_edit"].clone()), (StatusCode::OK, json!(true)), "{v}");
    let first = v["revision"].as_i64().unwrap();
    assert_eq!(placed(&v), [mine.0, other.0]);

    // The user sees the home, with their device only.
    let (_, v) = user.call(Method::GET, "/api/home/plan", None).await;
    assert_eq!(v["plan"]["buildings"][0]["name"], "Maison");
    assert_eq!(placed(&v), [mine.0], "{v}");
    assert_eq!(linked(&v), [None, Some(mine.0)], "{v}");

    // Over an older plan: refused, the one kept stays.
    let (s, _) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": plan(room, &[]), "revision": 0}))).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, v) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": first}))).await;
    assert_eq!((s, v["revision"].clone()), (StatusCode::OK, json!(first + 1)));

    // A room and a device that are gone leave the plan.
    let (s, _) = admin.call(Method::DELETE, &format!("/api/rooms/{room}"), None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    breezone_server::db::drop_placed_devices(&db, &[other.0]).await.unwrap();
    let (_, v) = admin.call(Method::GET, "/api/home/plan", None).await;
    let kept = &v["plan"]["buildings"][0]["levels"][0]["rooms"][0];
    assert_eq!((kept["name"].clone(), kept.get("room_id")), (json!("Salon"), None), "{v}");
    assert_eq!(placed(&v), [mine.0]);
    assert_eq!(linked(&v), [None, Some(mine.0)], "the furniture stays: {v}");
    assert_eq!(v["revision"], first + 3);

    // So do the devices of an installation that is gone.
    let (s, _) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": plan(room, &[mine.0, other.0]), "revision": first + 3}))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = admin.call(Method::DELETE, &format!("/api/installations/{}", other.1), None).await;
    assert!(s.is_success());
    let (_, v) = admin.call(Method::GET, "/api/home/plan", None).await;
    assert_eq!(placed(&v), [mine.0]);

    // The configuration file carries it.
    let (_, file) = admin.call(Method::GET, "/api/system/config", None).await;
    assert_eq!(file["tables"]["home_plan"].as_array().map(Vec::len), Some(1), "{}", file["tables"]["home_plan"]);

    // The plan of a newer version is not taken for none, nor replaced.
    let (_, revision) = breezone_server::db::home_plan(&db).await.unwrap().unwrap();
    assert!(breezone_server::db::set_home_plan(&db, r#"{"version": 99}"#, revision).await.unwrap());
    let (_, v) = admin.call(Method::GET, "/api/home/plan", None).await;
    assert_eq!((v["plan"].clone(), v["unreadable"].clone()), (Value::Null, json!(true)));
    let (s, _) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": v["revision"]}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    let (s, _) = user.call(Method::DELETE, "/api/home/plan", None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = admin.call(Method::DELETE, "/api/home/plan", None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (_, v) = admin.call(Method::GET, "/api/home/plan", None).await;
    assert_eq!(v["plan"], Value::Null);

    // A page still open on the plan deleted does not replace the one drawn since.
    let (s, _) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": 0}))).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": 1}))).await;
    assert_eq!(s, StatusCode::CONFLICT);
}

#[tokio::test]
async fn a_proposed_plan_waits_for_an_administrator() {
    let dir = breezone_server::scratch::dir().join(format!("breezone-home-proposal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = support::config(&dir);
    cfg.scan_port = 9;
    let state = breezone_server::init_state(cfg).await.unwrap();
    let db = state.db.clone();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };
    let ws = serve(mock::router(Arc::new(Mutex::new(mock::preset("maison"))) as MockState)).await;
    admin.call(Method::POST, "/api/installations", Some(json!({"name": "Maison", "host": "127.0.0.1", "port": ws}))).await;
    let (_, devices) = admin.call(Method::GET, "/api/devices", None).await;
    let device = devices[0]["id"].as_i64().unwrap_or_else(|| panic!("{devices}"));
    let (_, room) = admin.call(Method::POST, "/api/rooms", Some(json!({"name": "Salon"}))).await;
    let room = room["id"].as_i64().unwrap();
    admin
        .call(Method::POST, "/api/users", Some(json!({"username": "camille", "password": "motdepasse1", "role": "user", "grants": [{"scope": "all", "permission": "control"}]})))
        .await;
    let user = Client { token: token(&http, &base, "/api/auth/login", "camille").await, base: base.clone(), http: http.clone() };
    const PATH: &str = "/api/home/plan/proposal";
    let send = |plan: Value, notes: Value| json!({"plan": plan, "notes": notes, "from": " Claude "});
    let waiting = async || admin.call(Method::GET, PATH, None).await.1["proposal"].clone();

    // Among the administrators only, whatever a user is given.
    let drawn = plan(room, &[device]);
    let (s, _) = user.call(Method::POST, PATH, Some(send(drawn.clone(), json!([])))).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert_eq!(waiting().await, Value::Null);

    // An id that is made up is told; nothing is kept.
    for (plan, notes, why) in [
        (plan(room, &[device, 9999]), json!([]), "device_id [9999]"),
        (
            {
                let mut p = plan(room, &[]);
                p["site"]["items"] = json!([{"id": "i1", "kind": "car", "x": 2, "y": 2, "device_id": 9998}]);
                p
            },
            json!([]),
            "device_id [9998]",
        ),
        (plan(9999, &[]), json!([]), "room_id [9999]"),
        (plan(room, &[]), json!([{"text": "?", "device_id": device}]), "not placed"),
        (plan(room, &[]), json!([{"text": "?", "room": "nope"}]), "unknown room"),
        (plan(room, &[]), json!([{"text": " "}]), "empty"),
    ] {
        let (s, v) = admin.call(Method::POST, PATH, Some(send(plan, notes))).await;
        assert!(s == StatusCode::BAD_REQUEST && v.to_string().contains(why), "{why}: {v}");
    }
    assert_eq!(waiting().await, Value::Null);

    let (s, v) = admin.call(Method::POST, PATH, Some(send(drawn.clone(), json!([{"text": "Hauteur supposée", "device_id": device}])))).await;
    assert_eq!((s, v["warnings"].clone()), (StatusCode::CREATED, json!([])), "{v}");
    let first = v["id"].as_i64().unwrap();
    let p = waiting().await;
    assert_eq!((p["id"].clone(), p["from"].clone(), p["outdated"].clone()), (json!(first), json!("Claude"), json!(false)), "{p}");
    assert_eq!(p["notes"], json!([{"text": "Hauteur supposée", "device_id": device}]));
    let (s, v) = user.call(Method::GET, PATH, None).await;
    assert_eq!((s, v.get("proposal")), (StatusCode::FORBIDDEN, None));
    let (_, v) = user.call(Method::GET, "/api/home/plan", None).await;
    assert_eq!(v["plan"], Value::Null, "nothing is shown before it is accepted");

    // The next one replaces it: an answer to the first does not reach it.
    let (_, v) = admin.call(Method::POST, PATH, Some(send(drawn.clone(), json!([])))).await;
    let second = v["id"].as_i64().unwrap();
    assert_eq!(admin.call(Method::DELETE, &format!("{PATH}/{first}"), None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(user.call(Method::DELETE, &format!("{PATH}/{second}"), None).await.0, StatusCode::FORBIDDEN);

    // Accepted: it is the plan, and waits no more. One saved by itself leaves the proposal there.
    let (s, _) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": 0}))).await;
    assert_eq!((s, waiting().await["outdated"].clone()), (StatusCode::OK, json!(true)));
    let (s, _) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": 0, "proposal": second}))).await;
    assert_eq!((s, waiting().await["id"].clone()), (StatusCode::CONFLICT, json!(second)), "refused: it still waits");
    let (_, v) = admin.call(Method::GET, "/api/home/plan", None).await;
    let (s, v) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": v["revision"], "proposal": second}))).await;
    assert_eq!((s, placed(&v), waiting().await), (StatusCode::OK, vec![device], Value::Null));

    // What is deleted leaves the proposal too, which stays up to date with the plan.
    let (_, v) = admin.call(Method::POST, PATH, Some(send(drawn, json!([])))).await;
    admin.call(Method::DELETE, &format!("/api/rooms/{room}"), None).await;
    breezone_server::db::drop_placed_devices(&db, &[device]).await.unwrap();
    let p = waiting().await;
    assert_eq!((p["plan"]["devices"].clone(), p["outdated"].clone()), (json!([]), json!(false)));
    assert!(p["plan"]["buildings"][0]["levels"][0]["rooms"][0].get("room_id").is_none(), "{p}");
    let (s, _) = admin.call(Method::DELETE, &format!("{PATH}/{}", v["id"]), None).await;
    assert_eq!((s, waiting().await), (StatusCode::NO_CONTENT, Value::Null));
}

/// A binary glTF file with this description.
fn glb(described: &str) -> Vec<u8> {
    let mut text = described.as_bytes().to_vec();
    while text.len() % 4 != 0 {
        text.push(b' ');
    }
    let mut file = b"glTF".to_vec();
    file.extend(2u32.to_le_bytes());
    file.extend((20 + text.len() as u32).to_le_bytes());
    file.extend((text.len() as u32).to_le_bytes());
    file.extend(b"JSON");
    file.extend(text);
    file
}

#[tokio::test]
async fn the_models_of_the_floors_are_sent_by_the_administrators_and_go_once_unused() {
    let dir = breezone_server::scratch::dir().join(format!("breezone-home-models-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = breezone_server::init_state(support::config(&dir)).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };
    admin.call(Method::POST, "/api/users", Some(json!({"username": "camille", "password": "motdepasse1", "role": "user", "grants": []}))).await;
    let user = Client { token: token(&http, &base, "/api/auth/login", "camille").await, base: base.clone(), http: http.clone() };
    let send = async |who: &Client, file: Vec<u8>| {
        let r = http.post(format!("{base}/api/home/models")).bearer_auth(&who.token).body(file).send().await.unwrap();
        (r.status(), r.json::<Value>().await.unwrap_or(Value::Null))
    };

    // Only an administrator sends one, and only one that holds everything it shows.
    let model = glb(r#"{"asset": {"version": "2.0"}}"#);
    assert_eq!(send(&user, model.clone()).await.0, StatusCode::FORBIDDEN);
    let mut cut = model.clone();
    cut.pop();
    for wrong in [b"PK\x03\x04 a zip file, not a model".to_vec(), vec![], cut, glb("{"), glb(r#"{"images": [{"uri": "https://example.com/spy.png"}]}"#)] {
        assert_eq!(send(&admin, wrong).await.0, StatusCode::BAD_REQUEST);
    }
    let folder = dir.join("home-models");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "nothing is left of what is refused");
    let (s, v) = send(&admin, model.clone()).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let first = v["id"].as_str().unwrap().to_string();
    assert_eq!(send(&admin, model.clone()).await.1["id"], json!(first), "the same file is kept once");
    let second = send(&admin, glb(r#"{"asset": {"version": "2.0"}, "scene": 0}"#)).await.1["id"].as_str().unwrap().to_string();

    // Whoever reads the plan reads it, signed in.
    let path = format!("{base}/api/home/models/{first}");
    let r = http.get(&path).bearer_auth(&user.token).send().await.unwrap();
    assert_eq!((r.status(), r.headers()["content-type"].to_str().unwrap()), (StatusCode::OK, "model/gltf-binary"));
    assert_eq!(r.bytes().await.unwrap(), model);
    assert_eq!(http.get(&path).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);
    for other in ["0".repeat(64), "..%2Fbreezone.db".into(), first.to_uppercase()] {
        let r = http.get(format!("{base}/api/home/models/{other}")).bearer_auth(&admin.token).send().await.unwrap();
        assert_eq!(r.status(), StatusCode::NOT_FOUND, "{other}");
    }

    // One no floor shows goes a day later, not before.
    let age = |id: &str| {
        let f = std::fs::File::options().write(true).open(folder.join(format!("{id}.glb"))).unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 24 * 3600)).unwrap();
    };
    let there = |id: &str| folder.join(format!("{id}.glb")).exists();
    let mut drawn = plan(1, &[]);
    drawn["buildings"][0]["levels"][0]["rooms"][0].as_object_mut().unwrap().remove("room_id");
    drawn["buildings"][0]["levels"][0]["model"] = json!(first);
    age(&first);
    age(&second);
    let (s, v) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": 0}))).await;
    assert_eq!((s, v["plan"]["buildings"][0]["levels"][0]["model"].clone()), (StatusCode::OK, json!(first)), "{v}");
    assert!(there(&first) && !there(&second));
    drawn["buildings"][0]["levels"][0].as_object_mut().unwrap().remove("model");
    let first_revision = v["revision"].as_i64().unwrap();
    for (revision, left) in [(first_revision, true), (first_revision + 1, false)] {
        let (s, _) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": revision}))).await;
        assert_eq!((s, there(&first)), (StatusCode::OK, left));
        if left {
            age(&first);
        }
    }
}

#[tokio::test]
async fn the_images_the_rooms_are_traced_over_stay_among_the_administrators() {
    let dir = breezone_server::scratch::dir().join(format!("breezone-home-images-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = breezone_server::init_state(support::config(&dir)).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };
    admin.call(Method::POST, "/api/users", Some(json!({"username": "camille", "password": "motdepasse1", "role": "user", "grants": []}))).await;
    let user = Client { token: token(&http, &base, "/api/auth/login", "camille").await, base: base.clone(), http: http.clone() };
    let send = async |who: &Client, file: Vec<u8>| {
        let r = http.post(format!("{base}/api/home/images")).bearer_auth(&who.token).body(file).send().await.unwrap();
        (r.status(), r.json::<Value>().await.unwrap_or(Value::Null))
    };

    let image = b"\xff\xd8\xff\xe0 a plan".to_vec();
    assert_eq!(send(&user, image.clone()).await.0, StatusCode::FORBIDDEN);
    for wrong in [b"<svg onload=\"alert(1)\"/>".to_vec(), vec![], b"\x89PNG\r\n".to_vec()] {
        assert_eq!(send(&admin, wrong).await.0, StatusCode::BAD_REQUEST);
    }
    assert_eq!(send(&admin, vec![0xff; 15 * 1024 * 1024 + 1]).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(std::fs::read_dir(dir.join("home-images")).unwrap().count(), 0, "nothing is left of what is refused");
    let (s, v) = send(&admin, image.clone()).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let id = v["id"].as_str().unwrap().to_string();

    let path = format!("{base}/api/home/images/{id}");
    let r = http.get(&path).bearer_auth(&admin.token).send().await.unwrap();
    assert_eq!((r.status(), r.headers()["content-type"].to_str().unwrap()), (StatusCode::OK, "image/jpeg"));
    assert_eq!(r.bytes().await.unwrap(), image);
    assert_eq!(http.get(&path).bearer_auth(&user.token).send().await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(http.get(&path).send().await.unwrap().status(), StatusCode::UNAUTHORIZED);

    // One a floor is traced over stays, however old; one it no longer is goes a day later.
    let file = dir.join("home-images").join(format!("{id}.jpg"));
    let age = || {
        let f = std::fs::File::options().write(true).open(&file).unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 24 * 3600)).unwrap();
    };
    let mut drawn = plan(1, &[]);
    drawn["buildings"][0]["levels"][0]["rooms"][0].as_object_mut().unwrap().remove("room_id");
    drawn["buildings"][0]["levels"][0]["image"] = json!({"id": id, "x": 3, "y": 2.5, "w": 8.0, "d": 6, "rot": 1.5});
    let mut revision = json!(0);
    for (turn, left) in [(0, true), (1, true), (2, false)] {
        age();
        if turn == 1 {
            drawn["buildings"][0]["levels"][0].as_object_mut().unwrap().remove("image");
        }
        let (s, v) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": revision}))).await;
        assert_eq!((s, file.exists()), (StatusCode::OK, left), "{v}");
        assert_eq!(v["plan"]["buildings"][0]["levels"][0]["image"]["w"], if turn == 0 { json!(8.0) } else { Value::Null });
        revision = v["revision"].clone();
    }
}

#[tokio::test]
async fn the_home_in_one_file_is_kept_with_the_plan() {
    let dir = breezone_server::scratch::dir().join(format!("breezone-home-scene-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = breezone_server::init_state(support::config(&dir)).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = Client { token: token(&http, &base, "/api/setup", "admin").await, base: base.clone(), http: http.clone() };
    admin.call(Method::POST, "/api/users", Some(json!({"username": "camille", "password": "motdepasse1", "role": "user", "grants": []}))).await;
    let user = Client { token: token(&http, &base, "/api/auth/login", "camille").await, base: base.clone(), http: http.clone() };
    let send = async |scene: u32| {
        let file = glb(&json!({"asset": {"version": "2.0"}, "scene": scene}).to_string());
        let r = http.post(format!("{base}/api/home/models")).bearer_auth(&admin.token).body(file).send().await.unwrap();
        r.json::<Value>().await.unwrap()["id"].as_str().unwrap().to_string()
    };
    const PATH: &str = "/api/home/scene";
    let first = send(1).await;

    // It goes with a plan, and is a file sent by an administrator.
    assert_eq!(admin.call(Method::PUT, PATH, Some(json!({"model": first, "key": "1-a"}))).await.0, StatusCode::NOT_FOUND);
    let mut drawn = plan(1, &[]);
    drawn["buildings"][0]["levels"][0]["rooms"][0].as_object_mut().unwrap().remove("room_id");
    let (_, v) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": 0}))).await;
    assert_eq!(v.get("scene"), None, "{v}");
    assert_eq!(user.call(Method::PUT, PATH, Some(json!({"model": first, "key": "1-a"}))).await.0, StatusCode::FORBIDDEN);
    assert_eq!(admin.call(Method::PUT, PATH, Some(json!({"model": "0".repeat(64), "key": "1-a"}))).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(admin.call(Method::PUT, PATH, Some(json!({"model": first, "key": "1-a"}))).await.0, StatusCode::NO_CONTENT);
    let (_, v) = user.call(Method::GET, "/api/home/plan", None).await;
    assert_eq!(v["scene"], json!({"model": first, "key": "1-a"}), "{v}");

    // It outlives a change of the plan, until the next one takes its place.
    let old = |id: &str| {
        let f = std::fs::File::options().write(true).open(dir.join("home-models").join(format!("{id}.glb"))).unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 24 * 3600)).unwrap();
    };
    old(&first);
    let (_, v) = admin.call(Method::PUT, "/api/home/plan", Some(json!({"plan": drawn, "revision": v["revision"]}))).await;
    assert_eq!(v["scene"]["model"], json!(first), "{v}");
    let second = send(2).await;
    assert_eq!(admin.call(Method::PUT, PATH, Some(json!({"model": second, "key": "1-b"}))).await.0, StatusCode::NO_CONTENT);
    assert_eq!(admin.call(Method::GET, "/api/home/plan", None).await.1["scene"]["key"], json!("1-b"));
    assert!(!dir.join("home-models").join(format!("{first}.glb")).exists());

    // Not in the configuration file: its model is not there either.
    let (_, file) = admin.call(Method::GET, "/api/system/config", None).await;
    assert_eq!(file["tables"]["home_plan"][0].get("scene"), None);
}
