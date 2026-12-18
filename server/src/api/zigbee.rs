//! Turning Zigbee on from the settings. Zigbee2MQTT runs in a container of its own and waits:
//! Breezone leaves it a request (which coordinator) in a folder they share, and the container
//! writes its own configuration, with the key of the Zigbee network that Breezone never sees.

use crate::auth::AdminUser;
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::extract::State;
use axum::Json;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// What network coordinators announce themselves as.
const SERVICES: [&str; 3] = ["_slzb-06._tcp", "_zigstar_gw._tcp", "_zigbee-coordinator._tcp"];

fn folder() -> PathBuf {
    std::env::var_os("BREEZONE_ZIGBEE_SETUP").map(PathBuf::from).unwrap_or_else(|| "/radio-setup/zigbee".into())
}

/// Where Breezone reaches the container.
fn address() -> String {
    std::env::var("BREEZONE_ZIGBEE_HOST").unwrap_or_else(|_| "zigbee:8080".into())
}

/// The port of Zigbee when the radio container is published on this machine (`127.0.0.1:8088`,
/// Breezone on the host network).
pub fn local_port() -> Option<u16> {
    port_on_this_machine(&address())
}

fn port_on_this_machine(address: &str) -> Option<u16> {
    let (host, port) = address.rsplit_once(':')?;
    matches!(host, "127.0.0.1" | "localhost" | "[::1]").then(|| port.parse().ok()).flatten()
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Coordinator {
    name: String,
    /// `host:port` of its Zigbee socket.
    address: String,
    /// Its radio chip, when the adapter says it (`CC2652P7`).
    #[serde(skip_serializing_if = "Option::is_none")]
    chip: Option<String>,
    /// The Zigbee2MQTT adapter its chip needs (`zstack`, `ember`), when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    adapter: Option<String>,
    /// The one to pick first.
    recommended: bool,
}

/// The adapters Zigbee2MQTT knows (its `serial.adapter`), the only ones a request may name.
const ADAPTERS: [&str; 5] = ["zstack", "ember", "zboss", "zigate", "deconz"];

/// The Zigbee2MQTT adapter of a radio chip: Texas Instruments speak Z-Stack, Silicon Labs EmberZNet.
fn adapter_of_chip(chip: &str) -> Option<&'static str> {
    let c = chip.to_ascii_uppercase();
    if c.starts_with("CC") {
        Some("zstack")
    } else if c.starts_with("EFR32") || c.starts_with("MGM") {
        Some("ember")
    } else {
        None
    }
}

/// The Zigbee2MQTT adapter of an announced `radio_type` (`znp`, `ezsp`).
fn adapter_of_radio_type(radio_type: &str) -> Option<&'static str> {
    match radio_type.to_ascii_lowercase().as_str() {
        "znp" => Some("zstack"),
        "ezsp" => Some("ember"),
        _ => None,
    }
}

/// The radios of an SMLIGHT adapter set as Zigbee coordinators, from its `/ha_info`: radio N on
/// port 6638 + 1000 × N.
fn coordinators_of_smlight(host: &str, name: &str, info: &serde_json::Value) -> Vec<Coordinator> {
    let info = &info["Info"];
    let radios = match info["radios"].as_array() {
        Some(r) if !r.is_empty() => r.clone(),
        // Before 2.5: one radio, at the top.
        _ => vec![serde_json::json!({"chip_index": 0, "zb_hw": info["zb_hw"], "zb_type": info["zb_type"]})],
    };
    let model = info["model"].as_str().unwrap_or(name);
    radios
        .iter()
        .enumerate()
        .filter(|(_, r)| r["zb_type"].as_i64() == Some(0))
        .map(|(i, r)| {
            let index = r["chip_index"].as_u64().unwrap_or(i as u64);
            let chip = r["zb_hw"].as_str().filter(|c| !c.is_empty()).map(str::to_string);
            let adapter = chip.as_deref().and_then(adapter_of_chip).map(str::to_string);
            let name = match &chip {
                Some(c) => format!("{model} · {c}"),
                None => model.to_string(),
            };
            Coordinator { name, address: format!("{host}:{}", 6638 + 1000 * index), chip, adapter, recommended: false }
        })
        .collect()
}

/// The first Texas Instruments radio is the one to pick (Z-Stack is the stack Zigbee2MQTT knows
/// best), else the first one.
fn recommend(list: &mut [Coordinator]) {
    let pick = list.iter().position(|c| c.adapter.as_deref() == Some("zstack")).unwrap_or(0);
    if let Some(c) = list.get_mut(pick) {
        c.recommended = true;
    }
}

/// An address to ask for coordinators: its name, and its port and `radio_type` when it announced itself.
struct Candidate {
    host: String,
    name: String,
    announced: Option<(u16, Option<String>)>,
}

/// The coordinators on the network: those that announce themselves, and the radio adapters
/// already added (an announcement may not reach a container), each radio of an adapter on its own.
async fn coordinators(db: &crate::db::Db) -> Vec<Coordinator> {
    let found = crate::mdns::browse(&SERVICES, Duration::from_secs(3), &[]).await;
    let mut hosts: Vec<Candidate> =
        found.into_iter().map(|s| Candidate { host: s.ip.to_string(), name: s.name, announced: Some((s.port, s.txt.get("radio_type").cloned())) }).collect();
    // The sources that provide a radio adapter, whatever their module.
    let adapters: std::collections::HashSet<i64> =
        crate::db::list_devices(db).await.unwrap_or_default().into_iter().filter(|d| d.kind == "radio.adapter").filter_map(|d| d.source_id).collect();
    for source in crate::db::list_sources(db).await.unwrap_or_default().into_iter().filter(|s| adapters.contains(&s.id)) {
        let config: serde_json::Value = serde_json::from_str(&source.config).unwrap_or_default();
        if let Some(h) = config["host"].as_str().map(str::trim).filter(|h| fits(h) && !h.contains(':')) {
            if !hosts.iter().any(|c| c.host == h) {
                hosts.push(Candidate { host: h.to_string(), name: source.name, announced: None });
            }
        }
    }
    let Ok(http) = reqwest::Client::builder().timeout(Duration::from_secs(2)).redirect(reqwest::redirect::Policy::none()).build() else { return vec![] };
    let mut list = vec![];
    for Candidate { host, name, announced } in hosts {
        let info = match http.get(format!("http://{host}/ha_info")).send().await {
            Ok(r) if r.status().is_success() => r.json::<serde_json::Value>().await.ok(),
            _ => None,
        };
        let radios = info.as_ref().map(|i| coordinators_of_smlight(&host, &name, i)).unwrap_or_default();
        if !radios.is_empty() {
            list.extend(radios);
        } else if let Some((port, radio_type)) = announced {
            // Not an SMLIGHT adapter, or behind a password: as it announces itself.
            let port = if port == 0 { 6638 } else { port };
            let adapter = radio_type.as_deref().and_then(adapter_of_radio_type).map(str::to_string);
            list.push(Coordinator { name, address: format!("{host}:{port}"), chip: None, adapter, recommended: false });
        }
    }
    list.sort_by(|a, b| a.address.cmp(&b.address));
    list.dedup_by(|a, b| a.address == b.address);
    recommend(&mut list);
    list
}

/// How long Zigbee2MQTT may take to answer after the container starts it: it reaches its
/// coordinator and, the first time, forms the network (about 40 s on an SLZB).
const STARTING_FOR: std::time::Duration = std::time::Duration::from_secs(120);

#[derive(Serialize)]
pub struct Setup {
    /// The radio container is there and shares its folder.
    available: bool,
    /// It already has a configuration (its own, or a request it took).
    configured: bool,
    host: String,
    /// The token of the request left by Breezone, to add the module with.
    token: Option<String>,
    /// The coordinator's address in the configuration, when it is on the network.
    coordinator: Option<String>,
    /// A new address waits for the container to take it.
    moving: bool,
    /// Zigbee2MQTT is starting: a request waits for the container, or it started a moment ago (it
    /// reaches its coordinator, and forms the network the first time, before answering).
    starting: bool,
    coordinators: Vec<Coordinator>,
}

fn token_of(request: &str) -> Option<String> {
    value_of(request, "TOKEN=")
}

fn value_of(file: &str, key: &str) -> Option<String> {
    file.lines().find_map(|l| l.strip_prefix(key)).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string)
}

/// An address the container takes: letters, digits, dots, dashes and a port.
fn fits(coordinator: &str) -> bool {
    !coordinator.is_empty() && coordinator.len() <= 253 && !coordinator.starts_with(':') && coordinator.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
}

/// Written apart then renamed: the container never reads half of it.
fn write_whole(dir: &std::path::Path, name: &str, text: &str) -> ApiResult<()> {
    let partial = dir.join(format!("{name}.new"));
    std::fs::write(&partial, text).and_then(|()| std::fs::rename(&partial, dir.join(name))).map_err(|e| ApiError::conflict(format!("cannot write the request: {e}")))
}

async fn setup(search: Option<&crate::db::Db>) -> Setup {
    let dir = folder();
    let available = dir.join("ready").exists();
    let token = std::fs::read_to_string(dir.join("request")).ok().as_deref().and_then(token_of);
    let configured = dir.join("configured").exists();
    let coordinator = std::fs::read_to_string(dir.join("coordinator")).ok().as_deref().and_then(|f| value_of(f, "COORDINATOR="));
    let moving = dir.join("move").exists();
    let requested = dir.join("request").exists() && !configured;
    let since_start = std::fs::metadata(dir.join("configured")).and_then(|m| m.modified()).ok().and_then(|at| at.elapsed().ok());
    let starting = available && (requested || since_start.is_some_and(|s| s < STARTING_FOR));
    let coordinators = match search {
        Some(db) if available && !configured => coordinators(db).await,
        _ => vec![],
    };
    Setup { available, configured, host: address(), token, coordinator, moving, starting, coordinators }
}

pub async fn get(_admin: AdminUser, State(state): State<AppState>) -> Json<Setup> {
    Json(setup(Some(&state.db)).await)
}

#[derive(Deserialize)]
pub struct Request {
    /// Address of the coordinator, with its port if not 6638.
    coordinator: String,
    #[serde(default)]
    channel: Option<u8>,
    /// The Zigbee2MQTT adapter of its chip (`zstack` unless given).
    #[serde(default)]
    adapter: Option<String>,
}

/// The request as the container reads it; `None` when the address, the channel or the adapter is not one.
fn request_file(coordinator: &str, channel: u8, adapter: Option<&str>, token: &str) -> Option<String> {
    let coordinator = coordinator.trim();
    let adapter = adapter.map(str::trim).filter(|a| !a.is_empty()).unwrap_or("zstack");
    (fits(coordinator) && (11..=26).contains(&channel) && ADAPTERS.contains(&adapter))
        .then(|| format!("COORDINATOR={coordinator}\nCHANNEL={channel}\nADAPTER={adapter}\nTOKEN={token}\n"))
}

pub async fn post(_admin: AdminUser, State(_): State<AppState>, Json(input): Json<Request>) -> ApiResult<Json<Setup>> {
    let dir = folder();
    if !dir.join("ready").exists() {
        return Err(ApiError::conflict("the radio container is not there"));
    }
    if dir.join("configured").exists() {
        return Err(ApiError::conflict("Zigbee is already configured"));
    }
    let mut bytes = [0u8; 24];
    rand::fill(&mut bytes[..]);
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    let text = request_file(&input.coordinator, input.channel.unwrap_or(11), input.adapter.as_deref(), &token)
        .ok_or_else(|| ApiError::bad_request("invalid coordinator address, channel or adapter"))?;
    write_whole(&dir, "request", &text)?;
    Ok(Json(setup(None).await))
}

#[derive(Deserialize)]
pub struct Move {
    /// New address of the coordinator, with its port if not 6638.
    coordinator: String,
}

/// The coordinator moved (new address, new port): the container rewrites the address alone and
/// starts again, the network and its key unchanged.
pub async fn move_coordinator(_admin: AdminUser, State(_): State<AppState>, Json(input): Json<Move>) -> ApiResult<Json<Setup>> {
    let dir = folder();
    let current = setup(None).await;
    if !current.available || !current.configured {
        return Err(ApiError::conflict("Zigbee is not configured"));
    }
    if current.coordinator.is_none() {
        return Err(ApiError::conflict("the coordinator is not reached through the network"));
    }
    let to = input.coordinator.trim();
    if !fits(to) {
        return Err(ApiError::bad_request("invalid coordinator address"));
    }
    write_whole(&dir, "move", &format!("COORDINATOR={to}\n"))?;
    Ok(Json(setup(None).await))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_holds_nothing_but_an_address() {
        let file = request_file(" 192.168.1.40 ", 20, None, "abc").unwrap();
        assert_eq!(file, "COORDINATOR=192.168.1.40\nCHANNEL=20\nADAPTER=zstack\nTOKEN=abc\n");
        assert_eq!(token_of(&file).as_deref(), Some("abc"));
        assert!(request_file("192.168.1.40:7638", 11, Some("ember"), "t").unwrap().contains("ADAPTER=ember\n"));
        for bad in ["", "a b", "x\nTOKEN=y", "a'b", "$(id)"] {
            assert!(request_file(bad, 11, None, "t").is_none(), "{bad:?}");
        }
        assert!(request_file("host", 5, None, "t").is_none());
        assert!(request_file(":6638", 11, None, "t").is_none());
        for bad in ["ezsp\nTOKEN=x", "other", "$(id)"] {
            assert!(request_file("host", 11, Some(bad), "t").is_none(), "{bad:?}");
        }
    }

    /// As an SLZB-MR1U answers: an EFR32 and a CC2652P7, both coordinators.
    #[test]
    fn each_radio_of_an_adapter_is_a_coordinator_with_its_port_and_adapter() {
        let info = serde_json::json!({"Info": {"model": "SLZB-MR1U", "radios": [
            {"chip_index": 0, "zb_hw": "EFR32MG21", "zb_type": 0},
            {"chip_index": 1, "zb_hw": "CC2652P7", "zb_type": 0}
        ]}});
        let mut list = coordinators_of_smlight("192.168.86.131", "SLZB-MR1U", &info);
        recommend(&mut list);
        let seen: Vec<(&str, &str, Option<&str>, bool)> = list.iter().map(|c| (c.name.as_str(), c.address.as_str(), c.adapter.as_deref(), c.recommended)).collect();
        assert_eq!(seen, [("SLZB-MR1U · EFR32MG21", "192.168.86.131:6638", Some("ember"), false), ("SLZB-MR1U · CC2652P7", "192.168.86.131:7638", Some("zstack"), true)]);
        // A radio set for Thread is no Zigbee coordinator; one radio at the top before 2.5.
        let thread = serde_json::json!({"Info": {"model": "SLZB-MR1", "radios": [{"chip_index": 0, "zb_hw": "EFR32MG21", "zb_type": 0}, {"chip_index": 1, "zb_hw": "CC2652P7", "zb_type": 2}]}});
        assert_eq!(coordinators_of_smlight("h", "x", &thread).len(), 1);
        let old = serde_json::json!({"Info": {"model": "SLZB-06", "zb_hw": "CC2652P", "zb_type": 0}});
        assert_eq!(coordinators_of_smlight("h", "x", &old)[0].address, "h:6638");
        assert_eq!(adapter_of_radio_type("ezsp"), Some("ember"));
        assert_eq!(adapter_of_chip("ESP32"), None);
    }

    #[test]
    fn the_current_coordinator_is_read_from_its_file() {
        assert_eq!(value_of("COORDINATOR=192.168.1.40:6638\n", "COORDINATOR=").as_deref(), Some("192.168.1.40:6638"));
        // A USB stick: nothing to move.
        assert_eq!(value_of("COORDINATOR=\n", "COORDINATOR="), None);
    }

    #[test]
    fn zigbee_on_this_machine_has_its_port() {
        assert_eq!(port_on_this_machine("127.0.0.1:8088"), Some(8088));
        assert_eq!(port_on_this_machine("localhost:8088"), Some(8088));
        for elsewhere in ["zigbee:8080", "192.168.1.20:8088", "127.0.0.1", "127.0.0.1:x"] {
            assert_eq!(port_on_this_machine(elsewhere), None, "{elsewhere}");
        }
    }
}
