//! What an import would take from a home read from another box, and how: the report shown before
//! anything is written. It never carries a secret.

use std::collections::HashMap;

use serde::Serialize;

use super::mapping::{self, Fate, Radio};
use super::model::{Home, Source};
use crate::modules::manifest::Role;
use crate::traits::Label;

#[derive(Debug, Serialize)]
pub struct Report {
    pub id: String,
    pub source: Source,
    pub home: About,
    /// By level, lowest first.
    pub floors: Vec<FloorOut>,
    pub rooms: Vec<RoomOut>,
    pub devices: Counts,
    pub integrations: Vec<IntegrationOut>,
    pub radios: Radios,
    pub scenes: Vec<SceneOut>,
    pub automations: Vec<AutomationOut>,
    pub left: Left,
}

#[derive(Debug, Serialize)]
pub struct About {
    pub name: Option<String>,
    pub version: Option<String>,
    pub made_at: Option<String>,
    pub encrypted: bool,
}

#[derive(Debug, Serialize)]
pub struct FloorOut {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize)]
pub struct RoomOut {
    pub id: String,
    pub name: String,
    /// The name of its floor.
    pub floor: Option<String>,
    pub devices: usize,
}

#[derive(Debug, Serialize)]
pub struct Counts {
    pub total: usize,
    /// Those a module, a radio network or Breezone itself takes over.
    pub taken: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Its module is installed: nothing to ask.
    Ready,
    /// Its module is to be installed first.
    Install,
    /// Its module is installed but goes through an account, to connect again.
    Reconnect,
    /// A radio network, moved or paired again (see `radios`).
    Radio,
    /// No module for it yet.
    Unsupported,
}

#[derive(Debug, Serialize)]
pub struct IntegrationOut {
    pub id: String,
    /// The domain in Home Assistant.
    pub domain: String,
    pub title: String,
    pub host: Option<String>,
    pub devices: usize,
    pub module: Option<String>,
    /// Its name, when it is installed.
    pub module_name: Option<Label>,
    pub radio: Option<Radio>,
    pub status: Status,
}

#[derive(Debug, Default, Serialize)]
pub struct Radios {
    pub zigbee2mqtt: usize,
    pub zha: usize,
    pub zwave_js: usize,
    pub matter: usize,
    /// The configuration of Zigbee2MQTT is in the backup (to move its network as it is).
    pub zigbee2mqtt_config: bool,
}

#[derive(Debug, Serialize)]
pub struct SceneOut {
    pub name: String,
    pub entities: usize,
}

#[derive(Debug, Serialize)]
pub struct AutomationOut {
    pub name: String,
    pub enabled: bool,
}

/// What the import does not take.
#[derive(Debug, Serialize)]
pub struct Left {
    pub history: bool,
    pub addons: Vec<String>,
}

fn status(fate: Option<Fate>) -> (Status, Option<String>, Option<Label>, Option<Radio>) {
    match fate {
        Some(Fate::Module(id)) => match crate::modules::manifest(id) {
            Some(m) if m.has(Role::Account) => (Status::Reconnect, Some(id.into()), Some(m.name.clone()), None),
            Some(m) => (Status::Ready, Some(id.into()), Some(m.name.clone()), None),
            None => (Status::Install, Some(id.into()), None, None),
        },
        Some(Fate::Builtin) => (Status::Reconnect, None, None, None),
        Some(Fate::Radio(r)) => (Status::Radio, None, None, Some(r)),
        Some(Fate::Ignored) | None => (Status::Unsupported, None, None, None),
    }
}

pub fn build(id: String, source: Source, home: &Home) -> Report {
    let kinds: HashMap<&str, &str> = home.integrations.iter().map(|i| (i.id.as_str(), i.kind.as_str())).collect();
    let mut per_integration: HashMap<&str, usize> = HashMap::new();
    let mut per_room: HashMap<&str, usize> = HashMap::new();
    let mut radios = Radios { zigbee2mqtt_config: home.zigbee2mqtt_config, ..Default::default() };
    let mut taken = 0;
    for d in &home.devices {
        if let Some(room) = &d.room {
            *per_room.entry(room).or_default() += 1;
        }
        // Zigbee2MQTT gives its devices through MQTT: they count for its network, not for MQTT.
        let fate = if mapping::is_zigbee2mqtt(&d.identifiers) {
            Some(Fate::Radio(Radio::Zigbee2mqtt))
        } else {
            if let Some(entry) = &d.integration {
                *per_integration.entry(entry).or_default() += 1;
            }
            d.integration.as_deref().and_then(|e| kinds.get(e)).and_then(|k| mapping::fate(k))
        };
        match fate {
            Some(Fate::Radio(r)) => {
                taken += 1;
                *match r {
                    Radio::Zigbee2mqtt => &mut radios.zigbee2mqtt,
                    Radio::Zha => &mut radios.zha,
                    Radio::ZwaveJs => &mut radios.zwave_js,
                    Radio::Matter => &mut radios.matter,
                } += 1;
            }
            Some(Fate::Module(_) | Fate::Builtin) => taken += 1,
            Some(Fate::Ignored) | None => {}
        }
    }

    let mut floors: Vec<_> = home.floors.iter().collect();
    floors.sort_by_key(|f| (f.level.unwrap_or(i64::MAX), f.name.to_lowercase()));
    let floor_name: HashMap<&str, &str> = home.floors.iter().map(|f| (f.id.as_str(), f.name.as_str())).collect();

    let mut integrations: Vec<IntegrationOut> = home
        .integrations
        .iter()
        .filter_map(|i| {
            let fate = mapping::fate(&i.kind);
            let devices = per_integration.get(i.id.as_str()).copied().unwrap_or(0);
            if fate == Some(Fate::Ignored) || (fate.is_none() && devices == 0) {
                return None;
            }
            let (status, module, module_name, radio) = status(fate);
            Some(IntegrationOut { id: i.id.clone(), domain: i.kind.clone(), title: i.title.clone(), host: i.host.clone(), devices, module, module_name, radio, status })
        })
        .collect();
    integrations.sort_by(|a, b| b.devices.cmp(&a.devices).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())));

    Report {
        id,
        source,
        home: About { name: home.name.clone(), version: home.version.clone(), made_at: home.made_at.clone(), encrypted: home.encrypted },
        floors: floors.iter().map(|f| FloorOut { id: f.id.clone(), name: f.name.clone() }).collect(),
        rooms: home
            .rooms
            .iter()
            .map(|r| RoomOut {
                id: r.id.clone(),
                name: r.name.clone(),
                floor: r.floor.as_deref().and_then(|f| floor_name.get(f)).map(|f| f.to_string()),
                devices: per_room.get(r.id.as_str()).copied().unwrap_or(0),
            })
            .collect(),
        devices: Counts { total: home.devices.len(), taken },
        integrations,
        radios,
        scenes: home.scenes.iter().map(|s| SceneOut { name: s.name.clone(), entities: s.entities.len() }).collect(),
        automations: home.automations.iter().map(|a| AutomationOut { name: a.name.clone(), enabled: a.enabled }).collect(),
        left: Left { history: home.history, addons: home.addons.iter().map(|a| a.name.clone()).collect() },
    }
}
