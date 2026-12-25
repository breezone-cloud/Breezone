//! The Matter server of the installation (the `matter` service of the compose file), looked for at
//! the addresses this machine has for itself: which one works depends on the network Breezone runs
//! on, and nobody should have to know it.

use super::MATTER_PORT;
use crate::auth::AdminUser;
use crate::db;
use crate::discovery::Product;
use crate::error::ApiResult;
use crate::import::mapping::{module_of, Radio};
use crate::AppState;
use axum::extract::State;
use axum::Json;
use serde_json::{json, Value};
use std::net::Ipv4Addr;
use std::time::Duration;

/// The module that drives it.
pub(super) fn is_driver(driver: &str) -> bool {
    module_of(Radio::Matter) == Some(driver)
}

/// Where the server may listen, seen from here: the host as the compose file names it (Breezone on
/// Docker's network), Docker's own network (Breezone on the network of the host), this machine.
fn hosts() -> Vec<String> {
    let mut hosts: Vec<String> = vec!["host.docker.internal".into(), "172.17.0.1".into()];
    let docker = std::fs::read_to_string("/proc/net/route").ok().and_then(|routes| docker_address(&routes)).map(|ip| ip.to_string());
    hosts.extend(docker.filter(|ip| !hosts.contains(ip)));
    hosts.push("127.0.0.1".into());
    hosts
}

/// The address of this machine on Docker's network, from Linux's `/proc/net/route` (the first one
/// of the network of `docker0`): some installations changed it.
fn docker_address(routes: &str) -> Option<Ipv4Addr> {
    let mut fields = routes.lines().map(str::split_whitespace).find_map(|mut l| (l.next() == Some("docker0")).then_some(l))?;
    let network = u32::from_str_radix(fields.next()?, 16).ok()?.swap_bytes();
    (network != 0).then(|| Ipv4Addr::from(network + 1))
}

/// The version of the Matter server at `host`, when it is one.
async fn version_at(host: &str, port: u16) -> Option<String> {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(2)).redirect(reqwest::redirect::Policy::none()).build().ok()?;
    let answer = http.get(format!("http://{host}:{port}/health")).send().await.ok().filter(|r| r.status().is_success())?;
    let health: Value = serde_json::from_str(&answer.text().await.ok()?).ok()?;
    health["node_count"].as_u64()?;
    Some(health["version"].as_str()?.to_string())
}

/// The first of `hosts` where a Matter server answers, with its version.
async fn first_of(hosts: Vec<String>, port: u16) -> Option<(String, String)> {
    let answers = futures_util::future::join_all(hosts.iter().map(|h| version_at(h, port))).await;
    hosts.into_iter().zip(answers).find_map(|(host, version)| Some((host, version?)))
}

/// The server of this machine, as the search tells its products (its module installed only).
pub(super) async fn product() -> Option<Product> {
    let driver = crate::modules::manifest(module_of(Radio::Matter)?)?.id.as_str();
    let (host, version) = first_of(hosts(), MATTER_PORT).await?;
    Some(Product {
        brand: driver,
        driver,
        model: "Matter Server".into(),
        host,
        port: MATTER_PORT,
        mac: None,
        device_id: None,
        firmware: Some(version),
        note: None,
        supported: true,
        flags: 0,
        install: None,
    })
}

/// Whether `host` (of a source) is this machine, whatever name it gives it.
pub(super) fn is_here(host: &str) -> bool {
    let host = host.trim();
    let host = host.strip_suffix(&format!(":{MATTER_PORT}")).unwrap_or(host);
    host == "localhost" || hosts().iter().any(|h| h == host)
}

/// The address to use instead of `current`: this machine under a name that does not work here
/// (one of another machine is never replaced: its server has other devices).
async fn better(current: &str, port: u16) -> Option<String> {
    if !is_here(current) {
        return None;
    }
    let (host, _) = first_of(hosts(), port).await?;
    let same = current.trim().split(':').next() == Some(host.as_str());
    (!same && version_at(current.trim().split(':').next()?, port).await.is_none()).then_some(host)
}

/// Gives a Matter source the address that works, when its own does not; whether it changed.
pub(super) async fn relocate(state: &AppState, source: &db::Source) -> ApiResult<bool> {
    let mut config: Value = serde_json::from_str(&source.config).unwrap_or(Value::Null);
    let Some(host) = better(config["host"].as_str().unwrap_or_default(), MATTER_PORT).await else { return Ok(false) };
    config["host"] = Value::from(host);
    db::update_source(&state.db, source.id, &source.name, &config.to_string(), source.enabled).await?;
    Ok(true)
}

/// Where the Matter server of the installation answers (`host`: null when it does not run), for
/// the form that adds its module.
pub(super) async fn here(State(_): State<AppState>, _admin: AdminUser) -> Json<Value> {
    Json(json!({ "host": first_of(hosts(), MATTER_PORT).await.map(|(host, _)| host) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn serve(body: &'static str) -> u16 {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let app = axum::Router::new().route("/health", axum::routing::get(move || async move { body }));
        tokio::spawn(async move { axum::serve(listener, app).await });
        port
    }

    #[tokio::test]
    async fn the_address_where_the_matter_server_answers_is_found() {
        let port = serve(r#"{"version":"1.2.3","node_count":0}"#).await;
        let hosts = || vec!["breezone-test.invalid".to_string(), "127.0.0.1".to_string()];
        assert_eq!(first_of(hosts(), port).await, Some(("127.0.0.1".into(), "1.2.3".into())));
        let other = serve(r#"{"status":"ok"}"#).await;
        assert_eq!(first_of(hosts(), other).await, None, "another service on this port");
    }

    #[tokio::test]
    async fn only_an_address_of_this_machine_that_fails_is_replaced() {
        let port = serve(r#"{"version":"1.2.3","node_count":0}"#).await;
        assert_eq!(better("127.0.0.1", port).await, None, "it works");
        assert_eq!(better("192.168.1.40", port).await, None, "the server of another machine");
    }

    #[test]
    fn the_names_of_this_machine() {
        assert!(is_here("host.docker.internal") && is_here("172.17.0.1:5580") && is_here("localhost"));
        assert!(!is_here("192.168.1.40") && !is_here("172.17.0.1:5581"));
    }

    #[test]
    fn the_address_on_the_network_of_docker() {
        let routes = "Iface\tDestination\tGateway\tFlags\neth0\t00000000\t0101A8C0\t0003\ndocker0\t000011AC\t00000000\t0001\n";
        assert_eq!(docker_address(routes), Some(Ipv4Addr::new(172, 17, 0, 1)));
        assert_eq!(docker_address("Iface\tDestination\neth0\t00000000\n"), None);
    }
}
