//! Reading the backup of another box (Home Assistant) for the report of an import: in clear or
//! encrypted, as it is sent, without writing anything in Breezone. Every home here is made up.

mod support;

use std::io::Write;

use breezone_server::import::homeassistant::read;
use breezone_server::import::securetar::{self, write};
use breezone_server::import::ReadError;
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
    assert_eq!(home.scenes[0].entities, 2);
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
    assert!(matches!(read(&tar(&[("core_mosquitto.tar.gz", gzip(b"x"))])[..], None), Err(ReadError::NoConfiguration)));
    // Encrypted in the first way (no header), which Home Assistant itself no longer reads.
    assert!(matches!(read(&backup("homeassistant.tar.gz", vec![0x42; 4096], true)[..], Some(KEY)), Err(ReadError::TooOld)));
    // A registry over its ceiling.
    let huge = tar(&[("data/.storage/core.device_registry", vec![b' '; 33 * 1024 * 1024])]);
    assert!(matches!(read(&backup("homeassistant.tar", huge, false)[..], None), Err(ReadError::TooBig(name)) if name.contains("device_registry")));
}

/// One server at a time: the modules installed and the backups read are those of the process, and a
/// test that ends removes its folder, with the modules another would still open.
static ONE_SERVER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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
    let _one = ONE_SERVER.lock().await;
    let dir = breezone_server::scratch::dir().join(format!("breezone-import-ha-{}", std::process::id()));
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
    assert_eq!(report["scenes"], json!([{"id": "0", "name": "Soirée", "entities": 2, "actions": 2, "reason": null}]));
    assert!(report["automations"].as_array().unwrap().iter().all(|a| a["reason"]["fr"].is_string()), "{}", report["automations"]);
    // To ask us for: the model, never the title of the integration nor the name of its device.
    assert_eq!(report["missing"]["integrations"], json!([{"domain": "made_up_brand", "devices": 1, "models": ["Acme M1"]}]));
    assert_eq!(report["missing"]["box_version"], "2026.12.1");
    // With what we make figures of: numbers and versions, nothing of the home itself.
    let known = report["missing"]["known"].as_array().unwrap();
    let k = |domain: &str| known.iter().find(|k| k["domain"] == domain).cloned().unwrap();
    assert_eq!((k("hue")["module"].clone(), k("hue")["devices"].clone()), (json!("hue"), json!(2)));
    assert_eq!((k("zigbee2mqtt")["devices"].clone(), k("mqtt")["devices"].clone(), k("zha")["status"].clone()), (json!(1), json!(0), json!("radio")));
    assert!(known.iter().all(|k| k["domain"] != "made_up_brand" && k["domain"] != "sun"), "{known:?}");
    assert_eq!((report["missing"]["totals"]["rooms"].clone(), report["missing"]["totals"]["devices"].clone()), (json!(3), json!(6)));
    let told = report["missing"].to_string();
    for private in ["192.0.2", "Salon", "Pont Hue", "Maison d'essai", "Une marque"] {
        assert!(!told.contains(private), "{private} in {told}");
    }
    assert_eq!(report["left"], json!({"history": true, "addons": ["Mosquitto broker"], "files": []}));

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

/// A Shelly plug and a Hue bridge of two lights, which take the key the box had.
#[cfg(feature = "wasm")]
async fn fake_hardware() -> (u16, u16) {
    use axum::extract::Path;
    use axum::routing::get;
    use axum::{Json, Router};
    let shelly = Router::new()
        .route("/rpc/Shelly.GetDeviceInfo", get(|| async { Json(json!({"id": "shellyplugsg3-0200000000c1", "app": "PlugSG3", "ver": "1.4.4", "gen": 3})) }))
        .route("/rpc/Shelly.GetStatus", get(|| async { Json(json!({"switch:0": {"id": 0, "output": true, "apower": 12.0, "aenergy": {"total": 900.0}}, "sys": {"uptime": 10}})) }));
    let light = |name: &str| json!({"name": name, "type": "Dimmable light", "state": {"on": false, "bri": 254, "reachable": true}});
    let lights = json!({"1": light("Lampe du salon"), "2": light("Lampe de la chambre")});
    let about = json!({"name": "Hue Bridge", "bridgeid": "001788FFFE000001", "modelid": "BSB002", "swversion": "1978688000", "apiversion": "1.78.0"});
    let keyed = |v: Value| {
        get(move |Path(key): Path<String>| {
            let v = if key == HUE_SECRET { v.clone() } else { json!([{"error": {"type": 1}}]) };
            async move { Json(v) }
        })
    };
    let hue = Router::new()
        .route(
            "/api/config",
            get({
                let about = about.clone();
                move || async move { Json(about) }
            }),
        )
        .route("/api/{key}/config", keyed(about))
        .route("/api/{key}/lights", keyed(lights))
        .route("/api/{key}/groups", keyed(json!({})))
        .route("/api/{key}/scenes", keyed(json!({})));
    (serve(shelly).await, serve(hue).await)
}

/// One whole, one in part, one not at all.
#[cfg(feature = "wasm")]
const SCENES: &str = "
- {id: '1', name: Soir, entities: {light.salon: {state: 'on', brightness: 128}, light.chambre: 'off'}}
- {id: '2', name: Nuit, entities: {light.salon: 'off', input_boolean.nuit: 'on'}}
- {id: '3', name: Vide, entities: {}}
";

/// Understood, starting a scene, never chosen, of a device that has not come, with a template.
#[cfg(feature = "wasm")]
const AUTOMATIONS: &str = "
- alias: Lumière au coucher
  triggers: [{trigger: sun, event: sunset, offset: '-00:30:00'}]
  conditions: [{condition: state, entity_id: light.chambre, state: 'off'}]
  actions: [{action: light.turn_on, target: {entity_id: light.salon}, data: {brightness_pct: 40}}, {delay: '00:01:00'}, {action: switch.turn_on, target: {entity_id: switch.congelateur}}]
- alias: Le soir
  triggers: [{trigger: time, at: '22:00:00'}]
  actions: [{action: scene.turn_on, target: {entity_id: scene.soir}}]
- alias: Pas choisie
  triggers: [{trigger: time, at: '23:00:00'}]
  actions: [{scene: scene.soir}]
- alias: Bouton pressé
  triggers: [{trigger: state, entity_id: binary_sensor.bouton, to: 'on'}]
  actions: [{action: light.turn_off, target: {entity_id: light.salon}}]
- alias: Avec un modèle
  triggers: [{trigger: time, at: '08:00:00'}]
  actions: [{action: notify.x, data: {message: '{{ made_up }}'}}]
";

/// The home of `config`, its hardware on this machine, some of it named by its user.
#[cfg(feature = "wasm")]
fn reachable_home(shelly: u16, hue: u16, airzone: u16) -> Vec<u8> {
    let device = |id: &str, name: &str, by_user: Option<&str>, area: Option<&str>, entry: &str, ids: Value| json!({"id": id, "name": name, "name_by_user": by_user, "area_id": area, "config_entries": [entry], "identifiers": ids, "connections": []});
    tar(&[
        ("data/.storage/core.config", stored(json!({"location_name": "Maison d'essai"}))),
        (
            "data/.storage/core.area_registry",
            stored(json!({"areas": [{"id": "salon", "name": "Salon"}, {"id": "chambre", "name": "Chambre"}, {"id": "garage", "name": "Garage"}, {"id": "cave", "name": "Cave"}]})),
        ),
        (
            "data/.storage/core.config_entries",
            stored(json!({"entries": [
                {"entry_id": "e-hue", "domain": "hue", "title": "Pont Hue", "data": {"host": format!("127.0.0.1:{hue}"), "api_key": HUE_SECRET}},
                {"entry_id": "e-shelly", "domain": "shelly", "title": "Prise", "data": {"host": "127.0.0.1", "port": shelly}},
                {"entry_id": "e-mqtt", "domain": "mqtt", "title": "MQTT", "data": {"broker": "core-mosquitto", "password": "made-up-password"}},
                {"entry_id": "e-netatmo", "domain": "netatmo", "title": "Netatmo", "data": {"token": {"access_token": "made-up-token"}}},
                {"entry_id": "e-ics", "domain": "remote_calendar", "title": "Famille", "data": {"url": "https://calendar.example/private-made-up/basic.ics"}},
                {"entry_id": "e-zha", "domain": "zha", "title": "ZHA", "data": {}},
                {"entry_id": "e-airzone", "domain": "airzone", "title": "Airzone", "data": {"host": "127.0.0.1", "port": airzone, "id": 0}},
                {"entry_id": "e-cloud", "domain": "airzone_cloud", "title": "lea@example.org", "data": {"username": "lea@example.org", "password": "made-up-password"}},
                {"entry_id": "e-dismissed", "domain": "cast", "title": "Google Cast", "data": {}, "source": "ignore"}
            ]})),
        ),
        (
            "data/.storage/core.device_registry",
            stored(json!({"devices": [
                device("d0", "Hue Bridge", None, None, "e-hue", json!([["hue", "001788FFFE000001"]])),
                device("d1", "Lampe du salon", None, Some("salon"), "e-hue", json!([["hue", "made-up-1"]])),
                device("d2", "Lampe de la chambre", None, None, "e-hue", json!([["hue", "made-up-2"]])),
                device("d3", "shellyplugsg3-0200000000c1", Some("Congélateur"), Some("garage"), "e-shelly", json!([["shelly", "0200000000C1"]])),
                device("d5", "Bouton", None, None, "e-zha", json!([["zha", "00:00:00:00:00:00:00:b2"]]))
            ]})),
        ),
        // Its room is given to its entity only.
        (
            "data/.storage/core.entity_registry",
            stored(json!({"entities": [
                {"entity_id": "light.salon", "device_id": "d1", "unique_id": "l1"},
                {"entity_id": "light.chambre", "device_id": "d2", "area_id": "chambre", "unique_id": "l2"},
                {"entity_id": "switch.congelateur", "device_id": "d3", "unique_id": "0200000000C1-switch:0"},
                {"entity_id": "binary_sensor.bouton", "device_id": "d5", "unique_id": "b"}
            ]})),
        ),
        ("data/scenes.yaml", SCENES.as_bytes().to_vec()),
        ("data/automations.yaml", AUTOMATIONS.as_bytes().to_vec()),
    ])
}

#[cfg(feature = "wasm")]
#[tokio::test]
async fn an_import_adds_the_rooms_the_integrations_and_puts_each_device_in_its_room() {
    let _one = ONE_SERVER.lock().await;
    use std::time::Duration;
    let dir = breezone_server::scratch::dir().join(format!("breezone-import-run-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = breezone_server::init_state(support::config(&dir)).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state.clone())).await);
    let http = reqwest::Client::new();
    let admin = token(&http, &base, "/api/setup", "admin").await;
    let call = |method: &str, path: &str, who: &str, body: Option<Value>| {
        let r = http.request(method.parse().unwrap(), format!("{base}{path}")).bearer_auth(who.to_string());
        let r = if let Some(b) = body { r.json(&b) } else { r };
        async move {
            let r = r.send().await.unwrap();
            let status = r.status();
            let text = r.text().await.unwrap();
            (status, serde_json::from_str::<Value>(&text).unwrap_or(Value::Null), text)
        }
    };
    assert_eq!(call("POST", "/api/users", &admin, Some(json!({"username": "lea", "password": "motdepasse1", "role": "user"}))).await.0, StatusCode::CREATED);
    let user = token(&http, &base, "/api/auth/login", "lea").await;
    assert_eq!(call("GET", "/api/import/last", &admin, None).await.1, Value::Null, "no import yet");

    // What this home has already: a room, and a light of another bridge with a name of the box.
    let salon = call("POST", "/api/rooms", &admin, Some(json!({"name": "salon"}))).await.1["id"].as_i64().unwrap();
    let (shelly, hue) = fake_hardware().await;
    let (other, _) = fake_hardware().await;
    let zones = std::sync::Arc::new(std::sync::Mutex::new(breezone_server::mock::preset("maison")));
    let airzone = serve(breezone_server::mock::router(zones)).await;
    let (s, mine, _) = call("POST", "/api/sources", &admin, Some(json!({"driver": "shelly", "name": "Congélateur", "config": {"host": format!("localhost:{other}")}}))).await;
    assert_eq!(s, StatusCode::CREATED, "{mine}");
    let list = |v: &Value, source: i64| -> Vec<Value> { v.as_array().unwrap().iter().filter(|d| d["source_id"] == source).cloned().collect() };
    let mine_before = list(&call("GET", "/api/devices", &admin, None).await.1, mine["id"].as_i64().unwrap());
    assert!(!mine_before.is_empty());

    // A room of what another Breezone server shares, which has the name of one of the box.
    let db = &state.db;
    let node = breezone_server::db::insert_source(db, breezone_server::node_devices::NODE_DRIVER, "Bureau", "{}").await.unwrap();
    let theirs = breezone_server::db::insert_room(db, "garage", 9).await.unwrap().id;
    sqlx::query("INSERT INTO devices (source, source_ref, kind, room_id, position, created_at, source_id) VALUES ('driver', 'node-lamp', 'light', ?, 0, 0, ?)")
        .bind(theirs)
        .bind(node)
        .execute(db)
        .await
        .unwrap();

    let file = backup("homeassistant.tar", reachable_home(shelly, hue, airzone), false);
    let analyze = || async {
        let r = http.post(format!("{base}/api/import/analyze?source=homeassistant")).bearer_auth(&admin).body(file.clone()).send().await.unwrap();
        let text = r.text().await.unwrap();
        assert!(!text.contains(HUE_SECRET) && !text.contains("made-up-password") && !text.contains("made-up-token") && !text.contains("private-made-up"), "{text}");
        serde_json::from_str::<Value>(&text).unwrap()
    };
    let report = analyze().await;
    let of = |domain: &str| report["integrations"].as_array().unwrap().iter().find(|i| i["domain"] == domain).cloned().unwrap();
    assert_eq!((of("hue")["status"].clone(), of("hue")["need"].clone()), (json!("ready"), Value::Null));
    assert_eq!((of("mqtt")["status"].clone(), of("mqtt")["need"].clone()), (json!("reconnect"), json!("address")), "a broker inside the box");
    assert_eq!((of("netatmo")["status"].clone(), of("netatmo")["need"].clone()), (json!("reconnect"), json!("account")));

    assert_eq!((of("airzone")["status"].clone(), of("airzone")["module"].clone()), (json!("ready"), json!("airzone")));
    assert_eq!((of("airzone_cloud")["status"].clone(), of("airzone_cloud")["need"].clone()), (json!("reconnect"), json!("account")));
    assert!(report["integrations"].as_array().unwrap().iter().all(|i| i["domain"] != "cast"), "found by the box and dismissed there");

    let id = report["id"].as_str().unwrap().to_string();
    let choice = json!({
        "rooms": [{"id": "salon", "name": "Salon"}, {"id": "chambre", "name": "Étage · Chambre"}, {"id": "garage", "name": "Garage"}],
        "integrations": ["e-hue", "e-shelly", "e-mqtt", "e-airzone"],
        "scenes": ["0", "1"],
        "automations": ["0", "1", "3"]
    });
    assert_eq!(report["scenes"].as_array().unwrap().iter().map(|s| s["actions"].as_i64().unwrap()).collect::<Vec<_>>(), [2, 1, 0]);
    assert_eq!(report["automations"].as_array().unwrap().iter().map(|a| a["reason"].is_null()).collect::<Vec<_>>(), [true, true, true, true, false]);
    // This home already has a routine of its own of another name: it stays as it is.
    let lea = call(
        "POST",
        "/api/routines",
        &admin,
        Some(json!({"name": "À moi", "actions": [{"device_id": mine_before[0]["id"], "trait": "switch.relay", "action": "set", "params": {"on": false}}]})),
    )
    .await;
    assert_eq!(lea.0, StatusCode::CREATED, "{}", lea.2);
    let run = format!("/api/import/{id}/run");
    assert_eq!(call("POST", &run, &user, Some(choice.clone())).await.0, StatusCode::FORBIDDEN);
    assert_eq!(call("POST", &run, &admin, Some(json!({"rooms": [{"id": "nowhere", "name": "X"}]}))).await.0, StatusCode::BAD_REQUEST);
    let (s, begun, _) = call("POST", &run, &admin, Some(choice.clone())).await;
    assert_eq!((s, begun["running"].clone()), (StatusCode::ACCEPTED, json!(true)), "{begun}");
    let ended = || async {
        for _ in 0..600 {
            let (_, v, text) = call("GET", "/api/import/last", &admin, None).await;
            if v["running"] == false {
                assert!(!text.contains(HUE_SECRET) && !text.contains("made-up-password") && !text.contains("made-up-token"), "{text}");
                return v;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("the import does not end");
    };
    let done = ended().await;
    assert_eq!(done["interrupted"], false, "{done}");
    assert_eq!(done["rooms"], json!({"created": 2, "merged": 1}));
    assert_eq!(done["integrations"], json!({"total": 4, "done": 4}));
    assert_eq!(done["silent"], json!([]), "{done}");
    // What was read is forgotten with its secrets.
    assert_eq!(call("GET", &format!("/api/import/{id}"), &admin, None).await.0, StatusCode::NOT_FOUND);

    let rooms = call("GET", "/api/rooms", &admin, None).await.1;
    let room = |name: &str| rooms.as_array().unwrap().iter().find(|r| r["name"] == name).map(|r| r["id"].as_i64().unwrap());
    assert_eq!(rooms.as_array().unwrap().len(), 4, "the room of the same name is the same: {rooms}");
    assert_ne!(room("Garage"), Some(theirs), "not that of another server");
    assert_eq!(room("salon"), Some(salon));
    let sources = call("GET", "/api/sources", &admin, None).await.1;
    let source = |name: &str| sources.as_array().unwrap().iter().find(|s| s["name"] == name).unwrap()["id"].as_i64().unwrap();
    let devices = call("GET", "/api/devices", &admin, None).await.1;
    let lamps = list(&devices, source("Pont Hue"));
    let at = |name: &str| lamps.iter().find(|d| d["name"] == name).unwrap_or_else(|| panic!("{lamps:?}"))["room_id"].as_i64();
    assert_eq!((at("Lampe du salon"), at("Lampe de la chambre")), (Some(salon), room("Étage · Chambre")));
    let plug = list(&devices, source("Prise"));
    assert!(!plug.is_empty() && plug.iter().all(|d| d["room_id"].as_i64() == room("Garage")), "{plug:?}");
    assert!(plug.len() > 1 || plug[0]["name"] == "Congélateur", "{plug:?}");
    // Nothing else is touched, even what looks the same.
    let mine_after = list(&devices, mine["id"].as_i64().unwrap());
    let kept = |l: &[Value]| l.iter().map(|d| (d["name"].clone(), d["room_id"].clone())).collect::<Vec<_>>();
    assert_eq!(kept(&mine_before), kept(&mine_after));

    // The home without a WebServer took that of the box, under the name it had.
    let homes = || async { call("GET", "/api/installations", &admin, None).await.1.as_array().unwrap().iter().map(|i| (i["name"].clone(), i["port"].clone())).collect::<Vec<_>>() };
    assert_eq!(homes().await, [(json!("Maison"), json!(airzone))]);

    // What is left to do, ticked off by hand.
    let task = |v: &Value, key: &str| v["tasks"].as_array().unwrap().iter().find(|t| t["key"] == key).cloned();
    assert_eq!(task(&done, "integration:e-mqtt").unwrap()["kind"], "address");
    assert_eq!(task(&done, "integration:e-netatmo").unwrap()["kind"], "account", "told though not chosen: {done}");
    let cloud = task(&done, "integration:e-cloud").unwrap();
    assert_eq!((cloud["kind"].clone(), cloud["title"].clone()), (json!("account"), json!("Airzone Cloud")), "never the e-mail of the account");
    assert!(task(&done, "integration:e-airzone").is_none(), "nothing left to do for it");
    assert!(task(&done, "integration:e-ics").is_none(), "it could be taken, and was not chosen");
    assert_eq!(task(&done, "radio:zha").unwrap()["names"], json!(["Bouton"]));

    // The scenes are routines, the automations are there and off; the rest is told, with its reason.
    let named = |v: &Value| v.as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let notes = |v: &Value, key: &str| named(&task(v, key).unwrap()["notes"]);
    assert_eq!((done["routines"].clone(), done["automations"].clone(), done["pending"].clone()), (json!(2), json!(2), json!(["Bouton pressé"])), "{done}");
    assert_eq!((notes(&done, "scenes"), notes(&done, "automations")), (vec!["Vide".into(), "Nuit".into()], vec!["Avec un modèle".into()]), "{done}");
    assert_eq!(task(&done, "automations").unwrap()["names"], json!(["Lumière au coucher", "Le soir"]));
    let hue_version = breezone_server::modules::manifest("hue").unwrap().version.clone();
    assert_eq!(done["missing"]["known"].as_array().unwrap().iter().find(|k| k["domain"] == "hue").unwrap()["version"], json!(hue_version));
    assert_eq!(done["missing"]["integrations"], json!([]), "all of them have a module or a radio network");
    let id_of = |name: &str| lamps.iter().find(|d| d["name"] == name).unwrap()["id"].clone();
    let (salon_lamp, chambre_lamp) = (id_of("Lampe du salon"), id_of("Lampe de la chambre"));
    let routines = call("GET", "/api/routines", &admin, None).await.1;
    let routine = |name: &str| routines.as_array().unwrap().iter().find(|r| r["name"] == name).cloned().unwrap_or_else(|| panic!("{routines}"));
    let set = |d: &Value, params: Value| json!({"device_id": d, "trait": "light", "action": "set", "params": params});
    let mut soir = routine("Soir")["actions"].as_array().unwrap().clone();
    soir.sort_by_key(|a| a["device_id"] != salon_lamp);
    assert_eq!(soir, [set(&salon_lamp, json!({"on": true, "brightness": 50})), set(&chambre_lamp, json!({"on": false}))]);
    assert_eq!(routine("Nuit")["actions"], json!([set(&salon_lamp, json!({"on": false}))]));
    let automations = call("GET", "/api/automations", &admin, None).await.1;
    assert_eq!(automations.as_array().unwrap().len(), 2, "{automations}");
    assert!(automations.as_array().unwrap().iter().all(|a| a["enabled"] == false), "{automations}");
    let rule = |name: &str| automations.as_array().unwrap().iter().find(|a| a["name"] == name).cloned().unwrap();
    let dusk = rule("Lumière au coucher");
    assert_eq!(dusk["triggers"][0]["offset_minutes"], -30, "{dusk}");
    assert_eq!((dusk["conditions"][0]["device_id"].clone(), dusk["conditions"][0]["value"].clone()), (chambre_lamp, json!(false)), "{dusk}");
    let relay = plug.iter().find(|d| d["traits"].to_string().contains("switch.relay")).unwrap();
    assert_eq!(
        (dusk["actions"][0]["device_id"].clone(), dusk["actions"][1]["seconds"].clone(), dusk["actions"][2]["device_id"].clone()),
        (salon_lamp, json!(60), relay["id"].clone()),
        "not the plug of the other bridge: {dusk}"
    );
    assert_eq!(rule("Le soir")["actions"][0]["routine_id"], routine("Soir")["id"]);
    assert_eq!(call("PUT", "/api/import/last/tasks/radio:zha", &user, Some(json!({"done": true}))).await.0, StatusCode::FORBIDDEN);
    assert_eq!(call("PUT", "/api/import/last/tasks/nothing", &admin, Some(json!({"done": true}))).await.0, StatusCode::NOT_FOUND);
    assert_eq!(task(&call("PUT", "/api/import/last/tasks/radio:zha", &admin, Some(json!({"done": true}))).await.1, "radio:zha").unwrap()["done"], true);
    assert_eq!(call("GET", "/api/import/last", &user, None).await.0, StatusCode::FORBIDDEN);

    // A second time: nothing twice, and a device moved since stays where it was put.
    let lamp = lamps.iter().find(|d| d["name"] == "Lampe du salon").unwrap()["id"].as_i64().unwrap();
    let (s, _, t) = call("PUT", &format!("/api/devices/{lamp}"), &admin, Some(json!({"room_id": null}))).await;
    assert!(s.is_success(), "{s} {t}");
    let again = analyze().await["id"].as_str().unwrap().to_string();
    assert_eq!(call("POST", &format!("/api/import/{again}/run"), &admin, Some(choice)).await.0, StatusCode::ACCEPTED);
    let done = ended().await;
    assert_eq!((done["rooms"].clone(), done["already"].clone()), (json!({"created": 0, "merged": 3}), json!(3)), "{done}");
    assert_eq!(homes().await.len(), 1, "its WebServer is known");
    assert_eq!(call("GET", "/api/sources", &admin, None).await.1.as_array().unwrap().len(), sources.as_array().unwrap().len());
    let devices = call("GET", "/api/devices", &admin, None).await.1;
    assert_eq!(devices.as_array().unwrap().iter().find(|d| d["id"] == lamp).unwrap()["room_id"], Value::Null);
    // Nor the routines and the automations, found the same by the devices already here.
    assert_eq!((done["routines"].clone(), done["automations"].clone()), (json!(0), json!(0)), "{done}");
    assert_eq!((notes(&done, "scenes"), notes(&done, "automations")), (vec!["Vide".into(), "Nuit".into()], vec!["Avec un modèle".into()]), "{done}");
    assert_eq!(call("GET", "/api/routines", &admin, None).await.1.as_array().unwrap().len(), 3);
    assert_eq!(call("GET", "/api/automations", &admin, None).await.1.as_array().unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_report_and_the_import_tell_which_radio_container_is_missing() {
    let _one = ONE_SERVER.lock().await;
    let dir = breezone_server::scratch::dir().join(format!("breezone-import-radio-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let shared = dir.join("radio-setup");
    // Read by this server alone: the others run before or after it.
    for (name, folder) in [("ZIGBEE", "zigbee"), ("ZWAVE", "zwave"), ("THREAD", "thread")] {
        std::fs::create_dir_all(shared.join(folder)).unwrap();
        std::env::set_var(format!("BREEZONE_{name}_SETUP"), shared.join(folder));
    }
    let state = breezone_server::init_state(support::config(&dir.join("data"))).await.unwrap();
    let base = format!("http://127.0.0.1:{}", serve(breezone_server::app(state.clone())).await);
    let http = reqwest::Client::new();
    let admin = token(&http, &base, "/api/setup", "admin").await;
    let home = |domains: &[&str]| {
        let entries: Vec<Value> = domains.iter().map(|d| json!({"entry_id": d, "domain": d, "title": d, "data": {}})).collect();
        let devices: Vec<Value> = domains
            .iter()
            .map(|d| json!({"id": d, "name": d, "name_by_user": null, "area_id": null, "config_entries": [d], "identifiers": [[d, "made-up"]], "connections": []}))
            .collect();
        let files = tar(&[
            ("data/.storage/core.config", stored(json!({"location_name": "Maison d'essai"}))),
            ("data/.storage/core.config_entries", stored(json!({"entries": entries}))),
            ("data/.storage/core.device_registry", stored(json!({"devices": devices}))),
        ]);
        backup("homeassistant.tar", files, false)
    };
    let analyze = |file: Vec<u8>| {
        let r = http.post(format!("{base}/api/import/analyze?source=homeassistant")).bearer_auth(&admin).body(file).send();
        async move { r.await.unwrap().json::<Value>().await.unwrap() }
    };
    let get = |path: String| {
        let r = http.get(format!("{base}{path}")).bearer_auth(&admin).send();
        async move { r.await.unwrap().json::<Value>().await.unwrap() }
    };

    // Nothing is said of what the home has no use for.
    assert_eq!(analyze(home(&["zha"])).await["containers"], json!({"zigbee": "missing", "zwave": null, "matter": null, "thread": null}));

    let report = analyze(home(&["zha", "zwave_js", "matter"])).await;
    assert_eq!(report["containers"], json!({"zigbee": "missing", "zwave": "missing", "matter": "missing", "thread": "missing"}));

    // The containers started since: the same report tells it.
    let again = format!("/api/import/{}", report["id"].as_str().unwrap());
    for folder in ["zigbee", "zwave", "thread"] {
        std::fs::write(shared.join(folder).join("ready"), "").unwrap();
    }
    assert_eq!(get(again.clone()).await["containers"], json!({"zigbee": "waiting", "zwave": "waiting", "matter": "waiting", "thread": "ready"}));

    // Set up.
    std::fs::write(shared.join("zwave/configured"), "").unwrap();
    for module in ["zigbee2mqtt", "matter"] {
        breezone_server::db::insert_source(&state.db, module, module, "{}").await.unwrap();
    }
    let ready = json!({"zigbee": "ready", "zwave": "ready", "matter": "ready", "thread": "ready"});
    assert_eq!(get(again.clone()).await["containers"], ready);

    // With what is left to do too, until it is done.
    let s = http.post(format!("{base}{again}/run")).bearer_auth(&admin).json(&json!({})).send().await.unwrap().status();
    assert_eq!(s, StatusCode::ACCEPTED);
    let mut last = Value::Null;
    for _ in 0..100 {
        last = get("/api/import/last".into()).await;
        if last["running"] == false {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!((&last["running"], &last["containers"]), (&json!(false), &ready), "{last}");
    let v: Value = http.put(format!("{base}/api/import/last/tasks/radio:zwave_js")).bearer_auth(&admin).json(&json!({"done": true})).send().await.unwrap().json().await.unwrap();
    assert_eq!(v["containers"]["zwave"], Value::Null, "{v}");

    for name in ["ZIGBEE", "ZWAVE", "THREAD"] {
        std::env::remove_var(format!("BREEZONE_{name}_SETUP"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
