//! Matter devices through a Matter server, the way Home Assistant does it: the server is the
//! Matter controller (pairing, keys, network), Breezone listens to its WebSocket
//! (`ws://host:5580/ws`) and sends it commands.

mod nodes;

use breezone_module_sdk::{host, json, module, serde_json, Described, Driver, Error, Found, Result, State, Value};
use nodes::Device;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

const GATEWAY: &str = "server";
const LISTEN: &str = "listen";
const TOPOLOGY: &str = "topology";
const ADD: &str = "add";
const THREAD: &str = "thread";
/// How often the border router is asked whether its network changed.
const THREAD_CHECK_S: i64 = 300;
const ROUTERS: &str = "routers";
/// Without any message this long, the connection is opened again (it may be dead).
const QUIET_S: i64 = 900;
const ANSWER_MS: u32 = 10_000;

#[derive(Default)]
struct Network {
    nodes: BTreeMap<u64, Value>,
    version: Option<String>,
    listed: bool,
    topology: Value,
    /// The Thread border routers the server heard on the local network (`get_thread_border_routers`).
    border_routers: Vec<Value>,
    scanning: bool,
    scanned_at: Option<i64>,
    adding: Option<&'static str>,
    add_error: Option<String>,
    /// The server can reach a new device over Bluetooth.
    bluetooth: bool,
}

impl Network {
    fn add(&mut self, node: Value) {
        if let Some(id) = node["node_id"].as_u64() {
            self.nodes.insert(id, node);
        }
    }

    /// Takes one message in; true when something changed. Presses are told as they come.
    fn take(&mut self, data: &[u8]) -> bool {
        let Ok(mut message) = serde_json::from_slice::<Value>(data) else { return false };
        if let Some(version) = message["sdk_version"].as_str() {
            self.version = Some(version.to_string());
            self.bluetooth = message["bluetooth_enabled"] == true;
            return false;
        }
        if message["message_id"] == LISTEN {
            if let Value::Array(list) = message["result"].take() {
                self.nodes.clear();
                list.into_iter().for_each(|n| self.add(n));
                self.listed = true;
            }
            return self.listed;
        }
        if message["message_id"] == TOPOLOGY {
            self.scanning = false;
            if message["result"].is_object() {
                self.topology = message["result"].take();
                self.scanned_at = Some(host::now());
            }
            return true;
        }
        if message["message_id"] == ROUTERS {
            if let Value::Array(list) = message["result"].take() {
                self.border_routers = list;
            }
            return true;
        }
        if message["message_id"] == ADD {
            let failed = !message["error_code"].is_null();
            self.adding = Some(if failed { "failed" } else { "no" });
            self.add_error = message["details"].as_str().filter(|_| failed).map(str::to_string);
            return true;
        }
        let event = message["event"].as_str().unwrap_or_default().to_string();
        let data = message["data"].take();
        match event.as_str() {
            "node_added" | "node_updated" => {
                self.add(data);
                true
            }
            "node_removed" => data.as_u64().is_some_and(|id| self.nodes.remove(&id).is_some()),
            "attribute_updated" => {
                let (Some(id), Some(path)) = (data[0].as_u64(), data[1].as_str()) else { return false };
                let Some(attributes) = self.nodes.get_mut(&id).and_then(|n| n["attributes"].as_object_mut()) else { return false };
                attributes.insert(path.to_string(), data[2].clone()).as_ref() != Some(&data[2])
            }
            "node_event" => {
                self.pressed(&data);
                false
            }
            _ => false,
        }
    }

    fn pressed(&self, event: &Value) {
        if event["cluster_id"] != nodes::SWITCH {
            return;
        }
        let (Some(id), Some(endpoint)) = (event["node_id"].as_u64(), event["endpoint_id"].as_u64()) else { return };
        let endpoint = endpoint as u32;
        let Some(node) = self.nodes.get(&id) else { return };
        let press = match event["event_id"].as_u64() {
            // Long press.
            Some(2) => "long",
            // Release of a switch that does not count presses.
            Some(3) if !nodes::counts_presses(node, endpoint) => "single",
            // Count of presses done.
            Some(6) => match event["data"]["totalNumberOfPressesCounted"].as_u64() {
                Some(1) => "single",
                Some(2) => "double",
                _ => return,
            },
            _ => return,
        };
        let group = nodes::buttons(node, endpoint);
        if let Some(position) = group.iter().position(|e| *e == endpoint) {
            host::pressed(&format!("{id}/{}", group[0]), position as u32 + 1, press);
        }
    }

    fn devices(&self) -> Vec<Device> {
        self.nodes.values().flat_map(nodes::devices_of).collect()
    }

    /// The map the server drew, without any name of a device or of a network (Breezone shows the
    /// devices the user may see), and every Thread border router it heard, named as it announces
    /// itself, even before any device: each with the number of its Thread network, the one chosen
    /// for Matter (`border_router`, its address, or `thread_network`, the network the phone puts
    /// new devices on) first and marked `matter`, so that separate networks are drawn apart.
    fn mesh(&self, border_router: Option<&str>, thread_network: Option<&str>) -> (Vec<Value>, Vec<Value>) {
        let list = |key: &str| self.topology[key].as_array().map(Vec::as_slice).unwrap_or_default();
        let host = border_router.map(host_of);
        let chosen = host.and_then(|h| {
            self.border_routers.iter().find(|b| {
                b["addresses"].as_array().is_some_and(|a| a.iter().any(|x| x == h)) || b["hostname"].as_str().is_some_and(|n| n.trim_end_matches('.').eq_ignore_ascii_case(h))
            })
        });
        let by_id = thread_network.and_then(|id| self.border_routers.iter().filter_map(|b| b["extendedPanIdHex"].as_str()).find(|x| x.eq_ignore_ascii_case(id)));
        let matter = chosen.and_then(|b| b["extendedPanIdHex"].as_str()).or(by_id);
        // The Thread networks heard, the one of Matter first: their order is their number.
        let mut networks: Vec<&str> = matter.into_iter().collect();
        for b in &self.border_routers {
            if let Some(x) = b["extendedPanIdHex"].as_str().filter(|x| !networks.contains(x)) {
                networks.push(x);
            }
        }
        let mark = |node: &mut Value, router: &Value| {
            if let Some(label) = router_label(router) {
                node["label"] = json!(label);
            }
            let network = router["extendedPanIdHex"].as_str();
            if let Some(n) = network.and_then(|x| networks.iter().position(|y| *y == x)) {
                node["group"] = json!(n + 1);
            }
            if network.is_some() && network == matter {
                node["matter"] = json!(true);
            }
        };
        let mut nodes: Vec<Value> = list("nodes")
            .iter()
            .map(|n| {
                let relays = matches!(n["kind"].as_str(), Some("border_router" | "wifi_ap"));
                let mut node = json!({"id": n["id"], "ref": n["node_id"].as_u64().map(|i| i.to_string()), "role": if relays { "hub" } else { "end" },
                    "network": n["network_type"], "online": n["available"] != false});
                if let Some(router) = self.border_routers.iter().find(|b| same_hex(&b["extAddressHex"], &n["ext_address"])) {
                    mark(&mut node, router);
                }
                node
            })
            .collect();
        for b in &self.border_routers {
            let Some(ext) = b["extAddressHex"].as_str() else { continue };
            if list("nodes").iter().any(|n| same_hex(&n["ext_address"], &b["extAddressHex"])) {
                continue;
            }
            let mut node = json!({"id": format!("thread:{ext}"), "ref": null, "role": "hub", "network": "thread", "online": true});
            mark(&mut node, b);
            nodes.push(node);
        }
        let links = list("connections").iter().map(|c| json!({"source": c["source"], "target": c["target"], "strength": c["strength"]})).collect();
        (nodes, links)
    }

    fn gateway(&self, border_router: Option<&str>, thread_network: Option<&str>) -> State {
        let unavailable = self.nodes.values().filter(|n| n["available"] == false).count();
        let (nodes, links) = self.mesh(border_router, thread_network);
        let mut state = json!({"online": true, "devices": self.nodes.len(), "unavailable": unavailable,
            "nodes": nodes, "links": links, "scanning": self.scanning, "adding": self.adding.unwrap_or("no")});
        if let Some(at) = self.scanned_at {
            state["scanned_at"] = json!(at);
        }
        if let Some(error) = &self.add_error {
            state["add_error"] = json!(error);
        }
        state.as_object().cloned().unwrap_or_default()
    }
}

pub struct Matter {
    url: String,
    /// `host:port` of the OpenThread REST API of the border router whose Thread network new devices join.
    border_router: Option<String>,
    /// The Thread network (its extended PAN ID) the phone puts new devices on, when Breezone does
    /// not read it from a border router (a network of Google's routers).
    thread_network: Option<String>,
    /// Its dataset, as a number (never kept itself), as given to the Matter server on this
    /// connection, and when it was read last.
    thread_given: Cell<Option<(u64, i64)>>,
    /// The subscription and when it last said something.
    connection: RefCell<Option<(u32, i64)>>,
    network: RefCell<Network>,
    sent: Cell<u64>,
}

impl Matter {
    fn connect(&self) -> Result<u32> {
        if let Some((subscription, heard)) = *self.connection.borrow() {
            if host::now() - heard < QUIET_S {
                return Ok(subscription);
            }
        }
        self.close();
        let subscription = host::subscribe(&self.url)?;
        let mut network = Network::default();
        let listen = json!({"message_id": LISTEN, "command": "start_listening"}).to_string();
        if host::send(subscription, listen.as_bytes()).is_ok() {
            // Bounded: events may come before the answer.
            for _ in 0..1000 {
                let Ok(data) = host::receive(subscription, ANSWER_MS) else { break };
                network.take(&data);
                if network.listed {
                    break;
                }
            }
        }
        if !network.listed {
            host::unsubscribe(subscription);
            return Err(Error::Unreachable("the Matter server did not give its devices (address?)".into()));
        }
        *self.network.borrow_mut() = network;
        *self.connection.borrow_mut() = Some((subscription, host::now()));
        self.thread_given.set(None);
        Ok(subscription)
    }

    /// Gives the Matter server the Thread network of the border router, read from it each time
    /// and again when it changed: the network key stays between the two, never kept here nor shown.
    fn give_thread_network(&self) {
        let given = self.thread_given.get();
        let recent = given.is_some_and(|(_, at)| host::now() - at < THREAD_CHECK_S);
        let Some(address) = self.border_router.as_deref().filter(|_| !recent) else { return };
        let read = host::request("GET", &format!("http://{address}/node/dataset/active"), &[("Accept", "text/plain")], None, ANSWER_MS);
        let dataset = match read {
            Ok(a) if a.status == 200 => String::from_utf8_lossy(&a.body).trim().to_string(),
            Ok(a) => return host::log("warn", &format!("Thread border router {address}: HTTP {}", a.status)),
            Err(e) => return host::log("warn", &format!("Thread border router {address}: {e}")),
        };
        if dataset.is_empty() || dataset.len() % 2 != 0 || !dataset.bytes().all(|b| b.is_ascii_hexdigit()) {
            return host::log("warn", &format!("Thread border router {address}: no active dataset"));
        }
        let mut hasher = DefaultHasher::new();
        dataset.hash(&mut hasher);
        let print = hasher.finish();
        let same = given.is_some_and(|(before, _)| before == print);
        if same || self.request(THREAD, "set_thread_dataset", json!({"dataset": dataset})).is_ok() {
            self.thread_given.set(Some((print, host::now())));
        }
    }

    fn send(&self, node: u64, endpoint: u32, command: nodes::Command) -> Result<()> {
        self.sent.set(self.sent.get() + 1);
        let (command, args) = match command {
            nodes::Command::Invoke(cluster, name, payload) => {
                ("device_command", json!({"node_id": node, "endpoint_id": endpoint, "cluster_id": cluster, "command_name": name, "payload": payload}))
            }
            nodes::Command::Write(cluster, attribute, value) => {
                ("write_attribute", json!({"node_id": node, "attribute_path": format!("{endpoint}/{cluster}/{attribute}"), "value": value}))
            }
            nodes::Command::Timed(cluster, name, payload) => (
                "device_command",
                json!({"node_id": node, "endpoint_id": endpoint, "cluster_id": cluster, "command_name": name, "payload": payload, "timed_request_timeout_ms": 10_000}),
            ),
        };
        self.request(&self.sent.get().to_string(), command, args)
    }

    fn request(&self, id: &str, command: &str, args: Value) -> Result<()> {
        let message = json!({"message_id": id, "command": command, "args": args}).to_string();
        let subscription = self.connect()?;
        if host::send(subscription, message.as_bytes()).is_ok() {
            return Ok(());
        }
        self.close();
        host::send(self.connect()?, message.as_bytes())
    }
}

/// Two hexadecimal values the same, whatever their case (the server's commands differ).
fn same_hex(a: &Value, b: &Value) -> bool {
    matches!((a.as_str(), b.as_str()), (Some(a), Some(b)) if a.eq_ignore_ascii_case(b))
}

/// The host of an address (`host:port`, `[v6]:port`, a bare IPv6 address).
fn host_of(address: &str) -> &str {
    let a = address.trim();
    if let Some(rest) = a.strip_prefix('[') {
        rest.split_once(']').map_or(rest, |(h, _)| h)
    } else if a.matches(':').count() > 1 {
        a
    } else {
        a.rsplit_once(':').map_or(a, |(h, _)| h)
    }
}

/// A border router as it announces itself: its host name (« SLZB-MR1U »), or its model and the end
/// of its address when the host name is a hash (« Nest Wifi Router #5583 », as Google Home names it).
fn router_label(router: &Value) -> Option<String> {
    let host = router["hostname"].as_str().map(|h| h.trim_end_matches('.').trim_end_matches(".local")).filter(|h| !h.is_empty());
    let hashed = host.is_some_and(generated_host);
    let model = router["modelName"].as_str().filter(|m| !m.is_empty() && *m != "BorderRouter");
    let tail = router["extAddressHex"].as_str().and_then(|e| e.get(e.len().saturating_sub(4)..));
    match (host, model, tail) {
        (Some(h), _, _) if !hashed => Some(h.to_string()),
        (_, Some(m), Some(t)) => Some(format!("{m} #{}", t.to_ascii_uppercase())),
        (_, Some(m), None) => Some(m.to_string()),
        _ => None,
    }
}

/// A host name made by the system rather than given: a hash (Google's routers), or a word then
/// groups of hex digits (`fuchsia-1c53-f9f6-978f`, a Nest Hub).
fn generated_host(host: &str) -> bool {
    let hex = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit());
    if host.len() >= 16 && hex(host) {
        return true;
    }
    let groups: Vec<&str> = host.split('-').skip(1).collect();
    groups.len() >= 3 && groups.iter().all(|g| hex(g))
}

/// The digits of a manual code, or the text of a QR code.
fn pairing_code(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.starts_with("MT:") {
        return Some(typed.to_string());
    }
    let digits: String = typed.chars().filter(|c| !matches!(c, '-' | ' ')).collect();
    (matches!(digits.len(), 11 | 21) && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

impl Matter {
    fn network_action(&self, action: &str, params: &State) -> Result<()> {
        let text = |key: &str| params.get(key).and_then(Value::as_str).ok_or_else(|| Error::Invalid(format!("`{key}` is required")));
        match action {
            "scan" => {
                self.request(TOPOLOGY, "get_network_topology", json!({}))?;
                self.request(ROUTERS, "get_thread_border_routers", json!({}))?;
                self.network.borrow_mut().scanning = true;
            }
            "add" => {
                let code = pairing_code(text("code")?).ok_or_else(|| Error::Invalid("this is not a Matter pairing code".into()))?;
                // A new device is reached over Bluetooth, when the server has some (and a network
                // to give it); otherwise the device is already on the network.
                let network_only = !self.network.borrow().bluetooth;
                self.request(ADD, "commission_with_code", json!({"code": code, "network_only": network_only}))?;
                let mut n = self.network.borrow_mut();
                n.adding = Some("running");
                n.add_error = None;
            }
            // A device the phone has just put on the network (it did the Bluetooth): the server takes
            // it over there, with the passcode of the window the phone opened.
            "add_on_network" => {
                let pin: u32 = text("pin")?.trim().parse().ok().filter(|p| (1..=99_999_998).contains(p)).ok_or_else(|| Error::Invalid("this is not a Matter passcode".into()))?;
                let address: std::net::IpAddr = text("address")?.trim().trim_matches(['[', ']']).parse().map_err(|_| Error::Invalid("this is not an IP address".into()))?;
                self.request(ADD, "commission_on_network", json!({"setup_pin_code": pin, "ip_addr": address.to_string()}))?;
                let mut n = self.network.borrow_mut();
                n.adding = Some("running");
                n.add_error = None;
            }
            "ping" | "remove" => {
                let node: u64 = text("node")?.parse().ok().filter(|id| self.network.borrow().nodes.contains_key(id)).ok_or_else(|| Error::Invalid("unknown node".into()))?;
                self.request(action, if action == "ping" { "ping_node" } else { "remove_node" }, json!({"node_id": node}))?;
            }
            _ => return Err(Error::Unsupported(format!("network.mesh.{action}"))),
        }
        host::changed();
        Ok(())
    }
}

/// `host`, `host:port` or an address, to the address of the WebSocket.
fn websocket(host: &str) -> Option<String> {
    let (scheme, rest) = match host.trim().split_once("://") {
        Some(("https" | "wss", rest)) => ("wss", rest),
        Some((_, rest)) => ("ws", rest),
        None => ("ws", host.trim()),
    };
    let authority = rest.split('/').next().filter(|a| !a.is_empty() && !a.contains(['?', '@', '#', ' ']))?;
    let port = if authority.contains(':') { "" } else { ":5580" };
    Some(format!("{scheme}://{authority}{port}/ws"))
}

impl Driver for Matter {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let url = websocket(config["host"].as_str().unwrap_or_default()).ok_or_else(|| Error::Invalid("the address of the Matter server is required".into()))?;
        let border_router = config["thread_border_router"].as_str().map(str::trim).filter(|a| !a.is_empty()).map(str::to_string);
        if border_router.as_deref().is_some_and(|a| a.len() > 255 || !a.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'))) {
            return Err(Error::Invalid("the address of the Thread border router is not valid".into()));
        }
        let thread_network = config["thread_network"].as_str().map(str::trim).filter(|x| x.len() == 16 && x.bytes().all(|b| b.is_ascii_hexdigit())).map(str::to_string);
        Ok(Self { url, border_router, thread_network, thread_given: Cell::new(None), connection: RefCell::new(None), network: RefCell::default(), sent: Cell::new(0) })
    }

    /// A Matter server tells its version and how many nodes it has at `/health`.
    fn identify(address: &str, announced: Option<&Value>) -> Option<Found> {
        if announced.is_some() {
            return None;
        }
        let (status, health) = host::get_json(&format!("http://{address}:5580/health"), 2000).ok()?;
        let version = health["version"].as_str()?;
        health["node_count"].as_u64()?;
        (status == 200).then(|| Found { model: "Matter Server".into(), firmware: Some(version.into()), ..Found::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.connect()?;
        let n = self.network.borrow();
        let gateway = breezone_module_sdk::device(GATEWAY, "other", &["gateway@1", "network.mesh@1"], "Matter");
        Ok(Described {
            model: "Matter".into(),
            firmware: n.version.clone(),
            identity: None,
            devices: std::iter::once(gateway).chain(n.devices().iter().map(Device::info)).collect(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.connect()?;
        self.give_thread_network();
        let n = self.network.borrow();
        // An unreachable node keeps no state: what it last said may be old.
        let reachable = |d: &Device| n.nodes.get(&d.node).is_some_and(|node| node["available"] != false);
        Ok(std::iter::once((GATEWAY.to_string(), n.gateway(self.border_router.as_deref(), self.thread_network.as_deref())))
            .chain(n.devices().into_iter().filter(reachable).map(|d| (d.reference, d.state)))
            .collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.connect()?;
        if reference == GATEWAY && trait_name == "network.mesh" {
            return self.network_action(action, params);
        }
        let (node, endpoint, commands) = {
            let n = self.network.borrow();
            let device = n.devices().into_iter().find(|d| d.reference == reference).ok_or_else(|| Error::Unsupported(format!("{reference}: unknown device")))?;
            let commands =
                nodes::commands(&n.nodes[&device.node], &device, trait_name, action, params).ok_or_else(|| Error::Unsupported(format!("{reference}: {trait_name}.{action}")))?;
            (device.node, device.endpoint, commands)
        };
        commands.into_iter().try_for_each(|c| self.send(node, endpoint, c))
    }

    fn on_message(&self, subscription: u32, data: &[u8]) -> Result<()> {
        match self.connection.borrow_mut().as_mut() {
            Some((current, heard)) if *current == subscription => *heard = host::now(),
            _ => return Ok(()),
        }
        if self.network.borrow_mut().take(data) {
            host::changed();
        }
        Ok(())
    }

    /// The devices as Breezone understood them. Not the raw attributes: they hold network details.
    fn diagnostic(&self) -> Result<Value> {
        self.connect()?;
        let n = self.network.borrow();
        let devices: Vec<Value> = n.devices().iter().map(|d| json!({"reference": d.reference, "name": d.name, "traits": d.traits, "state": d.state})).collect();
        Ok(json!({ "version": n.version, "devices": devices }))
    }

    fn close(&self) {
        if let Some((subscription, _)) = self.connection.borrow_mut().take() {
            host::unsubscribe(subscription);
        }
    }
}

module!(Matter);

#[cfg(test)]
mod tests;
