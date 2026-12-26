//! Comfort profiles through the API: applied now, by a scene and by an automation, and the plan.

mod support;

use breezone_server::automations::{self, Engine};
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

#[tokio::test]
async fn profiles_set_the_zones_and_the_automations_plan_them() {
    let maison: MockState = Arc::new(Mutex::new(mock::preset("maison")));
    let ws = serve(mock::router(Arc::clone(&maison))).await;
    let dir = breezone_server::scratch::dir().join(format!("breezone-comfort-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = breezone_server::init_state(support::config(&dir)).await.unwrap();
    let port = serve(breezone_server::app(state.clone())).await;
    let base = format!("http://127.0.0.1:{port}");
    let http = reqwest::Client::new();
    let v: Value = http.post(format!("{base}/api/setup")).json(&json!({"username":"admin","password":"motdepasse1"})).send().await.unwrap().json().await.unwrap();
    let admin = v["access_token"].as_str().unwrap().to_string();
    let call_as = |token: &str, m: Method, path: &str, body: Option<Value>| {
        let mut r = http.request(m, format!("{base}{path}")).bearer_auth(token).header("Accept-Language", "fr");
        if let Some(b) = body {
            r = r.json(&b);
        }
        async move {
            let resp = r.send().await.unwrap();
            let s = resp.status();
            (s, serde_json::from_str::<Value>(&resp.text().await.unwrap()).unwrap_or(Value::Null))
        }
    };
    let call = |m: Method, path: &str, body: Option<Value>| call_as(&admin, m, path, body);
    let (_, inst) = call(Method::POST, "/api/installations", Some(json!({"name":"Maison","host":"127.0.0.1","port":ws}))).await;
    let inst = inst["id"].as_i64().unwrap();
    for (zone, on) in [(1, true), (2, false), (3, true)] {
        call(Method::PATCH, &format!("/api/installations/{inst}/zones/1/{zone}"), Some(json!({"on": on, "mode": "heating"}))).await;
    }
    let zone = |id: i64| {
        let z = maison.lock().unwrap().iter().find(|x| x.zone_id == id).unwrap().clone();
        (z.is_on(), z.setpoint.unwrap())
    };

    let (s, eco) = call(Method::POST, "/api/comfort/profiles", Some(json!({"name": "Éco", "color": "#0d9488", "heat": 17, "cool": 27, "heater": "eco"}))).await;
    assert_eq!(s, StatusCode::CREATED, "{eco}");
    let (_, away) = call(Method::POST, "/api/comfort/profiles", Some(json!({"name": "Absent", "heat": "off", "cool": "off", "heater": "frost"}))).await;
    assert_eq!((&away["heat"], &eco["heat"], &eco["automations"]), (&json!("off"), &json!(17.0), &json!([])));
    let (s, _) = call(Method::POST, "/api/comfort/profiles", Some(json!({"name": "Vide"}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (eco, away) = (eco["id"].as_i64().unwrap(), away["id"].as_i64().unwrap());

    // Applied now: what is off stays off.
    let (s, done) = call(Method::POST, "/api/comfort/apply", Some(json!({"profile_id": eco}))).await;
    assert_eq!(s, StatusCode::OK, "{done}");
    assert!(done["results"].as_array().unwrap().iter().all(|r| r["ok"] == true), "{done}");
    assert_eq!((zone(1), zone(3)), ((true, 17.0), (true, 17.0)));
    assert!(!zone(2).0);

    // A scene switches the home off; the next profile switches on again what the scene switched off.
    let (s, scene) = call(Method::POST, "/api/routines", Some(json!({"name": "Je pars", "actions": [{"comfort": {"profile_id": away}}]}))).await;
    assert!(s.is_success(), "{scene}");
    let (_, run) = call(Method::POST, &format!("/api/routines/{}/run", scene["id"]), None).await;
    assert!(!zone(1).0 && !zone(3).0, "{run}");

    // The automations: Éco every day at 00:00 if someone is home, planned at any hour.
    let (s, rule) = call(
        Method::POST,
        "/api/automations",
        Some(json!({"name": "Éco", "triggers": [{"kind": "time", "time": "00:00"}], "conditions": [{"kind": "presence", "home": true}],
            "actions": [{"kind": "comfort", "profile_id": eco}]})),
    )
    .await;
    assert_eq!(s, StatusCode::CREATED, "{rule}");
    assert_eq!(rule["summary"]["actions"], json!(["toute la maison : profil « Éco »"]));
    let (_, plan) = call(Method::GET, "/api/comfort/plan", None).await;
    assert_eq!(plan["week"], json!([{"days": [1, 2, 3, 4, 5, 6, 7], "segments": [{"start": 0, "end": 1440, "effect": {"mode": "comfort", "profile_id": eco}}]}]));
    assert_eq!((&plan["automations"][0]["name"], &plan["automations"][0]["placed"]), (&json!("Éco"), &json!(true)));
    let (_, devices) = call(Method::GET, "/api/devices", None).await;
    let device = |zone: i64| devices.as_array().unwrap().iter().find(|d| d["reference"]["zone_id"] == zone).unwrap()["id"].clone();
    let (_, one) = call(Method::GET, &format!("/api/devices/{}/comfort", device(1)), None).await;
    assert_eq!((one["days"].as_array().unwrap().len(), &one["automations"][0]["name"]), (3, &json!("Éco")), "{one}");
    assert_eq!(one["days"][0]["segments"][0]["effect"], json!({"mode": "comfort", "profile_id": eco}));

    // Back home: the profile planned at this hour, by an automation.
    let (_, back) = call(
        Method::POST,
        "/api/automations",
        Some(json!({"name": "Retour", "triggers": [{"kind": "state", "device_id": device(5), "field": "on", "value": true}], "actions": [{"kind": "comfort"}]})),
    )
    .await;
    assert_eq!(back["summary"]["actions"], json!(["toute la maison : profil prévu à cette heure"]), "{back}");
    let (_, run) = call(Method::POST, &format!("/api/automations/{}/run", back["id"]), None).await;
    assert_eq!(run["results"][0]["ok"], true, "{run}");
    assert_eq!((zone(1), zone(3)), ((true, 17.0), (true, 17.0)));
    assert!(!zone(2).0, "off by hand");

    // Deleting a profile: named by what used it until then.
    let (_, list) = call(Method::GET, "/api/comfort/profiles", None).await;
    assert_eq!((&list[0]["automations"][0]["name"], &list[1]["scenes"][0]["name"]), (&json!("Éco"), &json!("Je pars")));
    let (s, _) = call(Method::DELETE, &format!("/api/comfort/profiles/{away}"), None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);

    // Another account: nothing of a home it was not given.
    let (s, _) = call(Method::POST, "/api/users", Some(json!({"username": "lea", "password": "motdepasse2", "role": "user"}))).await;
    assert!(s.is_success());
    let v: Value = http.post(format!("{base}/api/auth/login")).json(&json!({"username":"lea","password":"motdepasse2"})).send().await.unwrap().json().await.unwrap();
    let lea = v["access_token"].as_str().unwrap().to_string();
    let (_, plan) = call_as(&lea, Method::GET, "/api/comfort/plan", None).await;
    assert_eq!(plan, json!({"week": [], "automations": []}));
    let (_, list) = call_as(&lea, Method::GET, "/api/comfort/profiles", None).await;
    assert!(list.as_array().unwrap().iter().all(|p| p["automations"] == json!([]) && p["scenes"] == json!([])), "{list}");
    for (m, path, body) in [
        (Method::GET, format!("/api/devices/{}/comfort", device(1)), None),
        (Method::POST, "/api/comfort/apply".to_string(), Some(json!({"profile_id": eco}))),
        (Method::DELETE, format!("/api/comfort/profiles/{eco}"), None),
    ] {
        let (s, _) = call_as(&lea, m, &path, body).await;
        assert!(s == StatusCode::FORBIDDEN || s == StatusCode::NOT_FOUND, "{path}: {s}");
    }
    // The engine reads these rules without a hitch.
    automations::tick(&state, &mut Engine::new(breezone_server::db::now())).await;
}
