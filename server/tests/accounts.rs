//! Linked accounts against fake services: RTE (Tempo), Conso API (Linky), Netatmo, OpenWeather, through the
//! modules shipped with Breezone (their requests sent to the fakes).
#![cfg(feature = "wasm")]

mod support;

use axum::extract::{Form, Query};
use axum::http::{HeaderMap, StatusCode as Code};
use axum::routing::{get, post};
use axum::{Json, Router};
use reqwest::StatusCode;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

/// The tests of this file run one at a time: the modules reach the database of the last server
/// started (one per process), where the accounts of the other test are not.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn serve(router: Router) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    port
}

struct Client {
    base: String,
    http: reqwest::Client,
    token: Option<String>,
}

impl Client {
    async fn call(&self, method: reqwest::Method, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let mut req = self.http.request(method, format!("{}{}", self.base, path));
        if let Some(t) = &self.token {
            req = req.bearer_auth(t);
        }
        if let Some(b) = body {
            req = req.json(&b);
        }
        let resp = req.send().await.unwrap();
        let status = resp.status();
        (status, serde_json::from_str(&resp.text().await.unwrap()).unwrap_or(Value::Null))
    }
}

fn bearer(h: &HeaderMap) -> String {
    h.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string()
}

/// RTE: a token for `breezone:secret`, then the colours of the days asked (blue, but red on the
/// first day asked).
fn rte() -> Router {
    Router::new()
        .route(
            "/token/oauth/",
            post(|h: HeaderMap| async move {
                // base64("breezone:secret")
                if bearer(&h) == "Basic YnJlZXpvbmU6c2VjcmV0" {
                    (Code::OK, Json(json!({"access_token": "rte-token", "expires_in": 7200})))
                } else {
                    (Code::UNAUTHORIZED, Json(json!({"error": "invalid_client", "error_description": "client inconnu"})))
                }
            }),
        )
        .route(
            "/open_api/tempo_like_supply_contract/v1/tempo_like_calendars",
            get(|h: HeaderMap, Query(q): Query<HashMap<String, String>>| async move {
                assert_eq!(bearer(&h), "Bearer rte-token");
                let from = chrono::NaiveDate::parse_from_str(&q["start_date"][..10], "%Y-%m-%d").unwrap();
                let until = chrono::NaiveDate::parse_from_str(&q["end_date"][..10], "%Y-%m-%d").unwrap();
                let values: Vec<Value> = from
                    .iter_days()
                    .take_while(|d| *d < until)
                    .map(|d| json!({"start_date": format!("{d}T00:00:00+01:00"), "value": if d == from { "RED" } else { "BLUE" }}))
                    .collect();
                Json(json!({"tempo_like_calendars": {"values": values}}))
            }),
        )
}

/// Conso API (« Mesure synchrone V2 »): 10 kWh a day, and a flat 500 W over the half hours of the
/// last week.
/// OpenWeather's free API: the weather now for the key `owm-key` only.
fn openweathermap() -> Router {
    Router::new().route(
        "/data/2.5/weather",
        get(|Query(q): Query<HashMap<String, String>>| async move {
            if q.get("appid").map(String::as_str) == Some("owm-key") {
                (Code::OK, Json(json!({"dt": 0, "timezone": 3600, "main": {"temp": 12.0}, "weather": [{"id": 800}]})))
            } else {
                (Code::UNAUTHORIZED, Json(json!({"cod": 401, "message": "Invalid API key"})))
            }
        }),
    )
}

fn conso() -> Router {
    let readings = |kind: &'static str| {
        move |h: HeaderMap, Query(q): Query<HashMap<String, String>>| async move {
            if bearer(&h) != "Bearer linky-token" {
                return (Code::UNAUTHORIZED, Json(json!({"message": "jeton invalide"})));
            }
            assert_eq!(q["pointId"], "12345678901234");
            let from = chrono::NaiveDate::parse_from_str(&q["dateDebut"], "%Y-%m-%d").unwrap();
            let until = chrono::NaiveDate::parse_from_str(&q["dateFin"], "%Y-%m-%d").unwrap();
            let (unite, points): (&str, Vec<Value>) = match kind {
                "daily" => ("Wh", from.iter_days().take_while(|d| *d < until).map(|d| json!({"v": "10000", "d": d.to_string()})).collect()),
                _ => (
                    "W",
                    from.iter_days()
                        .take_while(|d| *d < until)
                        .flat_map(|d| {
                            (1..=48).map(move |i| {
                                json!({"v": "500", "d": (d.and_hms_opt(0, 0, 0).unwrap() + chrono::Duration::minutes(30 * i)).format("%Y-%m-%d %H:%M:%S").to_string(), "p": "PT30M"})
                            })
                        })
                        .collect(),
                ),
            };
            (Code::OK, Json(json!({"idPrm": q["pointId"], "grandeur": [{"grandeurMetier": "CONS", "unite": unite, "points": points, "calendrier": []}], "contexte": []})))
        }
    };
    Router::new()
        .route("/api/consommation_quotidienne", get(readings("daily")))
        .route("/api/courbe_de_charge_consommation", get(readings("curve")))
        .route("/api/production_quotidienne", get(|| async { (Code::NOT_FOUND, Json(json!({"message": "pas de production"}))) }))
}

/// Netatmo: each refresh token works once and is replaced by the next one (each access lasts 30 s,
/// renewed at each use); a home with its
/// gateway, a shutter and a line of an Ecometer; the changes asked are kept in `set`.
fn netatmo(used: Arc<Mutex<Vec<String>>>, set: Arc<Mutex<Vec<Value>>>) -> Router {
    Router::new()
        .route(
            "/oauth2/token",
            post(move |Form(f): Form<HashMap<String, String>>| {
                let used = Arc::clone(&used);
                async move {
                    let mut used = used.lock().unwrap();
                    let token = f.get("refresh_token").cloned().unwrap_or_default();
                    if f.get("client_secret").map(String::as_str) != Some("nsecret") || !token.starts_with("refresh-") || used.contains(&token) {
                        return (Code::BAD_REQUEST, Json(json!({"error": "invalid_grant"})));
                    }
                    used.push(token);
                    let next = format!("refresh-{}", used.len() + 1);
                    // About to end at once: Breezone renews it at each use.
                    (Code::OK, Json(json!({"access_token": "net-access", "refresh_token": next, "expires_in": 30})))
                }
            }),
        )
        .route(
            "/api/homesdata",
            get(|h: HeaderMap| async move {
                assert_eq!(bearer(&h), "Bearer net-access");
                Json(json!({"body": {"homes": [{"id": "h1", "name": "Maison", "rooms": [{}, {}, {}], "modules": [
                    {"id": "g1", "type": "NLG", "name": "Passerelle"},
                    {"id": "v1", "type": "NLV", "name": "Volet bureau", "bridge": "g1"},
                    {"id": "e1", "type": "NLE", "name": "Chauffage", "bridge": "g1"},
                    {"id": "e2", "type": "NLE", "name": "Institut", "bridge": "g1"}
                ]}]}}))
            }),
        )
        .route(
            "/api/homestatus",
            get(|Query(q): Query<HashMap<String, String>>| async move {
                assert_eq!(q["home_id"], "h1");
                Json(json!({"body": {"home": {"id": "h1", "modules": [
                    {"id": "g1", "type": "NLG"},
                    {"id": "v1", "type": "NLV", "current_position": 30, "target_position": 30, "reachable": true},
                    {"id": "e1", "type": "NLE", "power": 812, "reachable": true},
                    {"id": "e2", "type": "NLE"}
                ]}}}))
            }),
        )
        .route(
            // A line of the Ecometer without a power in its status: 300 Wh in the last whole half hour.
            "/api/getmeasure",
            post(|h: HeaderMap, Form(f): Form<HashMap<String, String>>| async move {
                assert_eq!(bearer(&h), "Bearer net-access");
                assert_eq!((f["device_id"].as_str(), f["module_id"].as_str(), f["scale"].as_str()), ("g1", "e2", "30min"));
                assert!(f["type"].starts_with("sum_energy_elec"));
                let end: i64 = f["date_end"].parse().unwrap();
                let start = end - end % 1800 - 3600;
                Json(json!({"body": [{"beg_time": start + 900, "step_time": 1800, "value": [[null, null, 100, null], [null, null, 200, 100]]}]}))
            }),
        )
        .route(
            "/api/setstate",
            post(move |Json(body): Json<Value>| {
                let set = Arc::clone(&set);
                async move {
                    set.lock().unwrap().push(body);
                    Json(json!({"status": "ok"}))
                }
            }),
        )
}

#[tokio::test]
async fn accounts_are_linked_used_and_removed() {
    let _serial = SERIAL.lock().await;
    let used = Arc::new(Mutex::new(vec![]));
    let set = Arc::new(Mutex::new(vec![]));
    let dir = breezone_server::scratch::dir().join(format!("breezone-accounts-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = support::config(&dir);
    let redirect = breezone_server::modules::wasm::redirect_for_tests;
    redirect("digital.iservices.rte-france.com", &format!("127.0.0.1:{}", serve(rte()).await));
    redirect("api.openweathermap.org", &format!("127.0.0.1:{}", serve(openweathermap()).await));
    redirect("conso.boris.sh", &format!("127.0.0.1:{}", serve(conso()).await));
    redirect("api.netatmo.com", &format!("127.0.0.1:{}", serve(netatmo(Arc::clone(&used), Arc::clone(&set))).await));
    let state_tz = cfg.timezone;
    let state = breezone_server::init_state(cfg).await.unwrap();
    let port = serve(breezone_server::app(state)).await;
    let mut c = Client { base: format!("http://127.0.0.1:{port}"), http: reqwest::Client::new(), token: None };
    let (_, v) = c.call(reqwest::Method::POST, "/api/setup", Some(json!({"username":"admin","password":"motdepasse1"}))).await;
    c.token = Some(v["access_token"].as_str().unwrap().into());

    // Every kind is listed, none connected; the weather, a service without credentials, is on.
    let (s, list) = c.call(reqwest::Method::GET, "/api/accounts", None).await;
    assert_eq!(s, StatusCode::OK, "{list}");
    let kinds: Vec<&str> = list.as_array().unwrap().iter().map(|a| a["kind"].as_str().unwrap()).collect();
    assert_eq!(
        kinds,
        [
            "airzone",
            "alexa",
            "anker_cloud",
            "ariston",
            "cozytouch",
            "blink",
            "daikin_onecta",
            "deezer",
            "deltadore",
            "discord",
            "dreame",
            "dyson_cloud",
            "easee",
            "ecoflow",
            "ecovacs",
            "electrolux",
            "enki",
            "entsoe",
            "eufy",
            "ezviz",
            "forecast_solar",
            "free_mobile",
            "frisquet",
            "gardena",
            "grdf",
            "nest",
            "growatt",
            "hon",
            "heatzy",
            "homeconnect",
            "automower",
            "hyundai_kia",
            "roomba",
            "linky",
            "melcloud",
            "melcloud_home",
            "meross_cloud",
            "miele",
            "met",
            "weather",
            "openweathermap",
            "netatmo",
            "nordpool",
            "ntfy",
            "octopus",
            "ondilo",
            "panasonic",
            "stellantis",
            "plex",
            "atmo_france",
            "pushover",
            "pvpc",
            "renault",
            "ring",
            "roborock",
            "rte",
            "sensibo",
            "spotify",
            "switchbot",
            "tado",
            "edf",
            "telegram",
            "tesla",
            "tibber",
            "vaillant",
            "vesync",
            "viessmann",
            "wallbox",
            "withings",
            "xiaomi_cloud"
        ],
        "the Airzone account, then the modules by name"
    );
    let account = |list: &Value, kind: &str| list.as_array().unwrap().iter().find(|a| a["kind"] == kind).cloned().unwrap();
    assert!([
        "airzone",
        "alexa",
        "blink",
        "daikin_onecta",
        "deltadore",
        "dyson_cloud",
        "ecovacs",
        "entsoe",
        "ezviz",
        "homeconnect",
        "linky",
        "melcloud",
        "melcloud_home",
        "meross_cloud",
        "nest",
        "netatmo",
        "openweathermap",
        "panasonic",
        "ring",
        "roborock",
        "rte",
        "sensibo",
        "switchbot",
        "tado",
        "discord",
        "free_mobile",
        "ntfy",
        "pushover",
        "tibber",
        "miele",
        "vesync",
        "atmo_france",
        "electrolux",
        "ariston",
        "automower",
        "enki",
        "grdf",
        "withings",
        "frisquet",
        "eufy",
        "hon",
        "stellantis",
        "wallbox",
        "easee",
        "growatt",
        "vaillant",
        "cozytouch",
        "viessmann",
        "tesla",
        "renault",
        "ondilo",
        "hyundai_kia",
        "gardena",
        "ecoflow",
        "roomba",
        "dreame",
        "xiaomi_cloud"
    ]
    .iter()
    .all(|k| {
        let a = account(&list, k);
        a["connected"] == false && a["state"] == "none" && a["enabled"] == true
    }));
    let weather = account(&list, "weather");
    assert_eq!((weather["connected"].clone(), weather["service"].clone(), weather["enabled"].clone()), (json!(true), json!(true), json!(true)));

    // Two services give the forecast: the one of before is the main source, the other a backup.
    let rank = |list: &Value, kind: &str| account(list, kind)["services"][0]["primary"].clone();
    assert_eq!((rank(&list, "weather"), rank(&list, "met")), (json!(true), json!(false)), "{list}");
    assert_eq!(account(&list, "met")["services"][0]["contract"], "weather.forecast@1.0");
    assert!(account(&list, "linky").get("services").is_none(), "a contract no other module gives: no choice");
    // The colours of the Tempo days: RTE's account first, the regulated tariff's relay in relief.
    assert_eq!((rank(&list, "rte"), rank(&list, "edf")), (json!(true), json!(false)), "{list}");
    assert!(account(&list, "pvpc").get("services").is_none(), "the offers of every supplier are asked: no main one");
    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/met/primary", Some(json!({"contract": "weather.forecast@1.0", "primary": true}))).await;
    assert_eq!((s, v["services"][0]["primary"].clone()), (StatusCode::OK, json!(true)), "{v}");
    let (_, list) = c.call(reqwest::Method::GET, "/api/accounts", None).await;
    assert_eq!((rank(&list, "weather"), rank(&list, "met")), (json!(false), json!(true)), "the former main source is now a backup");
    let (s, _) = c.call(reqwest::Method::PUT, "/api/accounts/met/primary", Some(json!({"contract": "weather.forecast@1.0", "primary": false}))).await;
    assert_eq!(s, StatusCode::OK);
    let (_, list) = c.call(reqwest::Method::GET, "/api/accounts", None).await;
    assert_eq!((rank(&list, "weather"), rank(&list, "met")), (json!(true), json!(false)), "the main one made a backup: the next one is the main one");
    let (s, _) = c.call(reqwest::Method::PUT, "/api/accounts/rte/primary", Some(json!({"contract": "tariff.day_color@1.0", "primary": true}))).await;
    assert_eq!(s, StatusCode::OK, "the relay gives the Tempo colours too");

    for kind in ["weather", "met"] {
        let (s, v) = c.call(reqwest::Method::PUT, &format!("/api/accounts/{kind}/enabled"), Some(json!({"enabled": false}))).await;
        assert_eq!((s, v["enabled"].clone()), (StatusCode::OK, json!(false)), "{v}");
    }
    let (_, v) = c.call(reqwest::Method::GET, "/api/weather", None).await;
    assert_eq!(v["online"], false, "every forecast switched off, the weather is not read: {v}");
    let (s, _) = c.call(reqwest::Method::DELETE, "/api/accounts/weather", None).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "a service is switched off, not removed");

    // OpenWeather: a third source of the forecast, in relief; its key checked when it is given.
    assert_eq!(rank(&list, "openweathermap"), json!(false), "{list}");
    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/openweathermap", Some(json!({"api_key": "wrong"}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert!(v.to_string().contains("deux heures") && !v.to_string().contains("wrong"), "the key is never shown: {v}");
    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/openweathermap", Some(json!({"api_key": "owm-key"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!((v["connected"].clone(), v["state"].clone()), (json!(true), json!("ok")), "{v}");
    assert!(!v.to_string().contains("owm-key"), "no secret shown: {v}");

    // RTE: wrong credentials refused and nothing kept; the right ones read the colours.
    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/rte", Some(json!({"client_id": "breezone", "client_secret": "faux"}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (_, list) = c.call(reqwest::Method::GET, "/api/accounts", None).await;
    assert_eq!(account(&list, "rte")["connected"], false);
    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/rte", Some(json!({"client_id": "breezone", "client_secret": "secret"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!((v["connected"].clone(), v["state"].clone(), v["config"]["client_id"].clone()), (json!(true), json!("ok"), json!("breezone")));
    assert!(!v.to_string().contains("\"secret\""), "no secret shown: {v}");

    // Linky: a year of days, with their cost when the half hours are known.
    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/linky", Some(json!({"token": "linky-token", "prm": "1234 5678 9012 34"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["config"]["prm"], "12345678901234");
    let (s, view) = c.call(reqwest::Method::GET, "/api/energy/linky?days=30", None).await;
    assert_eq!(s, StatusCode::OK, "{view}");
    let days = view["days"].as_array().unwrap();
    assert!(days.len() >= 29, "{view}");
    // The same days as the energy page: today included, so it starts 29 days ago, in the server's time zone.
    let first = (chrono::Utc::now().with_timezone(&state_tz) - chrono::Duration::days(29)).format("%Y-%m-%d").to_string();
    assert_eq!(days[0]["day"], json!(first), "{view}");
    assert_eq!(days.last().unwrap()["consumption"], 10.0);
    assert_eq!(days.last().unwrap()["cost"], Value::Null, "no tariff: no cost");

    // A file of the Enedis customer area: the half hours of a day of the past, its energy too.
    let mut csv = String::from("debut;kW\n");
    for i in 0..48 {
        let t = chrono::NaiveDate::from_ymd_opt(2024, 1, 15).unwrap().and_hms_opt(0, 0, 0).unwrap() + chrono::Duration::minutes(30 * i);
        let _ = writeln!(csv, "{};0,25", t.format("%Y-%m-%dT%H:%M:%S+01:00"));
    }
    let upload = |name: &str, body: String| {
        c.http.post(format!("{}/api/energy/linky/csv?name={name}", c.base)).bearer_auth(c.token.clone().unwrap()).header("content-type", "text/csv").body(body).send()
    };
    let r = upload("historique_conso_99999999999999.csv", csv.clone()).await.unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST, "another meter");
    let r = upload("historique_conso_12345678901234.csv", csv).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v, json!({"half_hours": 48, "days": 1, "from": "2024-01-15", "until": "2024-01-15"}));
    let (_, view) = c.call(reqwest::Method::GET, "/api/energy/linky?days=366", None).await;
    assert!(!view["days"].as_array().unwrap().iter().any(|d| d["day"] == "2024-01-15"), "older than the days shown");

    // Read again: the last days, or the whole year once what was kept is forgotten.
    let (s, v) = c.call(reqwest::Method::POST, "/api/energy/linky/read", Some(json!({}))).await;
    assert_eq!((s, v["days"].clone()), (StatusCode::OK, json!(10)), "{v}");
    let (s, v) = c.call(reqwest::Method::POST, "/api/energy/linky/read", Some(json!({"all": true}))).await;
    assert_eq!((s, v["days"].clone()), (StatusCode::OK, json!(365)), "{v}");
    let r = upload("historique_conso_12345678901234.csv", "debut;kW\n2024-01-15T00:00:00+01:00;1\n2024-01-15T00:30:00+01:00;1\n".into()).await.unwrap();
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["days"], 0, "the day kept before was forgotten, and this file has only an hour of it: {v}");

    // Without a grid measure, Linky is the grid: the energy page exists, its days come from Linky.
    let (_, live) = c.call(reqwest::Method::GET, "/api/energy/live", None).await;
    assert_eq!((live["roles"]["grid"].clone(), live["linky"].clone()), (json!(true), json!("grid")), "{live}");
    let (s, days) = c.call(reqwest::Method::GET, "/api/energy/days?days=5", None).await;
    assert_eq!(s, StatusCode::OK, "{days}");
    let yesterday = &days.as_array().unwrap()[3];
    assert_eq!((yesterday["source"].clone(), yesterday["imported"].clone(), yesterday["linky"].clone()), (json!("linky"), json!(10.0), json!(10.0)), "{days}");
    let (s, period) = c.call(reqwest::Method::GET, "/api/energy/period?days=7", None).await;
    assert_eq!((s, period["bucket"].clone()), (StatusCode::OK, json!(7200)), "{period}");
    assert!(period["points"].as_array().unwrap().iter().any(|p| p["filled"] == true && p["grid"] == 500.0), "the hours of the last week from Linky: {period}");
    let (s, v) = c.call(reqwest::Method::PUT, "/api/energy/linky/role", Some(json!({"role": "none"}))).await;
    assert_eq!((s, v["role"].clone()), (StatusCode::OK, json!("none")), "{v}");
    let (_, live) = c.call(reqwest::Method::GET, "/api/energy/live", None).await;
    assert_eq!(live["roles"]["grid"], false, "only the overview's block now: {live}");
    let (_, days) = c.call(reqwest::Method::GET, "/api/energy/days?days=5", None).await;
    assert!(days.as_array().unwrap().iter().all(|d| d.get("source").is_none()), "{days}");

    // Netatmo: the refresh token given is used once, the one Netatmo gives back is kept.
    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/netatmo", Some(json!({"client_id": "nid", "client_secret": "nsecret", "refresh_token": "refresh-1"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["config"]["homes"], json!([{"name": "Maison", "rooms": 3, "modules": 4}]));
    let (s, v) = c.call(reqwest::Method::POST, "/api/accounts/netatmo/test", None).await;
    assert_eq!((s, v["state"].clone()), (StatusCode::OK, json!("ok")), "the second refresh token was kept: {v}");
    assert_eq!(used.lock().unwrap()[..2], ["refresh-1", "refresh-2"]);

    // The Netatmo module came with the account: a shutter (no local one here) and the Ecometer's line.
    let (_, sources) = c.call(reqwest::Method::GET, "/api/sources", None).await;
    let source = sources.as_array().unwrap().iter().find(|s| s["driver"] == "netatmo").cloned().expect("netatmo module added");
    let (s, v) = c.call(reqwest::Method::POST, &format!("/api/sources/{}/refresh", source["id"]), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (_, devices) = c.call(reqwest::Method::GET, "/api/devices", None).await;
    let find = |name: &str| devices.as_array().unwrap().iter().find(|d| d["name"] == name).cloned();
    assert!(find("Passerelle").is_none(), "the gateway is not a device: {devices}");
    let line = find("Chauffage").expect("the line of the Ecometer");
    assert_eq!(line["state"]["power"], 812.0);
    let institut = find("Institut").expect("a line without a power in its status");
    assert_eq!(institut["state"]["power"], 600.0, "300 Wh in its last whole half hour: {institut}");
    let shutter = find("Volet bureau").expect("the shutter");
    assert_eq!((shutter["state"]["position"].clone(), shutter["state"]["stoppable"].clone()), (json!(30), json!(true)));
    // Stopped where it is: Legrand's -1, through its gateway.
    let (s, v) = c.call(reqwest::Method::POST, &format!("/api/devices/{}/actions", shutter["id"]), Some(json!({"trait": "cover.position", "action": "stop", "params": {}}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(set.lock().unwrap().last().cloned(), Some(json!({"home": {"id": "h1", "modules": [{"id": "v1", "bridge": "g1", "target_position": -1}]}})));

    // What became of each device of the cloud module, and the line of the Ecometer left out by hand.
    let path = format!("/api/sources/{}/twins", source["id"]);
    let (s, v) = c.call(reqwest::Method::GET, &path, None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let status = |v: &Value, r: &str| v["devices"].as_array().unwrap().iter().find(|d| d["reference"] == r).unwrap()["status"].clone();
    assert_eq!((status(&v, "h1/v1"), status(&v, "h1/e1")), (json!("own"), json!("own")));
    let (s, v) = c.call(reqwest::Method::PUT, &path, Some(json!({"reference": "h1/e1", "choice": "ignore"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(status(&v, "h1/e1"), "ignored");
    let (_, devices) = c.call(reqwest::Method::GET, "/api/devices", None).await;
    assert!(!devices.as_array().unwrap().iter().any(|d| d["name"] == "Chauffage"), "an ignored device is no longer one: {devices}");

    // The account switched off: its module stops, and comes back with it.
    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/netatmo/enabled", Some(json!({"enabled": false}))).await;
    assert_eq!((s, v["enabled"].clone(), v["connected"].clone()), (StatusCode::OK, json!(false), json!(true)), "{v}");
    let (_, sources) = c.call(reqwest::Method::GET, "/api/sources", None).await;
    assert_eq!(sources.as_array().unwrap().iter().find(|s| s["driver"] == "netatmo").unwrap()["enabled"], false);
    let (s, _) = c.call(reqwest::Method::PUT, "/api/accounts/netatmo/enabled", Some(json!({"enabled": true}))).await;
    assert_eq!(s, StatusCode::OK);
    let (_, sources) = c.call(reqwest::Method::GET, "/api/sources", None).await;
    assert_eq!(sources.as_array().unwrap().iter().find(|s| s["driver"] == "netatmo").unwrap()["enabled"], true);

    // A user does not see them.
    let (s, _) = c.call(reqwest::Method::POST, "/api/users", Some(json!({"username":"camille","password":"motdepasse1","role":"user"}))).await;
    assert_eq!(s, StatusCode::CREATED);
    let (_, v) = c.call(reqwest::Method::POST, "/api/auth/login", Some(json!({"username":"camille","password":"motdepasse1"}))).await;
    let user = Client { base: c.base.clone(), http: c.http.clone(), token: Some(v["access_token"].as_str().unwrap().into()) };
    let (s, _) = user.call(reqwest::Method::GET, "/api/accounts", None).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // Removed: no longer connected.
    let (s, _) = c.call(reqwest::Method::DELETE, "/api/accounts/rte", None).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (_, list) = c.call(reqwest::Method::GET, "/api/accounts", None).await;
    assert_eq!(account(&list, "rte")["connected"], false);
}

/// Delta Dore: its login (Azure B2C, a multipart form), then the sites of the account, each with
/// the MAC and the password of its Tydom gateway.
fn deltadore() -> Router {
    Router::new()
        .route(
            "/deltadoreadb2ciot.onmicrosoft.com/v2.0/.well-known/openid-configuration",
            get(|| async { Json(json!({"token_endpoint": "https://deltadoreadb2ciot.b2clogin.com/deltadoreadb2ciot.onmicrosoft.com/oauth2/v2.0/token?p=b2c"})) }),
        )
        .route(
            "/deltadoreadb2ciot.onmicrosoft.com/oauth2/v2.0/token",
            post(|h: HeaderMap, body: String| async move {
                let multipart = h.get("content-type").and_then(|v| v.to_str().ok()).is_some_and(|v| v.starts_with("multipart/form-data"));
                if multipart && body.contains("\r\n\r\nguillaume@example.com\r\n") && body.contains("\r\n\r\nbon\r\n") {
                    (Code::OK, Json(json!({"access_token": "dd-token"})))
                } else {
                    (Code::BAD_REQUEST, Json(json!({"error": "invalid_grant", "error_description": "AADB2C90225: The username or password provided in the request are invalid."})))
                }
            }),
        )
        .route(
            "/sitesmanagement/api/v1/sites",
            get(|h: HeaderMap| async move {
                if bearer(&h) != "Bearer dd-token" {
                    return (Code::UNAUTHORIZED, Json(json!({})));
                }
                (Code::OK, Json(json!({"sites": [{"id": "s1", "gateway": {"mac": "001A25123456", "password": "gateway-secret"}}]})))
            }),
        )
}

#[tokio::test]
async fn the_delta_dore_account_learns_the_passwords_of_its_gateways() {
    let _serial = SERIAL.lock().await;
    let dir = breezone_server::scratch::dir().join(format!("breezone-deltadore-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = support::config(&dir);
    let port = serve(deltadore()).await;
    for host in ["deltadoreadb2ciot.b2clogin.com", "prod.iotdeltadore.com"] {
        breezone_server::modules::wasm::redirect_for_tests(host, &format!("127.0.0.1:{port}"));
    }
    let state = breezone_server::init_state(cfg).await.unwrap();
    let port = serve(breezone_server::app(state)).await;
    let mut c = Client { base: format!("http://127.0.0.1:{port}"), http: reqwest::Client::new(), token: None };
    let (_, v) = c.call(reqwest::Method::POST, "/api/setup", Some(json!({"username":"admin","password":"motdepasse1"}))).await;
    c.token = Some(v["access_token"].as_str().unwrap().into());

    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/deltadore", Some(json!({"email": "guillaume@example.com", "password": "faux"}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "a wrong password is the user's to fix: {v}");
    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/deltadore", Some(json!({"email": "guillaume@example.com", "password": "bon"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!((v["connected"].clone(), v["state"].clone()), (json!(true), json!("ok")));
    assert_eq!(v["config"]["email"], "guillaume@example.com");
    assert_eq!(v["config"]["gateways"], json!(["001A25123456"]), "the gateways reached are shown: {v}");
    assert!(!v.to_string().contains("gateway-secret") && !v.to_string().contains("\"bon\""), "no password shown: {v}");
}

/// plex.tv: a code for plex.tv/link, which gives the account's token once `typed`.
fn plex_tv(typed: Arc<Mutex<bool>>) -> Router {
    Router::new()
        .route("/api/v2/pins", post(|| async { (Code::CREATED, Json(json!({"id": 42, "code": "AB12", "authToken": null}))) }))
        .route(
            "/api/v2/pins/42",
            get(move || {
                let typed = *typed.lock().unwrap();
                async move { Json(json!({"id": 42, "code": "AB12", "authToken": if typed { json!("plex-token") } else { Value::Null }})) }
            }),
        )
        .route(
            "/api/v2/user",
            get(|h: HeaderMap| async move {
                if h.get("x-plex-token").and_then(|v| v.to_str().ok()) != Some("plex-token") {
                    return (Code::UNAUTHORIZED, Json(json!({})));
                }
                (Code::OK, Json(json!({"uuid": "u-1", "username": "marie", "title": "Marie"})))
            }),
        )
}

#[tokio::test]
async fn the_plex_account_waits_for_its_code_then_brings_its_source() {
    let _serial = SERIAL.lock().await;
    let dir = breezone_server::scratch::dir().join(format!("breezone-plex-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = support::config(&dir);
    let typed = Arc::new(Mutex::new(false));
    let port = serve(plex_tv(Arc::clone(&typed))).await;
    breezone_server::modules::wasm::redirect_for_tests("plex.tv", &format!("127.0.0.1:{port}"));
    let state = breezone_server::init_state(cfg).await.unwrap();
    let port = serve(breezone_server::app(state)).await;
    let mut c = Client { base: format!("http://127.0.0.1:{port}"), http: reqwest::Client::new(), token: None };
    let (_, v) = c.call(reqwest::Method::POST, "/api/setup", Some(json!({"username":"admin","password":"motdepasse1"}))).await;
    c.token = Some(v["access_token"].as_str().unwrap().into());
    let plex_sources = |v: &Value| v.as_array().map_or(0, |l| l.iter().filter(|s| s["driver"] == "plex").count());

    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/plex", Some(json!({}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!((v["state"].clone(), v["config"]["link"].clone()), (json!("pending"), json!({"url": "https://plex.tv/link", "code": "AB12"})));
    assert!(v["last_ok"].is_null(), "it has not worked yet: {v}");
    let (_, sources) = c.call(reqwest::Method::GET, "/api/sources", None).await;
    assert_eq!(plex_sources(&sources), 0, "no source before the account is linked");

    let (_, v) = c.call(reqwest::Method::POST, "/api/accounts/plex/test", None).await;
    assert_eq!((v["state"].clone(), v["config"]["link"]["code"].clone()), (json!("pending"), json!("AB12")), "the code not typed yet: {v}");

    *typed.lock().unwrap() = true;
    let (_, v) = c.call(reqwest::Method::POST, "/api/accounts/plex/test", None).await;
    assert_eq!(v["state"], "ok", "{v}");
    assert_eq!((v["config"]["link"].clone(), v["config"]["name"].clone()), (Value::Null, json!("Marie")));
    assert!(!v.to_string().contains("plex-token"), "the token is not shown: {v}");
    let (_, sources) = c.call(reqwest::Method::GET, "/api/sources", None).await;
    assert_eq!(plex_sources(&sources), 1, "its source comes with it: {sources}");
}

/// The server alone, its administrator signed in.
async fn started(name: &str) -> Client {
    let dir = breezone_server::scratch::dir().join(format!("breezone-{name}-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = breezone_server::init_state(support::config(&dir)).await.unwrap();
    let port = serve(breezone_server::app(state)).await;
    let mut c = Client { base: format!("http://127.0.0.1:{port}"), http: reqwest::Client::new(), token: None };
    let (_, v) = c.call(reqwest::Method::POST, "/api/setup", Some(json!({"username":"admin","password":"motdepasse1"}))).await;
    c.token = Some(v["access_token"].as_str().unwrap().into());
    c
}

/// Dyson: a new challenge at each code e-mailed, and only the last one goes with `123456`.
fn dyson(sent: Arc<Mutex<u32>>) -> Router {
    let last = Arc::clone(&sent);
    Router::new()
        .route("/v1/provisioningservice/application/Android/version", get(|| async { Json(json!("5.0")) }))
        .route("/v3/userregistration/email/userstatus", post(|| async { Json(json!({"accountStatus": "ACTIVE"})) }))
        .route(
            "/v3/userregistration/email/auth",
            post(move || async move {
                let mut n = sent.lock().unwrap();
                *n += 1;
                Json(json!({"challengeId": format!("challenge-{n}")}))
            }),
        )
        .route(
            "/v3/userregistration/email/verify",
            post(move |Json(b): Json<Value>| async move {
                let challenge = format!("challenge-{}", last.lock().unwrap());
                if b == json!({"email": "a@example.com", "password": "secret", "challengeId": challenge, "otpCode": "123456"}) {
                    (Code::OK, Json(json!({"token": "dyson-token"})))
                } else {
                    (Code::BAD_REQUEST, Json(json!({"Message": "Unable to authenticate user."})))
                }
            }),
        )
        .route("/v2/provisioningservice/manifest", get(|| async { Json(json!([])) }))
}

#[tokio::test]
async fn an_account_with_an_emailed_code_is_linked_in_two_steps() {
    let _serial = SERIAL.lock().await;
    let sent = Arc::new(Mutex::new(0));
    breezone_server::modules::wasm::redirect_for_tests("appapi.cp.dyson.com", &format!("127.0.0.1:{}", serve(dyson(Arc::clone(&sent))).await));
    let c = started("dyson").await;
    let connect = |code: &'static str| c.call(reqwest::Method::PUT, "/api/accounts/dyson_cloud", Some(json!({"email": "a@example.com", "password": "secret", "code": code})));

    let (s, v) = connect("").await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    assert!(!v.to_string().contains("challenge"), "{v}");
    let (s, v) = connect("000000").await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = connect("123456").await;
    assert_eq!((s, v["state"].clone()), (StatusCode::OK, json!("ok")), "{v}");
    assert_eq!(*sent.lock().unwrap(), 1, "one e-mail only, a mistyped code included");

    // Nothing is left of the attempt: another account starts from the beginning.
    c.call(reqwest::Method::DELETE, "/api/accounts/dyson_cloud", None).await;
    assert_eq!(connect("123456").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(*sent.lock().unwrap(), 2);
    // Removed while it waits: the attempt goes too.
    c.call(reqwest::Method::DELETE, "/api/accounts/dyson_cloud", None).await;
    assert_eq!(connect("123456").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(*sent.lock().unwrap(), 3);
}

/// tado°: each refresh token serves once, the access it gives has already expired; `busy`, it
/// refuses to say whose account it is.
fn tado(busy: Arc<Mutex<bool>>) -> Router {
    let valid = Arc::new(Mutex::new(0));
    Router::new()
        .route("/oauth2/device_authorize", post(|| async { Json(json!({"device_code": "D", "user_code": "AB12", "verification_uri": "https://login.tado.com/oauth2/device"})) }))
        .route(
            "/oauth2/token",
            post(move |Form(f): Form<HashMap<String, String>>| async move {
                let mut n = valid.lock().unwrap();
                if f.get("refresh_token").is_some_and(|r| *r != format!("refresh-{n}")) {
                    return (Code::BAD_REQUEST, Json(json!({"error": "invalid_grant"})));
                }
                *n += 1;
                (Code::OK, Json(json!({"access_token": "access", "refresh_token": format!("refresh-{n}"), "expires_in": 0})))
            }),
        )
        .route(
            "/api/v2/me",
            get(move || async move {
                if *busy.lock().unwrap() {
                    return (Code::TOO_MANY_REQUESTS, Json(Value::Null));
                }
                (Code::OK, Json(json!({"homes": [{"id": 7, "name": "Maison"}]})))
            }),
        )
        .route("/api/v2/homes/7", get(|| async { Json(json!({"generation": "PRE_LINE_X"})) }))
}

#[tokio::test]
async fn a_failed_test_keeps_the_access_it_renewed() {
    let _serial = SERIAL.lock().await;
    let busy = Arc::new(Mutex::new(false));
    let to = format!("127.0.0.1:{}", serve(tado(Arc::clone(&busy))).await);
    for host in ["login.tado.com", "my.tado.com"] {
        breezone_server::modules::wasm::redirect_for_tests(host, &to);
    }
    let c = started("tado").await;
    let (s, v) = c.call(reqwest::Method::PUT, "/api/accounts/tado", Some(json!({}))).await;
    assert_eq!((s, v["state"].clone()), (StatusCode::OK, json!("pending")), "{v}");
    let test = || c.call(reqwest::Method::POST, "/api/accounts/tado/test", None);
    let (_, v) = test().await;
    assert_eq!(v["state"], "ok", "{v}");
    *busy.lock().unwrap() = true;
    for _ in 0..2 {
        let (_, v) = test().await;
        assert_eq!(v["state"], "error", "{v}");
        assert!(!v.to_string().contains("refresh-"), "{v}");
    }
    *busy.lock().unwrap() = false;
    let (_, v) = test().await;
    assert_eq!(v["state"], "ok", "still linked: {v}");
}

/// MELCloud Home: the pages of its sign-in, on three sites, with a cookie at each.
fn melcloud_home() -> Router {
    use axum::http::header::{COOKIE, LOCATION, SET_COOKIE};
    const LOGIN: &str = "https://live-melcloudhome.auth.eu-west-1.amazoncognito.com/login?client_id=c";
    let go = |to: &'static str| (Code::FOUND, [(LOCATION, to)]);
    let form = r#"<form action="/login?client_id=c" method="post"><input type="hidden" name="_csrf" value="t"/><input name="username"/><input name="password"/></form>"#;
    Router::new()
        .route("/connect/par", post(|| async { (Code::CREATED, Json(json!({"request_uri": "urn:1"}))) }))
        .route("/connect/authorize", get(move || async move { go(LOGIN) }))
        .route(
            "/login",
            get(move || async move {
                let mut h = axum::http::HeaderMap::new();
                h.append(SET_COOKIE, "one=1; Path=/".parse().unwrap());
                h.append(SET_COOKIE, "two=2; Path=/".parse().unwrap());
                (h, form)
            })
            .post(move |h: axum::http::HeaderMap, Form(f): Form<HashMap<String, String>>| async move {
                assert_eq!((h[COOKIE].to_str().unwrap(), f["_csrf"].as_str()), ("one=1; two=2", "t"));
                go(if f["password"] == "bon" { "https://auth.melcloudhome.com/signin-oidc" } else { LOGIN })
            }),
        )
        .route("/signin-oidc", get(move || async move { go("melcloudhome://?code=C") }))
        .route("/connect/token", post(|| async { Json(json!({"access_token": "access", "refresh_token": "refresh", "expires_in": 3600})) }))
        .route(
            "/context",
            get(|h: axum::http::HeaderMap| async move {
                assert_eq!(h["authorization"], "Bearer access");
                Json(json!({"buildings": [{"id": "b", "name": "Maison", "airToAirUnits": [{"id": "u", "givenDisplayName": "Salon", "settings": []}], "airToWaterUnits": []}]}))
            }),
        )
}

#[tokio::test]
async fn melcloud_home_signs_in_and_keeps_no_password() {
    let _serial = SERIAL.lock().await;
    let to = format!("127.0.0.1:{}", serve(melcloud_home()).await);
    for host in ["auth.melcloudhome.com", "mobile.bff.melcloudhome.com", "live-melcloudhome.auth.eu-west-1.amazoncognito.com"] {
        breezone_server::modules::wasm::redirect_for_tests(host, &to);
    }
    let c = started("melcloud_home").await;
    let connect = |password: &str| c.call(reqwest::Method::PUT, "/api/accounts/melcloud_home", Some(json!({"email": "a@example.com", "password": password})));
    let (s, v) = connect("faux").await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = connect("bon").await;
    assert_eq!((s, v["state"].clone(), v["config"]["devices"].clone()), (StatusCode::OK, json!("ok"), json!(["Salon"])), "{v}");
    assert!(!v.to_string().contains("refresh\""), "{v}");
    // The access kept is enough: the password is gone.
    let (_, v) = c.call(reqwest::Method::POST, "/api/accounts/melcloud_home/test", None).await;
    assert_eq!(v["state"], "ok", "{v}");
}

/// A Telegram bot: who wrote to it, and what it was asked to send.
fn telegram(sent: Arc<Mutex<Vec<Value>>>) -> Router {
    Router::new().route(
        "/{bot}/{method}",
        post(move |axum::extract::Path((bot, method)): axum::extract::Path<(String, String)>, Json(body): Json<Value>| {
            let sent = Arc::clone(&sent);
            async move {
                if bot != "bot123456:AAbbCCddEEffGGhhIIjjKK" {
                    return (Code::UNAUTHORIZED, Json(json!({"ok": false, "error_code": 401, "description": "Unauthorized"})));
                }
                let result = match method.as_str() {
                    "getMe" => json!({"id": 1, "username": "maison_bot"}),
                    "getUpdates" => json!([{"update_id": 1, "message": {"chat": {"id": 42, "type": "private", "first_name": "Camille"}}}]),
                    _ => {
                        sent.lock().unwrap().push(body);
                        json!({})
                    }
                };
                (Code::OK, Json(json!({"ok": true, "result": result})))
            }
        }),
    )
}

/// The notifications of a home go by its Telegram bot; those of another home never do.
#[tokio::test]
async fn notifications_go_by_telegram_for_the_home_that_has_it() {
    let _serial = SERIAL.lock().await;
    let sent = Arc::new(Mutex::new(vec![]));
    breezone_server::modules::wasm::redirect_for_tests("api.telegram.org", &format!("127.0.0.1:{}", serve(telegram(Arc::clone(&sent))).await));
    let mut homes = vec![];
    // The modules read the accounts of the last server started in a process: the one with the bot.
    for name in ["telegram-other", "telegram"] {
        let dir = breezone_server::scratch::dir().join(format!("breezone-{name}-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let state = breezone_server::init_state(support::config(&dir)).await.unwrap();
        let port = serve(breezone_server::app(state)).await;
        let mut c = Client { base: format!("http://127.0.0.1:{port}"), http: reqwest::Client::new(), token: None };
        let (_, v) = c.call(reqwest::Method::POST, "/api/setup", Some(json!({"username":"admin","password":"motdepasse1"}))).await;
        c.token = Some(v["access_token"].as_str().unwrap().into());
        homes.push(c);
    }
    let (s, v) = homes[1].call(reqwest::Method::PUT, "/api/accounts/telegram", Some(json!({"token": "123456:AAbbCCddEEffGGhhIIjjXX"}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = homes[1].call(reqwest::Method::PUT, "/api/accounts/telegram", Some(json!({"token": "123456:AAbbCCddEEffGGhhIIjjKK"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!((&v["config"]["name"], &v["config"]["chats"]), (&json!("@maison_bot"), &json!("42")), "{v}");
    assert!(!v.to_string().contains("AAbb"), "the token is not shown: {v}");
    assert_eq!(sent.lock().unwrap().len(), 1, "the first message");

    for home in &homes {
        let (s, v) = home.call(reqwest::Method::POST, "/api/automations/notify-test", None).await;
        assert_eq!(s, StatusCode::NO_CONTENT, "{v}");
    }
    let sent = sent.lock().unwrap();
    assert_eq!(sent.len(), 2, "not the message of the other home: {sent:?}");
    assert_eq!(sent[1]["chat_id"], "42");
}

/// A server of ntfy: it keeps what it receives.
fn ntfy(sent: Arc<Mutex<Vec<Value>>>) -> Router {
    Router::new().route(
        "/",
        post(move |Json(b): Json<Value>| async move {
            sent.lock().unwrap().push(b);
            Json(json!({"id": "m1", "event": "message"}))
        }),
    )
}

/// The account of a module may name a server of the user: that one is reached, and no other.
#[tokio::test]
async fn notifications_go_to_the_ntfy_server_typed_in_the_account() {
    let _serial = SERIAL.lock().await;
    let sent = Arc::new(Mutex::new(vec![]));
    breezone_server::modules::wasm::redirect_for_tests("ntfy.example.org", &format!("127.0.0.1:{}", serve(ntfy(Arc::clone(&sent))).await));
    let other = started("ntfy-other").await;
    let home = started("ntfy").await;
    let (s, v) = home.call(reqwest::Method::PUT, "/api/accounts/ntfy", Some(json!({"topic": "maison", "server": "https://ntfy.example.org", "token": "tk_secret"}))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["config"]["name"], "ntfy.example.org/maison", "{v}");
    assert!(!v.to_string().contains("tk_secret"), "the token is not shown: {v}");
    assert_eq!(sent.lock().unwrap().len(), 1, "the first message");
    for c in [&other, &home] {
        let (s, v) = c.call(reqwest::Method::POST, "/api/automations/notify-test", None).await;
        assert_eq!(s, StatusCode::NO_CONTENT, "{v}");
    }
    let sent = sent.lock().unwrap();
    assert_eq!(sent.len(), 2, "not the message of the other home: {sent:?}");
    assert_eq!(sent[1]["topic"], "maison");
}

/// Ring: a code by text message at each password, then one refresh token after another.
fn ring() -> Router {
    Router::new()
        .route(
            "/oauth/token",
            post(|h: axum::http::HeaderMap, Json(b): Json<Value>| async move {
                match (b["grant_type"].as_str(), h.get("2fa-code").and_then(|c| c.to_str().ok()).unwrap_or_default()) {
                    (Some("password"), "") => (Code::PRECONDITION_FAILED, Json(json!({"tsv_state": "sms"}))),
                    (Some("password"), "123456") if b["password"] == "ring-secret" => {
                        (Code::OK, Json(json!({"access_token": "ring-access", "refresh_token": "ring-refresh", "expires_in": 3600})))
                    }
                    _ => (Code::BAD_REQUEST, Json(json!({"error": "Verification Code is invalid or expired"}))),
                }
            }),
        )
        .route("/clients_api/session", post(|| async { (Code::CREATED, Json(json!({}))) }))
        .route("/clients_api/ring_devices", get(|| async { Json(json!({"doorbots": [{"id": 1, "description": "Entrée", "settings": {}}]})) }))
}

#[tokio::test]
async fn ring_is_linked_with_a_code_and_keeps_no_password() {
    let _serial = SERIAL.lock().await;
    let to = format!("127.0.0.1:{}", serve(ring()).await);
    for host in ["oauth.ring.com", "api.ring.com"] {
        breezone_server::modules::wasm::redirect_for_tests(host, &to);
    }
    let c = started("ring").await;
    let connect = |code: &str| c.call(reqwest::Method::PUT, "/api/accounts/ring", Some(json!({"email": "a@example.com", "password": "ring-secret", "code": code})));
    for (code, says) in [("", "Ring has sent a code"), ("000000", "Ring refuses this code")] {
        let (s, v) = connect(code).await;
        assert!(s == StatusCode::BAD_REQUEST && v.to_string().contains(says), "{v}");
    }
    let (s, v) = connect("123456").await;
    assert_eq!((s, v["state"].clone(), v["config"]["devices"].clone()), (StatusCode::OK, json!("ok"), json!(["Entrée"])), "{v}");
    let (_, v) = c.call(reqwest::Method::POST, "/api/accounts/ring/test", None).await;
    assert_eq!(v["state"], "ok", "without the password: {v}");
    assert!(["ring-secret", "ring-refresh", "ring-access"].iter().all(|s| !v.to_string().contains(s)), "{v}");
}

/// Blink: the pages of a sign-in held by a cookie, then a code by text message.
fn blink() -> Router {
    let page = r#"<script id="oauth-args" type="application/json">{"csrf-token": "c1"}</script>"#;
    Router::new()
        .route(
            "/oauth/v2/authorize",
            get(|axum::extract::RawQuery(q): axum::extract::RawQuery| async move {
                let to = if q.is_some() { "/oauth/v2/signin" } else { "https://applinks.blink.com/signin/callback?code=k1" };
                (Code::FOUND, [("location", to), ("set-cookie", "sid=s1; Path=/")])
            }),
        )
        .route("/oauth/v2/signin", get(move || async move { axum::response::Html(page) }).post(|| async { Code::PRECONDITION_FAILED }))
        .route(
            "/oauth/v2/2fa/verify",
            post(|h: axum::http::HeaderMap, body: String| async move {
                let same = h.get("cookie").is_some_and(|c| c == "sid=s1");
                if same && body.contains("2fa_code=123456") {
                    Code::CREATED
                } else {
                    Code::BAD_REQUEST
                }
            }),
        )
        .route("/oauth/token", post(|| async { Json(json!({"access_token": "blink-access", "refresh_token": "blink-refresh", "expires_in": 3600})) }))
        .route("/api/v1/users/tier_info", get(|| async { Json(json!({"tier": "e002", "account_id": 7})) }))
        .route("/api/v3/accounts/7/homescreen", get(|| async { Json(json!({"networks": [{"id": 1, "name": "Maison"}], "owls": [{"id": 2, "network_id": 1, "name": "Salon"}]})) }))
}

#[tokio::test]
async fn blink_is_linked_with_a_code_and_keeps_no_password() {
    let _serial = SERIAL.lock().await;
    let to = format!("127.0.0.1:{}", serve(blink()).await);
    for host in ["api.oauth.blink.com", "rest-prod.immedia-semi.com", "rest-e002.immedia-semi.com"] {
        breezone_server::modules::wasm::redirect_for_tests(host, &to);
    }
    let c = started("blink").await;
    let connect = |code: &str| c.call(reqwest::Method::PUT, "/api/accounts/blink", Some(json!({"email": "a@example.com", "password": "blink-secret", "code": code})));
    for (code, says) in [("", "Blink has sent a code"), ("000000", "Blink refuses this code")] {
        let (s, v) = connect(code).await;
        assert!(s == StatusCode::BAD_REQUEST && v.to_string().contains(says), "{v}");
    }
    let (s, v) = connect("123456").await;
    assert_eq!((s, v["state"].clone(), v["config"]["devices"].clone()), (StatusCode::OK, json!("ok"), json!(["Salon"])), "{v}");
    let (_, v) = c.call(reqwest::Method::POST, "/api/accounts/blink/test", None).await;
    assert_eq!(v["state"], "ok", "without the password: {v}");
    assert!(["blink-secret", "blink-refresh", "blink-access", "sid"].iter().all(|s| !v.to_string().contains(s)), "{v}");
}

/// Amazon: the pages of a sign-in held by a cookie, then the code of the two-step verification.
fn amazon() -> Router {
    use axum::response::{Html, IntoResponse};
    let page = |action: &str, input: &str| {
        Html(format!(r#"<form name="signIn" method="post" action="{action}"><input type="hidden" name="step" value="1"/><input name="{input}"/></form>"#))
    };
    let password = page("/ap/password", "password");
    let code = page("/ap/mfa", "otpCode");
    let again = code.clone();
    let start = page("/ax/claim", "email");
    Router::new()
        .route("/ap/signin", get(move || async move { (Code::NOT_FOUND, [("set-cookie", "sid=s1; Path=/")], start) }))
        .route("/ax/claim", post(move || async move { password }))
        .route("/ap/password", post(move || async move { code }))
        .route(
            "/ap/mfa",
            post(move |h: axum::http::HeaderMap, body: String| async move {
                let same = h.get("cookie").and_then(|c| c.to_str().ok()).is_some_and(|c| c.contains("sid=s1"));
                if same && body.contains("otpCode=123456") {
                    (Code::FOUND, [("location", "https://www.amazon.com/ap/maplanding?openid.oa2.authorization_code=k1")]).into_response()
                } else {
                    again.into_response()
                }
            }),
        )
        .route(
            "/auth/register",
            post(|| async {
                Json(json!({"response": {"success": {"tokens": {"bearer": {"refresh_token": "amazon-refresh"}, "website_cookies": [{"Name": "session-id", "Value": "i1"}]}}}}))
            }),
        )
        .route("/auth/token", post(|| async { Json(json!({"response": {"tokens": {"cookies": {".amazon.fr": [{"Name": "at-acbfr", "Value": "amazon-cookie"}]}}}})) }))
        .route("/api/welcome", get(|| async { Json(json!({"alexaHostName": "alexa.amazon.fr"})) }))
        .route("/api/users/me", get(|| async { Json(json!({"id": "AMAZONCUSTOMER"})) }))
        .route(
            "/api/devices-v2/device",
            get(|| async {
                Json(json!({"devices": [{"accountName": "Salon", "serialNumber": "G0", "deviceType": "A1", "deviceFamily": "ECHO", "capabilities": ["AUDIO_PLAYER", "MICROPHONE"]}]}))
            }),
        )
        .route("/nexus/v1/graphql", post(|| async { Json(json!({"data": {"listEndpoints": {"endpoints": []}}})) }))
}

#[tokio::test]
async fn amazon_is_linked_with_a_code_and_keeps_no_password() {
    let _serial = SERIAL.lock().await;
    let to = format!("127.0.0.1:{}", serve(amazon()).await);
    for host in ["www.amazon.com", "api.amazon.com", "alexa.amazon.com", "alexa.amazon.fr"] {
        breezone_server::modules::wasm::redirect_for_tests(host, &to);
    }
    let c = started("alexa").await;
    let connect = |code: &str| c.call(reqwest::Method::PUT, "/api/accounts/alexa", Some(json!({"email": "a@example.com", "password": "amazon-secret", "code": code})));
    for (code, says) in [("", "Amazon asks for the code"), ("000000", "Amazon refuses this code")] {
        let (s, v) = connect(code).await;
        assert!(s == StatusCode::BAD_REQUEST && v.to_string().contains(says), "{v}");
    }
    let (s, v) = connect("123456").await;
    assert_eq!((s, v["state"].clone(), v["config"]["devices"].clone()), (StatusCode::OK, json!("ok"), json!(["Salon"])), "{v}");
    let (_, v) = c.call(reqwest::Method::POST, "/api/accounts/alexa/test", None).await;
    assert_eq!(v["state"], "ok", "without the password: {v}");
    assert!(["amazon-secret", "amazon-refresh", "amazon-cookie", "AMAZONCUSTOMER", "sid"].iter().all(|s| !v.to_string().contains(s)), "{v}");
}

/// Panasonic: the pages of its sign-in, then a check of the code by another site.
fn panasonic() -> Router {
    let go = |to: &'static str| (Code::FOUND, [("location", to)]);
    let done = "panasonic-iot-cfc://authglb.digital.panasonic.com/android/com.panasonic.ACCsmart/callback?code=C";
    let mfa = r#"<script>window.__g_config = {postActionURL: "https://authglb.digital.panasonic.com/mfa", serviceUrl: "https://pdpauthglb-a1.guardian.eu.auth0.com", requestToken: "ask"}</script>"#;
    Router::new()
        .route("/authorize", get(move || async move { go("/login?state=s") }))
        .route("/login", get(|| async { ([("set-cookie", "_csrf=t; Path=/")], "") }))
        .route("/usernamepassword/login", post(|| async { r#"<input type="hidden" name="wresult" value="w">"# }))
        .route("/login/callback", post(move || async move { go("/mfa") }))
        .route("/mfa", get(move || async move { mfa }).post(move || async move { go(done) }))
        .route("/api/start-flow", post(|| async { Json(json!({"transactionToken": "ticket"})) }))
        .route("/api/verify-otp", post(|Json(v): Json<Value>| async move { if v["code"] == "123456" { Code::NO_CONTENT } else { Code::FORBIDDEN } }))
        .route("/api/transaction-state", post(|| async { Json(json!({"state": "accepted", "token": "signed"})) }))
        .route(
            "/oauth/token",
            post(|body: String| async move {
                // The access of the sign-in has already ended: the one asked with needs a renewal.
                let access = if body.contains("grant_type=refresh_token") && body.contains("client_id=Xmy6") { "panasonic-access" } else { "ended" };
                Json(json!({"access_token": access, "refresh_token": "panasonic-refresh", "expires_in": 0}))
            }),
        )
        .route("/auth/v2/login", post(|| async { Json(json!({"clientId": "app"})) }))
        .route(
            "/device/group",
            get(|h: axum::http::HeaderMap| async move {
                assert!(h["x-user-authorization-v2"] == "Bearer panasonic-access" && h["x-client-id"] == "app");
                Json(json!({"groupList": [{"groupName": "Maison", "deviceList": [{"deviceGuid": "SERIAL", "deviceHashGuid": "u", "deviceName": "Salon", "deviceType": "1", "parameters": {}}]}]}))
            }),
        )
}

#[tokio::test]
async fn panasonic_is_linked_with_a_code_and_keeps_no_password() {
    let _serial = SERIAL.lock().await;
    let to = format!("127.0.0.1:{}", serve(panasonic()).await);
    for host in ["authglb.digital.panasonic.com", "accsmart.panasonic.com", "pdpauthglb-a1.guardian.eu.auth0.com"] {
        breezone_server::modules::wasm::redirect_for_tests(host, &to);
    }
    let c = started("panasonic").await;
    let connect = |code: &str| c.call(reqwest::Method::PUT, "/api/accounts/panasonic", Some(json!({"email": "a@example.com", "password": "panasonic-secret", "code": code})));
    for (code, says) in [("", "Panasonic asks for the code"), ("000000", "Panasonic refuses this code")] {
        let (s, v) = connect(code).await;
        assert!(s == StatusCode::BAD_REQUEST && v.to_string().contains(says), "{v}");
    }
    let (s, v) = connect("123456").await;
    assert_eq!((s, v["state"].clone(), v["config"]["devices"].clone()), (StatusCode::OK, json!("ok"), json!(["Salon"])), "{v}");
    let (_, v) = c.call(reqwest::Method::POST, "/api/accounts/panasonic/test", None).await;
    assert_eq!(v["state"], "ok", "without the password: {v}");
    assert!(["panasonic-secret", "panasonic-refresh", "panasonic-access", "SERIAL"].iter().all(|s| !v.to_string().contains(s)), "{v}");
}

#[tokio::test]
async fn sensibo_is_linked_with_its_key() {
    use axum::response::IntoResponse;
    let _serial = SERIAL.lock().await;
    let pods = |uri: axum::http::Uri| async move {
        if uri.query().is_some_and(|q| q.ends_with("apiKey=sensibo-secret")) {
            Json(json!({"status": "success", "result": [{"id": "POD", "room": {"name": "Salon"}}]})).into_response()
        } else {
            (Code::FORBIDDEN, "<html></html>").into_response()
        }
    };
    let to = format!("127.0.0.1:{}", serve(Router::new().route("/api/v2/users/me/pods", get(pods))).await);
    breezone_server::modules::wasm::redirect_for_tests("home.sensibo.com", &to);
    let c = started("sensibo").await;
    let connect = |key: &str| c.call(reqwest::Method::PUT, "/api/accounts/sensibo", Some(json!({"api_key": key})));
    let (s, v) = connect("wrong").await;
    assert!(s == StatusCode::BAD_REQUEST && v.to_string().contains("Sensibo refuses this API key"), "{v}");
    let (s, v) = connect("sensibo-secret").await;
    assert_eq!((s, v["state"].clone(), v["config"]["devices"].clone()), (StatusCode::OK, json!("ok"), json!(["Salon"])), "{v}");
    assert!(["sensibo-secret", "POD"].iter().all(|s| !v.to_string().contains(s)), "{v}");
}

/// Google Nest: where to get the code, then the code traded for the access, which is not shown.
#[tokio::test]
async fn nest_is_linked_with_the_code_of_an_authorisation() {
    let _serial = SERIAL.lock().await;
    let token = |Form(f): Form<std::collections::HashMap<String, String>>| async move {
        assert_eq!((f["code"].as_str(), f["client_secret"].as_str()), ("4/0Abc", "nest-secret"));
        Json(json!({"access_token": "nest-access", "refresh_token": "nest-refresh", "expires_in": 3599}))
    };
    let devices = |headers: axum::http::HeaderMap| async move {
        assert_eq!(headers["authorization"], "Bearer nest-access");
        Json(json!({"devices": [{"name": "enterprises/p-1/devices/t1", "type": "sdm.devices.types.THERMOSTAT", "traits": {"sdm.devices.traits.Info": {"customName": "Couloir"}}}]}))
    };
    let routes = Router::new().route("/oauth2/v4/token", post(token)).route("/v1/enterprises/p-1/devices", get(devices));
    let to = format!("127.0.0.1:{}", serve(routes).await);
    for host in ["www.googleapis.com", "smartdevicemanagement.googleapis.com"] {
        breezone_server::modules::wasm::redirect_for_tests(host, &to);
    }
    let c = started("nest").await;
    let connect =
        |code: &str| c.call(reqwest::Method::PUT, "/api/accounts/nest", Some(json!({"project_id": "p-1", "client_id": "nest-id", "client_secret": "nest-secret", "code": code})));
    let (s, v) = connect("").await;
    assert!(s == StatusCode::BAD_REQUEST && v.to_string().contains("nestservices.google.com/partnerconnections/p-1/auth"), "{v}");
    let (s, v) = connect("https://www.google.com/?code=4%2F0Abc&scope=x").await;
    assert_eq!((s, v["state"].clone(), v["config"]["devices"].clone()), (StatusCode::OK, json!("ok"), json!(["Couloir"])), "{v}");
    assert!(["nest-secret", "nest-access", "nest-refresh", "4%2F0Abc"].iter().all(|s| !v.to_string().contains(s)), "{v}");
}
