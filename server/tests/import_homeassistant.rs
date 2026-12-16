//! Reading the backup of another box (Home Assistant) for the report of an import: in clear or
//! encrypted, as it is sent, without writing anything in Breezone. Every home here is made up.

mod support;

use std::io::Write;

use breezone_server::import::homeassistant::{read, ReadError};
use breezone_server::import::securetar::{self, write};
use reqwest::StatusCode;
use serde_json::{json, Value};

const KEY: &str = "ABCD-EFGH-IJKL-MNOP-QRST-UVWX-YZ12";
/// A secret of an integration: never in a report.
const HUE_SECRET: &str = "made-up-hue-application-key";

fn entry(name: &[u8], data: &[u8]) -> (tar::Header, Vec<u8>) {
    let mut h = tar::Header::new_ustar();
    // Written by hand: `set_path` refuses `..`, which a tricked backup may well hold.
    h.as_old_mut().name[..name.len()].copy_from_slice(name);
    h.set_size(data.len() as u64);
    h.set_mode(0o644);
    h.set_entry_type(tar::EntryType::Regular);
    h.set_cksum();
    (h, data.to_vec())
}

fn tar(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut b = tar::Builder::new(Vec::new());
    for (name, data) in files {
        let (h, data) = entry(name.as_bytes(), data);
        b.append(&h, &data[..]).unwrap();
    }
    b.into_inner().unwrap()
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

fn stored(data: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({"version": 1, "key": "x", "data": data})).unwrap()
}

/// The configuration of a made-up home, its files under `prefix`.
fn config(prefix: &str) -> Vec<u8> {
    let p = |name: &str| format!("{prefix}{name}");
    let device = |id: &str, name: &str, area: Option<&str>, entry: &str, ids: Value| {
        json!({"id": id, "name": name, "name_by_user": null, "area_id": area, "config_entries": [entry], "primary_config_entry": entry,
               "manufacturer": "Acme", "model": "M1", "identifiers": ids, "connections": [["mac", "02:00:00:00:00:01"]], "disabled_by": null, "entry_type": null})
    };
    let mut padding = vec![b'#'; 3 * 1024 * 1024];
    padding.extend(b"\n");
    tar(&[
        (&p(".storage/core.config"), stored(json!({"location_name": "Maison d'essai", "latitude": 0.0}))),
        (
            &p(".storage/core.floor_registry"),
            stored(json!({"floors": [{"floor_id": "up", "name": "Étage", "level": 1}, {"floor_id": "ground", "name": "Rez-de-chaussée", "level": 0}]})),
        ),
        (
            &p(".storage/core.area_registry"),
            stored(
                json!({"areas": [{"id": "salon", "name": "Salon", "floor_id": "ground"}, {"id": "chambre", "name": "Chambre", "floor_id": "up"}, {"id": "garage", "name": "Garage"}]}),
            ),
        ),
        (
            &p(".storage/core.config_entries"),
            stored(json!({"entries": [
                {"entry_id": "e-hue", "domain": "hue", "title": "Pont Hue", "data": {"host": "192.0.2.10", "api_key": HUE_SECRET}, "options": {}},
                {"entry_id": "e-shelly", "domain": "shelly", "title": "Shelly Plug", "data": {"host": "192.0.2.11"}, "options": {}},
                {"entry_id": "e-mqtt", "domain": "mqtt", "title": "MQTT", "data": {"broker": "core-mosquitto", "password": "made-up"}, "options": {}},
                {"entry_id": "e-zha", "domain": "zha", "title": "ZHA", "data": {}, "options": {}},
                {"entry_id": "e-odd", "domain": "made_up_brand", "title": "Une marque inconnue", "data": {}, "options": {}},
                {"entry_id": "e-alone", "domain": "another_made_up", "title": "Sans appareil", "data": {}, "options": {}},
                {"entry_id": "e-sun", "domain": "sun", "title": "Soleil", "data": {}, "options": {}},
                {"entry_id": "e-off", "domain": "shelly", "title": "Désactivée", "data": {}, "options": {}, "disabled_by": "user"}
            ]})),
        ),
        (
            &p(".storage/core.device_registry"),
            stored(json!({"devices": [
                device("d1", "Lampe du salon", Some("salon"), "e-hue", json!([["hue", "made-up-1"]])),
                device("d2", "Lampe de la chambre", Some("chambre"), "e-hue", json!([["hue", "made-up-2"]])),
                device("d3", "Prise du garage", Some("garage"), "e-shelly", json!([["shelly", "made-up-3"]])),
                device("d4", "Capteur de porte", Some("salon"), "e-mqtt", json!([["mqtt", "zigbee2mqtt_0x00000000000000a1"]])),
                device("d5", "Bouton", None, "e-zha", json!([["zha", "00:00:00:00:00:00:00:b2"]])),
                device("d6", "Gadget", Some("chambre"), "e-odd", json!([["made_up_brand", "6"]])),
                {"id": "d7", "name": "Service", "config_entries": ["e-hue"], "entry_type": "service", "identifiers": []},
                {"id": "d8", "name": "Désactivé", "config_entries": ["e-hue"], "disabled_by": "user", "identifiers": []}
            ]})),
        ),
        (
            &p(".storage/core.entity_registry"),
            stored(json!({"entities": [{"entity_id": "light.salon", "device_id": "d1", "original_name": "Lampe"}, {"entity_id": "light.chambre", "device_id": "d2"}]})),
        ),
        (&p("scenes.yaml"), "- id: '1'\n  name: Soirée\n  entities:\n    light.salon:\n      state: 'on'\n    light.chambre:\n      state: 'off'\n".as_bytes().to_vec()),
        (&p("automations.yaml"), "- id: '1'\n  alias: Lumière au coucher\n  trigger: !input trigger\n- id: '2'\n  alias: Arrosage\n  initial_state: false\n".as_bytes().to_vec()),
        (&p("secrets.yaml"), b"wifi: made-up\n".to_vec()),
        // Big, and of no use: gone through, never kept.
        (&p("home-assistant_v2.db"), padding),
        (&p("zigbee2mqtt/configuration.yaml"), b"permit_join: false\n".to_vec()),
        // A path that tries to leave the archive: only compared, never followed.
        (&format!("{prefix}../.storage/core.config"), stored(json!({"location_name": "Piège"}))),
    ])
}

fn meta(protected: bool) -> Vec<u8> {
    serde_json::to_vec(&json!({"slug": "abc", "name": "Sauvegarde", "date": "2026-12-01T10:00:00+00:00", "protected": protected, "compressed": true,
        "homeassistant": {"version": "2026.12.1"}, "addons": [{"slug": "core_mosquitto", "name": "Mosquitto broker"}]}))
    .unwrap()
}

fn backup(inner_name: &str, inner: Vec<u8>, protected: bool) -> Vec<u8> {
    tar(&[(inner_name, inner), ("./backup.json", meta(protected)), ("core_mosquitto.tar.gz", gzip(b"not read"))])
}

fn check_home(home: &breezone_server::import::model::Home) {
    assert_eq!(home.name.as_deref(), Some("Maison d'essai"));
    assert_eq!(home.version.as_deref(), Some("2026.12.1"));
    assert_eq!(home.floors.len(), 2);
    assert_eq!(home.rooms.len(), 3);
    assert_eq!(home.devices.len(), 6, "the services and the disabled ones are left out");
    assert_eq!(home.integrations.len(), 7, "the disabled one is left out");
    assert_eq!(home.scenes.len(), 1);
    assert_eq!(home.scenes[0].entities.len(), 2);
    assert_eq!(home.automations.iter().map(|a| (a.name.as_str(), a.enabled)).collect::<Vec<_>>(), [("Lumière au coucher", true), ("Arrosage", false)]);
    assert_eq!(home.addons[0].name, "Mosquitto broker");
    assert!(home.history && home.zigbee2mqtt_config);
}

#[test]
fn a_backup_in_clear_is_read_with_or_without_the_data_folder_gzipped_or_not() {
    for (name, inner) in [("homeassistant.tar", config("data/")), ("homeassistant.tar.gz", gzip(&config("./"))), ("homeassistant.tar.gz", gzip(&config("")))] {
        let home = read(&backup(name, inner, false)[..], None).unwrap();
        check_home(&home);
        assert!(!home.encrypted);
    }
    // A key given for a backup in clear does no harm.
    assert!(read(&backup("homeassistant.tar", config("data/"), false)[..], Some(KEY)).is_ok());
}

#[test]
fn an_encrypted_backup_is_read_with_its_key_only() {
    let plain = gzip(&config("data/"));
    for (version, sealed) in [("v2", write::v2(&plain, KEY, [7; 16])), ("v3", write::v3(&plain, KEY, [[1; 16], [2; 16], [3; 16]]))] {
        let file = backup("homeassistant.tar.gz", sealed, true);
        let home = read(&file[..], Some(KEY)).unwrap_or_else(|e| panic!("{version}: {e:?}"));
        check_home(&home);
        assert!(home.encrypted, "{version}");
        assert!(matches!(read(&file[..], None), Err(ReadError::KeyNeeded)), "{version}");
        assert!(matches!(read(&file[..], Some("WRONG-KEY")), Err(ReadError::WrongKey)), "{version}");
    }
}

#[test]
fn an_encrypted_v3_backup_over_several_chunks_is_read_whole() {
    // Uncompressed and over 2 MiB of chunks of 1 MiB: the chunks follow one another as they should.
    let plain = config("data/");
    assert!(plain.len() > 2 * securetar::V3_CHUNK);
    let home = read(&backup("homeassistant.tar", write::v3(&plain, KEY, [[4; 16], [5; 16], [6; 16]]), true)[..], Some(KEY)).unwrap();
    check_home(&home);

    // Cut short: refused, not read as if it were whole.
    let mut sealed = write::v3(&plain, KEY, [[4; 16], [5; 16], [6; 16]]);
    sealed.truncate(sealed.len() - securetar::V3_CHUNK / 2);
    assert!(read(&backup("homeassistant.tar", sealed, true)[..], Some(KEY)).is_err());
}

#[test]
fn what_is_not_a_backup_is_refused() {
    assert!(matches!(read(&b"hello, this is not a tar archive at all"[..], None), Err(ReadError::NotABackup | ReadError::Broken(_))));
    assert!(matches!(read(&tar(&[("core_mosquitto.tar.gz", gzip(b"x"))])[..], None), Err(ReadError::NoHomeAssistant)));
    // Encrypted in the first way (no header), which Home Assistant itself no longer reads.
    assert!(matches!(read(&backup("homeassistant.tar.gz", vec![0x42; 4096], true)[..], Some(KEY)), Err(ReadError::TooOld)));
    // A registry over its ceiling.
    let huge = tar(&[("data/.storage/core.device_registry", vec![b' '; 33 * 1024 * 1024])]);
    assert!(matches!(read(&backup("homeassistant.tar", huge, false)[..], None), Err(ReadError::TooBig(name)) if name.contains("device_registry")));
}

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

#[tokio::test]
async fn the_report_comes_to_the_admin_only_without_a_secret_and_writes_nothing() {
    let dir = std::env::temp_dir().join(format!("breezone-import-ha-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = breezone_server::init_state(support::config(&dir)).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state)).await);
    let http = reqwest::Client::new();
    let admin = token(&http, &base, "/api/setup", "admin").await;
    let get = |path: &str, who: &str| http.get(format!("{base}{path}")).bearer_auth(who.to_string());
    let (_, rooms_before) = (0, get("/api/rooms", &admin).send().await.unwrap().text().await.unwrap());
    let devices_before = get("/api/devices", &admin).send().await.unwrap().text().await.unwrap();

    let s = http.post(format!("{base}/api/users")).bearer_auth(&admin).json(&json!({"username": "lea", "password": "motdepasse1", "role": "user"})).send().await.unwrap();
    assert_eq!(s.status(), StatusCode::CREATED);
    let user = token(&http, &base, "/api/auth/login", "lea").await;

    let file = backup("homeassistant.tar.gz", write::v2(&gzip(&config("data/")), KEY, [9; 16]), true);
    let send = |who: &str, key: Option<&str>| {
        let mut r = http.post(format!("{base}/api/import/analyze?source=homeassistant")).bearer_auth(who.to_string()).body(file.clone());
        if let Some(k) = key {
            r = r.header("Breezone-Backup-Key", k);
        }
        r.send()
    };

    // Not for someone who is not an admin.
    assert_eq!(send(&user, Some(KEY)).await.unwrap().status(), StatusCode::FORBIDDEN);

    // Without its key, then with a wrong one: said as such.
    let r = send(&admin, None).await.unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    assert!(r.text().await.unwrap().contains("key_needed"));
    let r = send(&admin, Some("WRONG")).await.unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    assert!(r.text().await.unwrap().contains("wrong_key"));

    let r = send(&admin, Some(KEY)).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let text = r.text().await.unwrap();
    assert!(!text.contains(HUE_SECRET) && !text.contains("made-up-hue") && !text.contains("wifi"), "no secret in the report: {text}");
    let report: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(report["home"]["name"], "Maison d'essai");
    assert_eq!(report["home"]["encrypted"], true);
    assert_eq!(report["floors"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Rez-de-chaussée", "Étage"]);
    let room = |name: &str| report["rooms"].as_array().unwrap().iter().find(|r| r["name"] == name).cloned().unwrap();
    assert_eq!((room("Salon")["floor"].clone(), room("Salon")["devices"].clone()), (json!("Rez-de-chaussée"), json!(2)));
    assert_eq!(room("Garage")["floor"], Value::Null);
    assert_eq!(report["devices"], json!({"total": 6, "taken": 5}));
    let integration = |domain: &str| report["integrations"].as_array().unwrap().iter().find(|i| i["domain"] == domain).cloned();
    let hue = integration("hue").unwrap();
    assert_eq!((hue["devices"].clone(), hue["host"].clone(), hue["module"].clone()), (json!(2), json!("192.0.2.10"), json!("hue")));
    assert!(["ready", "install", "reconnect"].contains(&hue["status"].as_str().unwrap()), "{hue}");
    assert_eq!(integration("mqtt").unwrap()["devices"], 0, "the Zigbee2MQTT devices count for their network");
    assert_eq!(integration("zha").unwrap()["status"], "radio");
    assert_eq!(integration("made_up_brand").unwrap()["status"], "unsupported");
    assert!(integration("another_made_up").is_none(), "unknown and without a device: left out");
    assert!(integration("sun").is_none(), "a tool of the box, not a device");
    assert_eq!(report["radios"], json!({"zigbee2mqtt": 1, "zha": 1, "zwave_js": 0, "matter": 0, "zigbee2mqtt_config": true}));
    assert_eq!(report["scenes"], json!([{"name": "Soirée", "entities": 2}]));
    assert_eq!(report["left"], json!({"history": true, "addons": ["Mosquitto broker"]}));

    // The report again, for its admin only; then forgotten.
    let id = report["id"].as_str().unwrap();
    let again: Value = get(&format!("/api/import/{id}"), &admin).send().await.unwrap().json().await.unwrap();
    assert_eq!(again["devices"], report["devices"]);
    assert_eq!(get(&format!("/api/import/{id}"), &user).send().await.unwrap().status(), StatusCode::FORBIDDEN);

    // Nothing was written in Breezone.
    assert_eq!(get("/api/rooms", &admin).send().await.unwrap().text().await.unwrap(), rooms_before);
    assert_eq!(get("/api/devices", &admin).send().await.unwrap().text().await.unwrap(), devices_before);

    assert_eq!(http.delete(format!("{base}/api/import/{id}")).bearer_auth(&admin).send().await.unwrap().status(), StatusCode::NO_CONTENT);
    assert_eq!(get(&format!("/api/import/{id}"), &admin).send().await.unwrap().status(), StatusCode::NOT_FOUND);
    let _ = std::fs::remove_dir_all(&dir);
}
