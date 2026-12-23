//! A Home Assistant backup, read as it is sent: the outer tar, then the archive of Home Assistant's
//! configuration inside it (encrypted or not, gzipped or not), of which only a few files are read:
//! the registries of `.storage`, the integrations, the scenes and the automations. The history and
//! everything else go by unread. Nothing is ever written to disk.
//!
//! The file is not trusted: names are only compared, never used as paths; every file read has a
//! ceiling, as do the number of entries and the amount of data gone through.

use std::collections::{HashMap, HashSet};
use std::io::{self, BufRead, Read};

use serde::Deserialize;
use serde_json::Value;

use super::ha_rules::{self, Known, Raw};
use super::model::{Addon, Device, Entity, Floor, Home, Integration, Room, Secret};
use super::securetar;

/// Entries of the outer archive (Home Assistant, its add-ons and folders).
const MAX_OUTER: usize = 10_000;
/// Entries of the archive of Home Assistant (custom components, `www`, …).
const MAX_INNER: usize = 500_000;
/// A registry or a YAML file.
const MAX_FILE: u64 = 32 * 1024 * 1024;
/// `backup.json`, `core.config`.
const MAX_SMALL: u64 = 1024 * 1024;
/// What is gone through of the archive of Home Assistant, once deciphered and unzipped.
const MAX_PLAIN: u64 = 64 * 1024 * 1024 * 1024;

#[derive(Debug)]
pub enum ReadError {
    /// Not a tar archive at all.
    NotABackup,
    /// A backup without the configuration of Home Assistant (add-ons only).
    NoHomeAssistant,
    KeyNeeded,
    WrongKey,
    /// Encrypted the oldest way, which Home Assistant itself no longer reads.
    TooOld,
    /// A file over its ceiling.
    TooBig(String),
    /// Cut short, or not what it says.
    Broken(String),
}

impl From<securetar::Error> for ReadError {
    fn from(e: securetar::Error) -> Self {
        match e {
            securetar::Error::KeyNeeded => ReadError::KeyNeeded,
            securetar::Error::WrongKey => ReadError::WrongKey,
            securetar::Error::Unreadable => ReadError::TooOld,
            securetar::Error::Io(e) => ReadError::Broken(e.to_string()),
        }
    }
}

fn broken(e: impl std::fmt::Display) -> ReadError {
    ReadError::Broken(e.to_string())
}

/// The name of an entry, without `./`.
fn clean(path: &[u8]) -> String {
    let mut name = String::from_utf8_lossy(path).into_owned();
    while let Some(rest) = name.strip_prefix("./") {
        name = rest.to_string();
    }
    name
}

/// Reads the home out of a backup.
pub fn read<R: Read>(input: R, key: Option<&str>) -> Result<Home, ReadError> {
    let mut home = Home::default();
    let mut raw = Raw::default();
    let mut found = false;
    let mut outer = tar::Archive::new(input);
    let entries = outer.entries().map_err(|_| ReadError::NotABackup)?;
    for (n, entry) in entries.enumerate() {
        if n >= MAX_OUTER {
            return Err(broken("too many entries"));
        }
        let entry = entry.map_err(|e| if n == 0 { ReadError::NotABackup } else { broken(e) })?;
        let name = clean(&entry.path_bytes());
        match name.as_str() {
            "backup.json" | "snapshot.json" => read_meta(entry, &mut home)?,
            "homeassistant.tar" | "homeassistant.tar.gz" => {
                if found {
                    return Err(broken("two configurations of Home Assistant"));
                }
                found = true;
                let len = entry.size();
                let (plain, encrypted) = securetar::open(entry, len, key)?;
                home.encrypted |= encrypted;
                read_config(plain, &mut home, &mut raw)?;
            }
            _ => {}
        }
    }
    if !found {
        return Err(ReadError::NoHomeAssistant);
    }
    rooms_of_entities(&mut home);
    // Once everything is read: the order of the files is not known.
    ha_rules::read(&mut home, &raw);
    Ok(home)
}

/// A device without a room whose entities are all in one is in that one: many rooms are given to
/// the entities only.
fn rooms_of_entities(home: &mut Home) {
    let mut rooms: HashMap<&str, HashSet<&str>> = HashMap::new();
    for e in &home.entities {
        if let (Some(device), Some(room)) = (&e.device, &e.room) {
            rooms.entry(device).or_default().insert(room);
        }
    }
    for d in home.devices.iter_mut().filter(|d| d.room.is_none()) {
        if let Some(only) = rooms.get(d.id.as_str()).filter(|r| r.len() == 1) {
            d.room = only.iter().next().map(|r| r.to_string());
        }
    }
}

#[derive(Deserialize)]
struct Meta {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    homeassistant: Option<MetaHa>,
    #[serde(default)]
    addons: Vec<MetaAddon>,
}

#[derive(Deserialize)]
struct MetaHa {
    #[serde(default)]
    version: Option<String>,
}

#[derive(Deserialize)]
struct MetaAddon {
    #[serde(default)]
    slug: String,
    #[serde(default)]
    name: String,
}

fn read_meta(entry: impl Read, home: &mut Home) -> Result<(), ReadError> {
    let meta: Meta = serde_json::from_reader(io::BufReader::new(entry.take(MAX_SMALL))).map_err(broken)?;
    home.made_at = meta.date;
    home.version = home.version.take().or(meta.homeassistant.and_then(|h| h.version));
    if home.name.is_none() {
        home.name = meta.name;
    }
    home.addons = meta.addons.into_iter().filter(|a| !a.slug.is_empty()).map(|a| Addon { name: if a.name.is_empty() { a.slug.clone() } else { a.name }, slug: a.slug }).collect();
    Ok(())
}

/// A file of `.storage`: its data under `data`.
#[derive(Deserialize)]
struct Stored<T> {
    data: T,
}

#[derive(Deserialize)]
struct Areas {
    #[serde(default)]
    areas: Vec<HaArea>,
}

#[derive(Deserialize)]
struct HaArea {
    id: String,
    name: String,
    #[serde(default)]
    floor_id: Option<String>,
}

#[derive(Deserialize)]
struct Floors {
    #[serde(default)]
    floors: Vec<HaFloor>,
}

#[derive(Deserialize)]
struct HaFloor {
    floor_id: String,
    name: String,
    #[serde(default)]
    level: Option<i64>,
}

#[derive(Deserialize)]
struct Devices {
    #[serde(default)]
    devices: Vec<HaDevice>,
}

#[derive(Deserialize)]
struct HaDevice {
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    name_by_user: Option<String>,
    #[serde(default)]
    area_id: Option<String>,
    #[serde(default)]
    config_entries: Vec<String>,
    #[serde(default)]
    primary_config_entry: Option<String>,
    #[serde(default)]
    manufacturer: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    identifiers: Vec<Vec<Value>>,
    #[serde(default)]
    connections: Vec<Vec<Value>>,
    #[serde(default)]
    disabled_by: Option<String>,
    #[serde(default)]
    entry_type: Option<String>,
    #[serde(default)]
    configuration_url: Option<String>,
}

#[derive(Deserialize)]
struct Entities {
    #[serde(default)]
    entities: Vec<HaEntity>,
}

#[derive(Deserialize)]
struct HaEntity {
    entity_id: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    unique_id: Value,
    #[serde(default)]
    device_class: Option<String>,
    #[serde(default)]
    original_device_class: Option<String>,
    #[serde(default)]
    unit_of_measurement: Option<String>,
    #[serde(default)]
    entity_category: Option<String>,
    #[serde(default)]
    device_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    original_name: Option<String>,
    #[serde(default)]
    area_id: Option<String>,
    #[serde(default)]
    disabled_by: Option<String>,
}

#[derive(Deserialize)]
struct Entries {
    #[serde(default)]
    entries: Vec<HaEntry>,
}

#[derive(Deserialize)]
struct HaEntry {
    entry_id: String,
    domain: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    data: Value,
    #[serde(default)]
    options: Value,
    #[serde(default)]
    subentries: Value,
    #[serde(default)]
    disabled_by: Option<String>,
    #[serde(default)]
    source: Option<String>,
}

#[derive(Deserialize)]
struct CoreConfig {
    #[serde(default)]
    location_name: Option<String>,
}

fn pairs(list: Vec<Vec<Value>>) -> Vec<(String, String)> {
    let text = |v: &Value| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
    list.into_iter().filter(|p| p.len() == 2).map(|p| (text(&p[0]), text(&p[1]))).collect()
}

/// The address an integration reaches, as most of them keep it: its name or IP only (an address may
/// hold a password, and that of a private calendar is a secret).
fn host_of(data: &Value) -> Option<String> {
    ["host", "ip_address", "url", "base_url"].iter().find_map(|k| data.get(*k).and_then(Value::as_str)).map(super::access::bare_host).filter(|h| !h.is_empty())
}

fn json<T: serde::de::DeserializeOwned>(name: &str, entry: &mut impl Read, size: u64, max: u64) -> Result<T, ReadError> {
    if size > max {
        return Err(ReadError::TooBig(name.to_string()));
    }
    serde_json::from_reader(io::BufReader::new(entry.take(max))).map_err(|e| broken(format!("{name}: {e}")))
}

/// The items of a YAML file made of a list.
fn yaml(name: &str, entry: &mut impl Read, size: u64) -> Result<Vec<Value>, ReadError> {
    if size > MAX_FILE {
        return Err(ReadError::TooBig(name.to_string()));
    }
    // A YAML file the box itself could not read is left out, not the whole backup.
    let list: Vec<serde_yaml::Value> = serde_yaml::from_reader(io::BufReader::new(entry.take(MAX_FILE))).unwrap_or_default();
    Ok(list.into_iter().map(|v| serde_json::to_value(v).unwrap_or(Value::Null)).collect())
}

fn read_config(plain: Box<dyn BufRead + '_>, home: &mut Home, raw: &mut Raw) -> Result<(), ReadError> {
    let mut plain = plain;
    let gzipped = plain.fill_buf().map_err(broken)?.starts_with(&[0x1f, 0x8b]);
    let reader: Box<dyn Read + '_> = if gzipped { Box::new(flate2::bufread::GzDecoder::new(plain)) } else { Box::new(plain) };
    let mut inner = tar::Archive::new(reader.take(MAX_PLAIN));
    for (n, entry) in inner.entries().map_err(broken)?.enumerate() {
        if n >= MAX_INNER {
            return Err(broken("too many files"));
        }
        let mut entry = entry.map_err(broken)?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let full = clean(&entry.path_bytes());
        let name = full.strip_prefix("data/").unwrap_or(&full).to_string();
        let size = entry.size();
        match name.as_str() {
            ".storage/core.config" => {
                let c: Stored<CoreConfig> = json(&name, &mut entry, size, MAX_SMALL)?;
                home.name = c.data.location_name.or(home.name.take());
            }
            ".storage/core.floor_registry" => {
                let f: Stored<Floors> = json(&name, &mut entry, size, MAX_FILE)?;
                home.floors = f.data.floors.into_iter().map(|f| Floor { id: f.floor_id, name: f.name, level: f.level }).collect();
            }
            ".storage/core.area_registry" => {
                let a: Stored<Areas> = json(&name, &mut entry, size, MAX_FILE)?;
                home.rooms = a.data.areas.into_iter().map(|a| Room { id: a.id, name: a.name, floor: a.floor_id }).collect();
            }
            ".storage/core.device_registry" => {
                let d: Stored<Devices> = json(&name, &mut entry, size, MAX_FILE)?;
                home.devices = d
                    .data
                    .devices
                    .into_iter()
                    .filter(|d| d.disabled_by.is_none() && d.entry_type.as_deref() != Some("service"))
                    .map(|d| Device {
                        named: d.name_by_user.is_some(),
                        url: d.configuration_url,
                        name: d.name_by_user.or(d.name).or(d.model.clone()).unwrap_or_else(|| d.id.clone()),
                        integration: d.primary_config_entry.or(d.config_entries.into_iter().next()),
                        id: d.id,
                        room: d.area_id,
                        manufacturer: d.manufacturer,
                        model: d.model,
                        identifiers: pairs(d.identifiers),
                        connections: pairs(d.connections),
                    })
                    .collect();
            }
            ".storage/core.entity_registry" => {
                let e: Stored<Entities> = json(&name, &mut entry, size, MAX_FILE)?;
                let all: Vec<HaEntity> = e.data.entities.into_iter().filter(|e| e.disabled_by.is_none()).collect();
                home.entities = all
                    .iter()
                    .map(|e| Entity { id: e.entity_id.clone(), device: e.device_id.clone(), name: e.name.clone().or(e.original_name.clone()), room: e.area_id.clone() })
                    .collect();
                raw.entities = all
                    .into_iter()
                    .map(|e| Known {
                        entity: e.entity_id,
                        uuid: e.id.unwrap_or_default(),
                        unique_id: e.unique_id.as_str().map_or_else(|| e.unique_id.to_string(), str::to_string),
                        device: e.device_id,
                        room: e.area_id,
                        name: e.name,
                        original_name: e.original_name,
                        class: e.device_class.or(e.original_device_class),
                        unit: e.unit_of_measurement,
                        secondary: e.entity_category.is_some(),
                    })
                    .collect();
            }
            ".storage/core.config_entries" => {
                let e: Stored<Entries> = json(&name, &mut entry, size, MAX_FILE)?;
                home.integrations = e
                    .data
                    .entries
                    .into_iter()
                    // "ignore": found on the network and dismissed by the user, never set up.
                    .filter(|e| e.disabled_by.is_none() && e.source.as_deref() != Some("ignore"))
                    .map(|e| Integration {
                        host: host_of(&e.data),
                        settings: Secret::new(serde_json::json!({"data": e.data, "options": e.options, "subentries": e.subentries}).to_string()),
                        id: e.entry_id,
                        title: e.title,
                        kind: e.domain,
                    })
                    .collect();
            }
            "scenes.yaml" => raw.scenes = yaml(&name, &mut entry, size)?,
            "automations.yaml" => raw.automations = yaml(&name, &mut entry, size)?,
            "home-assistant_v2.db" => home.history = true,
            "zigbee2mqtt/configuration.yaml" => home.zigbee2mqtt_config = true,
            _ => {}
        }
    }
    Ok(())
}
