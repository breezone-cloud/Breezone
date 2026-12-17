//! The routes to Thread networks that the `thread` service of the radio image keeps on the host,
//! learnt from the border routers of the local network. It leaves them in a folder Breezone
//! shares with it: Breezone only reads them, to tell why a Thread device is out of reach.
//!
//! It also hands the app the Thread network of the border router chosen for Matter, for the phone
//! to put a new device on it (the phone does the Bluetooth). That network holds its key: it is read
//! from the border router at each request and kept nowhere, neither logged nor cached.

use crate::auth::AdminUser;
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::extract::State;
use axum::http::header::CACHE_CONTROL;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use std::net::Ipv6Addr;
use std::path::PathBuf;

fn folder() -> PathBuf {
    std::env::var_os("BREEZONE_THREAD_SETUP").map(PathBuf::from).unwrap_or_else(|| "/radio-setup/thread".into())
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Route {
    /// The Thread network, as `prefix/length`.
    prefix: String,
    /// The border router it goes through (its link-local address).
    router: String,
    interface: String,
    /// Seconds before it ends unless announced again; `None` for ever.
    expires_in: Option<u64>,
}

#[derive(Serialize)]
pub struct Thread {
    /// The service runs and shares its folder.
    available: bool,
    routes: Vec<Route>,
}

/// The routes of the file, a line each; a line that is not one is left out.
fn routes(text: &str) -> Vec<Route> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let (prefix, router, interface, left) = (words.next()?, words.next()?, words.next()?, words.next()?);
            if words.next().is_some() {
                return None;
            }
            let (address, len) = prefix.split_once('/')?;
            address.parse::<Ipv6Addr>().ok()?;
            (len.parse::<u8>().ok()? <= 128).then_some(())?;
            router.parse::<Ipv6Addr>().ok()?;
            let named = !interface.is_empty() && interface.len() <= 15 && interface.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
            named.then_some(())?;
            let expires_in = if left == "-" { None } else { Some(left.parse().ok()?) };
            Some(Route { prefix: prefix.to_string(), router: router.to_string(), interface: interface.to_string(), expires_in })
        })
        .collect()
}

pub async fn get(_admin: AdminUser, State(_): State<AppState>) -> Json<Thread> {
    let dir = folder();
    let available = dir.join("ready").exists();
    let routes = if available { std::fs::read_to_string(dir.join("routes")).map(|t| routes(&t)).unwrap_or_default() } else { vec![] };
    Json(Thread { available, routes })
}

/// The address (`host:port`) of the border router a source puts new devices on.
fn border_router(config: &str) -> Option<String> {
    let config: serde_json::Value = serde_json::from_str(config).ok()?;
    let address = config["thread_border_router"].as_str()?.trim();
    let valid = !address.is_empty() && address.len() <= 255 && address.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'));
    valid.then(|| address.to_string())
}

/// The bytes of a hexadecimal text, if it is one.
fn hex(text: &str) -> Option<Vec<u8>> {
    let text = text.trim().trim_matches('"');
    if text.is_empty() || !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect()
}

/// The name of the network in an active operational dataset (its TLVs: type, length, value; the
/// network name is type 3).
fn network_name(dataset: &[u8]) -> Option<String> {
    let mut rest = dataset;
    while let [kind, len, tail @ ..] = rest {
        let value = tail.get(..*len as usize)?;
        if *kind == 3 {
            return String::from_utf8(value.to_vec()).ok();
        }
        rest = &tail[*len as usize..];
    }
    None
}

#[derive(Serialize)]
pub struct Credentials {
    /// Its name, for the phone to show.
    network: String,
    /// The active operational dataset, in hexadecimal: what Android and iOS store.
    dataset: String,
    /// The id of the border agent (`/node/ba-id`), in hexadecimal: the phone files the network under it.
    border_agent: String,
}

/// The Thread network of the border router chosen for Matter, for the app (administrators only).
pub async fn credentials(_admin: AdminUser, State(state): State<AppState>) -> ApiResult<Response> {
    let sources = crate::db::list_sources(&state.db).await?;
    // The module that puts new devices on a Thread network says which border router in its
    // `thread_border_router` setting (the Matter one).
    let Some(address) = sources.iter().filter(|s| s.enabled).find_map(|s| border_router(&s.config)) else {
        return Err(ApiError::not_found(crate::text!(
            "aucun réseau Thread n'est choisi pour Matter",
            "no Thread network is chosen for Matter",
            "no se ha elegido ninguna red Thread para Matter"
        )));
    };
    let unreachable =
        || ApiError::bad_gateway(crate::text!("le routeur de bordure Thread ne répond pas", "the Thread border router does not answer", "el router de borde Thread no responde"));
    let http = reqwest::Client::builder().timeout(std::time::Duration::from_secs(5)).redirect(reqwest::redirect::Policy::none()).no_proxy().build().map_err(|_| unreachable())?;
    let read = |path: &str| {
        let request = http.get(format!("http://{address}{path}")).header(reqwest::header::ACCEPT, "text/plain");
        async move {
            let response = request.send().await.ok()?.error_for_status().ok()?;
            hex(&response.text().await.ok()?)
        }
    };
    let (Some(dataset), Some(border_agent)) = (read("/node/dataset/active").await, read("/node/ba-id").await) else {
        return Err(unreachable());
    };
    let Some(network) = network_name(&dataset) else {
        return Err(unreachable());
    };
    let encode = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let body = Credentials { network, dataset: encode(&dataset), border_agent: encode(&border_agent) };
    Ok(([(CACHE_CONTROL, "private, no-store")], Json(body)).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_the_network_is_read_in_the_dataset() {
        // Channel (0), then the network name (3) "Maison", then a network key (5).
        let dataset = hex("000300000f0306").unwrap().into_iter().chain(*b"Maison").chain(hex("0510ffeeddccbbaa99887766554433221100").unwrap()).collect::<Vec<_>>();
        assert_eq!(network_name(&dataset).as_deref(), Some("Maison"));
        assert_eq!(network_name(&dataset[..10]), None, "cut short");
        assert_eq!(hex("\"0a1B\"\n"), Some(vec![0x0a, 0x1b]));
        assert_eq!(hex("0a1"), None);
        assert_eq!(hex("zz"), None);
    }

    #[test]
    fn the_border_router_is_an_address_and_a_port() {
        assert_eq!(border_router(r#"{"host":"x","thread_border_router":" 192.168.1.5:8080 "}"#).as_deref(), Some("192.168.1.5:8080"));
        assert_eq!(border_router(r#"{"thread_border_router":"[fd00::1]:8080"}"#).as_deref(), Some("[fd00::1]:8080"));
        for bad in [r#"{"host":"x"}"#, r#"{"thread_border_router":""}"#, r#"{"thread_border_router":"a/b"}"#, r#"{"thread_border_router":"u@h"}"#, "nope"] {
            assert_eq!(border_router(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_routes_are_read_line_by_line() {
        let found = routes("fd12:3456:789a:1::/64 fe80::1c2 eth0 1800\nfd34::/64 fe80::2 ovs_eth0 -\n");
        assert_eq!(
            found,
            vec![
                Route { prefix: "fd12:3456:789a:1::/64".into(), router: "fe80::1c2".into(), interface: "eth0".into(), expires_in: Some(1800) },
                Route { prefix: "fd34::/64".into(), router: "fe80::2".into(), interface: "ovs_eth0".into(), expires_in: None },
            ]
        );
    }

    #[test]
    fn a_line_that_is_not_a_route_is_left_out() {
        for bad in [
            "",
            "fd12::/64 fe80::1 eth0",
            "fd12::/64 fe80::1 eth0 10 more",
            "fd12:: fe80::1 eth0 10",
            "fd12::/200 fe80::1 eth0 10",
            "x/64 fe80::1 eth0 10",
            "fd12::/64 y eth0 10",
            "fd12::/64 fe80::1 <b> 10",
            "fd12::/64 fe80::1 eth0 soon",
        ] {
            assert!(routes(bad).is_empty(), "{bad:?}");
        }
    }
}
