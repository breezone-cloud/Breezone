//! The routes to Thread networks that the `thread` service of the radio image keeps on the host,
//! learnt from the border routers of the local network. It leaves them in a folder Breezone
//! shares with it: Breezone only reads them, to tell why a Thread device is out of reach.
//!
//! It lists the Thread networks heard on the local network, each by its border routers, for the
//! administrator to choose the one new Matter devices join.
//!
//! It also hands the app the Thread network of the border router chosen for Matter, for the phone
//! to put a new device on it (the phone does the Bluetooth). That network holds its key: it is read
//! from the border router at each request and kept nowhere, neither logged nor cached.

use crate::auth::AdminUser;
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use axum::extract::{Query, State};
use axum::http::header::CACHE_CONTROL;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use std::net::Ipv6Addr;
use std::path::PathBuf;

pub(super) fn folder() -> PathBuf {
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
    /// The border router, as it announces itself on the local network, when it is heard.
    #[serde(skip_serializing_if = "Option::is_none")]
    border_router: Option<BorderRouter>,
}

/// A Thread border router as it announces itself (`_meshcop._udp`).
#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct BorderRouter {
    /// Its name: « SLZB-MR1U », « Nest Wifi Router #5583 »; its model when several border
    /// routers hold the network and the one of the route is not known (« Nest Wifi Router »).
    name: String,
    /// The name of its Thread network.
    network: Option<String>,
    /// How many border routers hold that network.
    routers: usize,
    /// The one chosen for Matter is one of them: new devices join this network.
    matter: bool,
    /// The identifier of the network (its extended PAN ID, hexadecimal): to choose it for Matter.
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    /// The API (`host:port`) Breezone reads the network from, for a border router of a radio
    /// adapter added to Breezone: chosen for Matter by it, its network goes to the app.
    #[serde(skip_serializing_if = "Option::is_none")]
    api: Option<String>,
    /// A border router of a radio adapter added to Breezone holds the network.
    own: bool,
}

/// What Matter is set to: a border router whose network Breezone reads (`thread_border_router`),
/// or a network the phone knows (`thread_network`, its extended PAN ID).
#[derive(Default)]
struct Context {
    border_router: Option<String>,
    network: Option<String>,
    /// The APIs of the border routers of the radio adapters (`host:port`).
    adapters: Vec<String>,
}

impl Context {
    async fn of(state: &AppState) -> Self {
        let config = chosen_config(state).await;
        let adapters = crate::devices::list(state)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|d| d.kind == "radio.adapter")
            .filter_map(|d| d.state["thread_address"].as_str().map(str::to_string))
            .filter(|a| valid_address(a))
            .collect();
        Context { border_router: config.as_deref().and_then(border_router), network: config.as_deref().and_then(thread_network), adapters }
    }

    /// The addresses to ask directly, where multicast does not go (from a Docker bridge network).
    fn asked(&self) -> Vec<std::net::Ipv4Addr> {
        let mut asked: Vec<std::net::Ipv4Addr> = self.border_router.iter().chain(&self.adapters).filter_map(|a| host_of(a).parse().ok()).collect();
        asked.sort();
        asked.dedup();
        asked
    }

    fn api_of(&self, router: &Heard) -> Option<String> {
        self.adapters.iter().find(|a| answers_to(router, &host_of(a))).cloned()
    }

    fn chosen(&self, router: &Heard) -> bool {
        self.border_router.as_deref().is_some_and(|b| answers_to(router, &host_of(b)))
            || self.network.as_deref().is_some_and(|n| network_id(router).is_some_and(|x| x.eq_ignore_ascii_case(n)))
    }
}

/// A border router known by an address: any of its addresses, the host it announces, its name.
fn answers_to(router: &Heard, host: &str) -> bool {
    host == router.service.ip.to_string()
        || router.ipv6.iter().any(|a| a.to_string() == host)
        || router.host.as_deref().is_some_and(|x| x.trim_end_matches('.') == host)
        || host == format!("{}.local", router.service.name.to_ascii_lowercase())
}

/// The identifier of a border router's network: its extended PAN ID (`xp`, 8 bytes), hexadecimal.
fn network_id(router: &Heard) -> Option<String> {
    let xp = router.txt_bytes.get("xp").filter(|x| x.len() == 8)?;
    Some(xp.iter().map(|b| format!("{b:02X}")).collect())
}

const MESHCOP: &str = "_meshcop._udp";

/// A border router heard.
type Heard = crate::mdns::Detailed;
/// When they were heard, the addresses asked directly, and them.
type Lately = Option<(std::time::Instant, Vec<std::net::Ipv4Addr>, Vec<Heard>)>;

/// The border routers heard lately: the local network is asked again after a minute, or at once
/// when other addresses are to be asked. Nothing heard is not kept.
static HEARD: std::sync::LazyLock<std::sync::Mutex<Lately>> = std::sync::LazyLock::new(Default::default);

async fn border_routers(asked: &[std::net::Ipv4Addr], fresh: bool) -> Vec<Heard> {
    let kept = HEARD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .filter(|(at, hosts, _)| !fresh && at.elapsed() < std::time::Duration::from_secs(60) && hosts.as_slice() == asked)
        .map(|(_, _, list)| list.clone());
    if let Some(list) = kept {
        return list;
    }
    // Asked without the lock: another request does not wait behind it.
    let list = crate::mdns::browse_detailed(&[MESHCOP], std::time::Duration::from_millis(1500), asked).await;
    if !list.is_empty() {
        *HEARD.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((std::time::Instant::now(), asked.to_vec(), list.clone()));
    }
    list
}

/// The host of an address (`host:port`, `[v6]:port`, a bare IPv6 address, a bare host), lowercase.
pub(crate) fn host_of(address: &str) -> String {
    let a = address.trim();
    let host = if let Some(rest) = a.strip_prefix('[') {
        rest.split_once(']').map_or(rest, |(h, _)| h)
    } else if a.matches(':').count() > 1 {
        a
    } else {
        a.rsplit_once(':').map_or(a, |(h, _)| h)
    };
    host.trim_end_matches('.').to_ascii_lowercase()
}

/// The interface identifier of an address (its last 64 bits): a router's link-local address and
/// its other addresses share it.
fn interface_id(address: &Ipv6Addr) -> [u8; 8] {
    let mut id = [0u8; 8];
    id.copy_from_slice(&address.octets()[8..]);
    id
}

/// Whether a border router announces `prefix` (`fd0a:5b94:1f67:1::/64`) as the prefix of its
/// network: its `omr` TXT value is the length then the bytes of the prefix.
fn announces(router: &Heard, prefix: &str) -> bool {
    let Some(omr) = router.txt_bytes.get("omr") else { return false };
    let Some((address, len)) = prefix.split_once('/') else { return false };
    let (Ok(address), Ok(len)) = (address.parse::<Ipv6Addr>(), len.parse::<u8>()) else { return false };
    let bytes = usize::from(len).div_ceil(8);
    omr.first() == Some(&len) && bytes <= 16 && omr.get(1..=bytes) == address.octets().get(..bytes)
}

/// Each route named by the border router it goes through: those that announce its prefix, the
/// one whose address is the route's among them (a border router may not give its IPv6 addresses).
fn name_routes(routes: &mut [Route], heard: &[Heard], context: &Context) {
    for route in routes {
        let Ok(router) = route.router.parse::<Ipv6Addr>() else { continue };
        let by_address = |r: &Heard| r.ipv6.iter().any(|a| interface_id(a) == interface_id(&router));
        let mut holders: Vec<&Heard> = heard.iter().filter(|r| announces(r, &route.prefix)).collect();
        if holders.is_empty() {
            holders.extend(heard.iter().filter(|r| by_address(r)));
        }
        let one = holders.iter().find(|r| by_address(r)).copied().or((holders.len() == 1).then(|| holders[0]));
        route.border_router = described(&holders, one, context);
    }
}

/// The border routers holding one network, as one: named by the one known (`one`), else by their
/// model when they are several.
fn described(holders: &[&Heard], one: Option<&Heard>, context: &Context) -> Option<BorderRouter> {
    let first = holders.first()?;
    let name = match one {
        Some(r) => r.service.name.clone(),
        None => first.service.txt.get("mn").filter(|m| !m.is_empty()).cloned().unwrap_or_else(|| first.service.name.clone()),
    };
    let api = holders.iter().find_map(|r| context.api_of(r));
    Some(BorderRouter {
        name,
        network: first.service.txt.get("nn").filter(|n| !n.is_empty()).cloned(),
        routers: holders.len(),
        matter: holders.iter().any(|r| context.chosen(r)),
        id: holders.iter().find_map(|r| network_id(r)),
        own: api.is_some(),
        api,
    })
}

/// The Thread networks heard, each with the border routers that hold it: Matter's first, then the
/// radio adapters', then by name.
fn networks(heard: &[Heard], context: &Context) -> Vec<BorderRouter> {
    let mut groups: Vec<(String, Vec<&Heard>)> = vec![];
    for r in heard {
        let key = network_id(r).or_else(|| r.service.txt.get("nn").cloned()).unwrap_or_else(|| r.service.name.clone());
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, list)) => list.push(r),
            None => groups.push((key, vec![r])),
        }
    }
    let mut list: Vec<BorderRouter> = groups.iter().filter_map(|(_, holders)| described(holders, (holders.len() == 1).then(|| holders[0]), context)).collect();
    list.sort_by(|a, b| b.matter.cmp(&a.matter).then(b.own.cmp(&a.own)).then_with(|| a.name.cmp(&b.name)));
    list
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
            Some(Route { prefix: prefix.to_string(), router: router.to_string(), interface: interface.to_string(), expires_in, border_router: None })
        })
        .collect()
}

pub async fn get(_admin: AdminUser, State(state): State<AppState>) -> Json<Thread> {
    let dir = folder();
    let available = dir.join("ready").exists();
    let mut routes = if available { std::fs::read_to_string(dir.join("routes")).map(|t| routes(&t)).unwrap_or_default() } else { vec![] };
    if !routes.is_empty() {
        let context = Context::of(&state).await;
        name_routes(&mut routes, &border_routers(&context.asked(), false).await, &context);
    }
    Json(Thread { available, routes })
}

#[derive(Deserialize)]
pub struct Search {
    /// Ask the local network again rather than say what was heard in the last minute.
    #[serde(default)]
    fresh: bool,
}

/// The Thread networks heard on the local network, to choose the one of Matter.
pub async fn networks_heard(_admin: AdminUser, State(state): State<AppState>, Query(q): Query<Search>) -> Json<Vec<BorderRouter>> {
    let context = Context::of(&state).await;
    Json(networks(&border_routers(&context.asked(), q.fresh).await, &context))
}

/// The settings of the module that puts new devices on a Thread network: the one that says a
/// border router (`thread_border_router`) or a network (`thread_network`).
async fn chosen_config(state: &AppState) -> Option<String> {
    let sources = crate::db::list_sources(&state.db).await.ok()?;
    sources.into_iter().filter(|s| s.enabled).map(|s| s.config).find(|c| border_router(c).is_some() || thread_network(c).is_some())
}

/// The border router chosen for Matter (`host:port`), whose network Breezone reads.
async fn chosen_border_router(state: &AppState) -> Option<String> {
    chosen_config(state).await.as_deref().and_then(border_router)
}

/// An address Breezone may ask: letters, digits, dots, dashes, colons and brackets.
fn valid_address(address: &str) -> bool {
    !address.is_empty() && address.len() <= 255 && address.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))
}

/// The address (`host:port`) of the border router a source puts new devices on.
fn border_router(config: &str) -> Option<String> {
    let config: serde_json::Value = serde_json::from_str(config).ok()?;
    let address = config["thread_border_router"].as_str()?.trim();
    valid_address(address).then(|| address.to_string())
}

/// The Thread network a source puts new devices on through the phone (its extended PAN ID).
fn thread_network(config: &str) -> Option<String> {
    let config: serde_json::Value = serde_json::from_str(config).ok()?;
    let id = config["thread_network"].as_str()?.trim();
    (id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit())).then(|| id.to_ascii_uppercase())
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
    let Some(address) = chosen_border_router(&state).await else {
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

    /// As heard at home: an SLZB that gives its addresses, and three Nest Wifi that hold one
    /// network and give none; each announces the prefix and the identifier of its network.
    fn heard() -> Vec<Heard> {
        let router = |name: &str, ip: [u8; 4], network: &str, omr: &[u8], xp: [u8; 8], ipv6: &[&str]| {
            let txt = [("nn".to_string(), network.to_string()), ("mn".to_string(), "Nest Wifi Router".to_string())].into();
            crate::mdns::Detailed {
                service: crate::mdns::Service { service: MESHCOP.into(), name: name.into(), ip: ip.into(), port: 49154, txt },
                host: (name == "SLZB-MR1U").then(|| "slzb-06m-1234.local".to_string()),
                ipv6: ipv6.iter().map(|a| a.parse().unwrap()).collect(),
                txt_bytes: [("omr".to_string(), omr.to_vec()), ("xp".to_string(), xp.to_vec())].into(),
            }
        };
        let nest = [0x40, 0xfd, 0x0a, 0x5b, 0x94, 0x1f, 0x67, 0x00, 0x01];
        let nest_xp = [0x79, 0x9f, 0x0b, 0x2b, 0x7a, 0xef, 0x3e, 0xe1];
        vec![
            router(
                "SLZB-MR1U",
                [192, 168, 1, 62],
                "SLZB-a403",
                &[0x40, 0xfd, 0xb4, 0x87, 0x84, 0xff, 0x62, 0x00, 0x01],
                [0x5a, 0xf5, 0xe4, 0xf0, 0xe4, 0x0d, 0xb1, 0x63],
                &["fe80::90da:72ff:fef6:c188"],
            ),
            router("Nest Wifi Router #5583", [192, 168, 1, 38], "NEST-PAN-67BC", &nest, nest_xp, &[]),
            router("Nest Wifi Router #5BBE", [192, 168, 1, 26], "NEST-PAN-67BC", &nest, nest_xp, &[]),
        ]
    }

    fn chosen(border_router: Option<&str>, network: Option<&str>) -> Context {
        Context { border_router: border_router.map(str::to_string), network: network.map(str::to_string), adapters: vec!["192.168.1.62:8080".into()] }
    }

    #[test]
    fn each_route_is_named_by_its_border_router() {
        let heard = heard();
        let mut found = routes("fd0a:5b94:1f67:1::/64 fe80::cef4:11ff:fe09:8e6e en0 -\nfdb4:8784:ff62:1::/64 fe80::90da:72ff:fef6:c188 en0 -\nfd34::/64 fe80::2 en0 -\n");
        name_routes(&mut found, &heard, &chosen(Some("192.168.1.62:8080"), None));
        let named: Vec<_> = found.iter().map(|r| r.border_router.clone()).collect();
        let nest = BorderRouter {
            name: "Nest Wifi Router".into(),
            network: Some("NEST-PAN-67BC".into()),
            routers: 2,
            matter: false,
            id: Some("799F0B2B7AEF3EE1".into()),
            api: None,
            own: false,
        };
        let slzb = BorderRouter {
            name: "SLZB-MR1U".into(),
            network: Some("SLZB-a403".into()),
            routers: 1,
            matter: true,
            id: Some("5AF5E4F0E40DB163".into()),
            api: Some("192.168.1.62:8080".into()),
            own: true,
        };
        assert_eq!(named, [Some(nest), Some(slzb), None]);
        // Chosen by its name, the host it announces, or one of its IPv6 addresses.
        for by in ["slzb-mr1u.local:8080", "SLZB-06M-1234.local:8080", "[fe80::90da:72ff:fef6:c188]:8080"] {
            name_routes(&mut found, &heard, &chosen(Some(by), None));
            assert!(found[1].border_router.as_ref().unwrap().matter, "{by}");
            assert!(!found[0].border_router.as_ref().unwrap().matter, "{by}");
        }
        // The network of the Nest, chosen for the phone to put new devices on.
        name_routes(&mut found, &heard, &chosen(None, Some("799F0B2B7AEF3EE1")));
        assert!(found[0].border_router.as_ref().unwrap().matter && !found[1].border_router.as_ref().unwrap().matter);
        // A prefix of another length is another network.
        assert!(!announces(&heard[1], "fd0a:5b94:1f67::/48"));
    }

    #[test]
    fn the_networks_heard_are_listed_matter_first_then_ours() {
        let names = |c: &Context| networks(&heard(), c).into_iter().map(|n| (n.name, n.routers, n.matter, n.own)).collect::<Vec<_>>();
        assert_eq!(names(&chosen(None, None)), [("SLZB-MR1U".to_string(), 1, false, true), ("Nest Wifi Router".to_string(), 2, false, false)]);
        assert_eq!(names(&chosen(None, Some("799f0b2b7aef3ee1"))), [("Nest Wifi Router".to_string(), 2, true, false), ("SLZB-MR1U".to_string(), 1, false, true)]);
    }

    #[test]
    fn the_network_chosen_for_the_phone_is_an_identifier() {
        assert_eq!(thread_network(r#"{"thread_network":"799f0b2b7aef3ee1"}"#).as_deref(), Some("799F0B2B7AEF3EE1"));
        for bad in [r#"{"thread_network":"799f"}"#, r#"{"thread_network":"zz9f0b2b7aef3ee1"}"#, "{}"] {
            assert_eq!(thread_network(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_host_of_an_address() {
        assert_eq!(host_of("192.168.1.5:8080"), "192.168.1.5");
        assert_eq!(host_of("[fd00::1]:8080"), "fd00::1");
        assert_eq!(host_of("fd00::1"), "fd00::1");
        assert_eq!(host_of("SLZB.local."), "slzb.local");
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
                Route { prefix: "fd12:3456:789a:1::/64".into(), router: "fe80::1c2".into(), interface: "eth0".into(), expires_in: Some(1800), border_router: None },
                Route { prefix: "fd34::/64".into(), router: "fe80::2".into(), interface: "ovs_eth0".into(), expires_in: None, border_router: None },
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
