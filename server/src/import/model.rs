//! What a reader takes out of another box, whatever the box: every source fills this same model,
//! and the report and the import only ever read it.

use serde_json::{json, Value};
use zeroize::Zeroize;

use super::rules::{Do, Note, Rule};
use crate::traits::Label;

/// Where the home comes from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    HomeAssistant,
    Gladys,
    Jeedom,
    Domoticz,
    OpenHab,
}

/// A home read from another box.
#[derive(Debug, Default)]
pub struct Home {
    /// The name the box gives the home.
    pub name: Option<String>,
    /// Its version (`2026.12.1`).
    pub version: Option<String>,
    /// When the backup was made (RFC 3339, as the box writes it).
    pub made_at: Option<String>,
    /// The backup was encrypted.
    pub encrypted: bool,
    pub floors: Vec<Floor>,
    pub rooms: Vec<Room>,
    pub devices: Vec<Device>,
    pub entities: Vec<Entity>,
    pub integrations: Vec<Integration>,
    pub scenes: Vec<Scene>,
    pub automations: Vec<Automation>,
    /// The add-ons of the box (Home Assistant), by name.
    pub addons: Vec<Addon>,
    /// The box has a history, which is never read.
    pub history: bool,
    /// The text files its user described the home in, which are not read.
    pub files: Vec<String>,
    /// Zigbee2MQTT keeps its configuration beside that of the box.
    pub zigbee2mqtt_config: bool,
}

#[derive(Debug, Clone)]
pub struct Floor {
    pub id: String,
    pub name: String,
    pub level: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct Room {
    pub id: String,
    pub name: String,
    pub floor: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// The user gave it this name (else its integration did).
    pub named: bool,
    /// Its room, or the one of all its entities when they are in a single one.
    pub room: Option<String>,
    /// Its own web page (`http://192.168.1.20/`): the address of a device found without one.
    pub url: Option<String>,
    /// The integration that brings it (its main one when several do).
    pub integration: Option<String>,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    /// What identifies it to its integration (its domain and an id: `zha`, `00:17:88:…`).
    pub identifiers: Vec<(String, String)>,
    /// Its network addresses (`["mac", "aa:bb:…"]`).
    pub connections: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct Entity {
    pub id: String,
    pub device: Option<String>,
    pub name: Option<String>,
    pub room: Option<String>,
}

/// An integration of the box: a brand, a bridge, an account.
pub struct Integration {
    pub id: String,
    /// What kind: the domain in Home Assistant (`hue`, `shelly`), whatever the box.
    pub kind: String,
    pub title: String,
    /// The address it reaches, when it has one.
    pub host: Option<String>,
    /// What it was set up with, addresses and secrets included, under the names Home Assistant gives
    /// them (see `Integration::new`): only ever kept in memory.
    pub settings: Secret,
}

impl Integration {
    /// One of a box other than Home Assistant, its settings under the names `access` reads.
    pub fn new(id: impl Into<String>, kind: impl Into<String>, title: impl Into<String>, data: Value) -> Self {
        let host = ["host", "broker"].iter().find_map(|k| data[*k].as_str()).map(super::access::bare_host).filter(|h| !h.is_empty());
        Integration { id: id.into(), kind: kind.into(), title: title.into(), host, settings: Secret::new(json!({ "data": data }).to_string()) }
    }
}

impl std::fmt::Debug for Integration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Integration").field("id", &self.id).field("kind", &self.kind).field("title", &self.title).field("host", &self.host).finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub struct Scene {
    /// Its rank in the box.
    pub id: String,
    pub name: String,
    /// How many entities it sets.
    pub entities: usize,
    pub steps: Vec<Do>,
    /// What cannot be set of it, and why.
    pub left: Vec<Note>,
}

#[derive(Debug, Clone)]
pub struct Automation {
    /// Its rank in the box.
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// What it does, or why it cannot be taken over.
    pub rule: Result<Rule, Label>,
}

#[derive(Debug, Clone)]
pub struct Addon {
    pub slug: String,
    pub name: String,
}

/// Text that must not outlive the import: wiped from memory when dropped, never printed.
#[derive(Default)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: String) -> Self {
        Secret(text)
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}
