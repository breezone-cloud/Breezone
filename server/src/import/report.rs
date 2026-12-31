//! What an import would take from a home read from another box, and how: the report shown before
//! anything is written. It never carries a secret.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::access::{self, Need};
use super::mapping::{self, Fate, Radio};
use super::model::{Home, Integration, Source};
use super::rules::Do;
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
    pub missing: Missing,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Its module is installed and its access is in the backup: nothing to ask.
    Ready,
    /// Its access is in the backup; the import installs its module first.
    Install,
    /// Its access does not carry over (see `need`); the import installs its module if it is missing.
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
    /// To reconnect: what is asked of the user.
    pub need: Option<Need>,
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
    pub id: String,
    pub name: String,
    pub entities: usize,
    /// What it sets that Breezone can set too: none, and it is not taken over.
    pub actions: usize,
    /// Why not all of it.
    pub reason: Option<Label>,
}

#[derive(Debug, Serialize)]
pub struct AutomationOut {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// Why it cannot be taken over; `None`: it can.
    pub reason: Option<Label>,
}

/// What the import does not take.
#[derive(Debug, Serialize)]
pub struct Left {
    pub history: bool,
    pub addons: Vec<String>,
    /// The text files the home is described in.
    pub files: Vec<String>,
}

/// What Breezone has no module for, as its user may ask us for it, with what helps to understand
/// their home: brands, models, versions and numbers only, never a name, an address or an account
/// (the title of an integration is often one).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Missing {
    /// The box it is of.
    #[serde(default)]
    pub source: Source,
    /// The version of the box, and that of this server.
    pub box_version: Option<String>,
    pub breezone: String,
    /// "linux aarch64"
    #[serde(default)]
    pub system: String,
    pub integrations: Vec<MissingIntegration>,
    /// The integrations Breezone knows.
    #[serde(default)]
    pub known: Vec<KnownIntegration>,
    /// The other modules installed here.
    #[serde(default)]
    pub modules: Vec<ModuleVersion>,
    #[serde(default)]
    pub totals: Totals,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnownIntegration {
    pub domain: String,
    /// `None`: a radio network.
    pub module: Option<String>,
    /// That of the module; `None` when it is not installed, or is Breezone itself (Airzone).
    pub version: Option<String>,
    pub devices: usize,
    /// When the backup was read.
    pub status: Status,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleVersion {
    pub id: String,
    pub version: String,
}

/// What the box had, and what Breezone understood of it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Totals {
    pub rooms: usize,
    pub devices: usize,
    pub scenes: usize,
    pub scenes_understood: usize,
    pub automations: usize,
    pub automations_understood: usize,
}

impl Missing {
    /// The versions as they are now: the import installs modules, and Breezone may be updated since.
    pub fn refresh(&mut self) {
        self.breezone = env!("CARGO_PKG_VERSION").into();
        self.system = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
        for k in &mut self.known {
            k.version = k.module.as_deref().and_then(crate::modules::manifest).map(|m| m.version.clone());
        }
        self.modules = crate::modules::manifests()
            .filter(|m| !self.known.iter().any(|k| k.module.as_deref() == Some(m.id.as_str())))
            .map(|m| ModuleVersion { id: m.id.clone(), version: m.version.clone() })
            .collect();
        self.modules.sort_by(|a, b| a.id.cmp(&b.id));
    }
}

/// The integrations Breezone knows, by domain, those with the most devices first.
fn known(home: &Home) -> Vec<KnownIntegration> {
    let mut out: Vec<KnownIntegration> = vec![];
    for i in &home.integrations {
        let fate = mapping::fate(&i.kind);
        if matches!(fate, None | Some(Fate::Ignored)) {
            continue;
        }
        // The devices of Zigbee2MQTT count for its network, below.
        let devices = home.devices.iter().filter(|d| d.integration.as_ref() == Some(&i.id) && !mapping::is_zigbee2mqtt(&d.identifiers)).count();
        if let Some(k) = out.iter_mut().find(|k| k.domain == i.kind) {
            k.devices += devices;
            continue;
        }
        let Outcome { status, module, .. } = outcome(fate, home, i);
        out.push(KnownIntegration { domain: i.kind.clone(), module, version: None, devices, status });
    }
    let zigbee = home.devices.iter().filter(|d| mapping::is_zigbee2mqtt(&d.identifiers)).count();
    if zigbee > 0 {
        out.push(KnownIntegration { domain: mapping::ZIGBEE2MQTT.into(), module: None, version: None, devices: zigbee, status: Status::Radio });
    }
    out.sort_by(|a, b| b.devices.cmp(&a.devices).then_with(|| a.domain.cmp(&b.domain)));
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MissingIntegration {
    pub domain: String,
    pub devices: usize,
    pub models: Vec<String>,
}

/// Models told of an integration.
const MAX_MODELS: usize = 5;

/// The integrations with devices and no module, those with the most devices first.
pub fn missing(source: Source, home: &Home) -> Missing {
    let mut integrations: Vec<MissingIntegration> = vec![];
    for i in home.integrations.iter().filter(|i| mapping::fate(&i.kind).is_none()) {
        for d in home.devices.iter().filter(|d| d.integration.as_ref() == Some(&i.id)) {
            let n = integrations.iter().position(|m| m.domain == i.kind).unwrap_or_else(|| {
                integrations.push(MissingIntegration { domain: i.kind.clone(), devices: 0, models: vec![] });
                integrations.len() - 1
            });
            let m = &mut integrations[n];
            m.devices += 1;
            let maker = d.manufacturer.as_deref().unwrap_or("").trim();
            let model = d.model.as_deref().unwrap_or("").trim();
            let model = if model.starts_with(maker) { model.to_string() } else { format!("{maker} {model}").trim().to_string() };
            let model: String = model.chars().take(60).collect();
            if !model.is_empty() && m.models.len() < MAX_MODELS && !m.models.contains(&model) {
                m.models.push(model);
            }
        }
    }
    integrations.sort_by(|a, b| b.devices.cmp(&a.devices).then_with(|| a.domain.cmp(&b.domain)));
    let totals = Totals {
        rooms: home.rooms.len(),
        devices: home.devices.len(),
        scenes: home.scenes.len(),
        scenes_understood: home.scenes.iter().filter(|s| !s.steps.is_empty()).count(),
        automations: home.automations.len(),
        automations_understood: home.automations.iter().filter(|a| a.rule.is_ok()).count(),
    };
    let mut out = Missing { source, box_version: home.version.clone(), integrations, known: known(home), totals, ..Default::default() };
    out.refresh();
    out
}

struct Outcome {
    status: Status,
    module: Option<String>,
    module_name: Option<Label>,
    radio: Option<Radio>,
    need: Option<Need>,
}

fn outcome(fate: Option<Fate>, home: &Home, i: &Integration) -> Outcome {
    let (status, module, radio, need) = match fate {
        Some(Fate::Module(id)) => {
            let installed = crate::modules::manifest(id).is_some();
            match (access::of(home, i).is_empty(), installed) {
                (true, _) => (Status::Reconnect, Some(id), None, Some(access::need(id))),
                (false, true) => (Status::Ready, Some(id), None, None),
                (false, false) => (Status::Install, Some(id), None, None),
            }
        }
        Some(Fate::Webserver) if access::webserver(i).is_some() => (Status::Ready, Some(crate::cloud::ACCOUNT), None, None),
        Some(Fate::Webserver) => (Status::Reconnect, Some(crate::cloud::ACCOUNT), None, Some(Need::Address)),
        Some(Fate::AirzoneAccount) => (Status::Reconnect, Some(crate::cloud::ACCOUNT), None, Some(Need::Account)),
        Some(Fate::Radio(r)) => (Status::Radio, None, Some(r), None),
        Some(Fate::Ignored) | None => (Status::Unsupported, None, None, None),
    };
    Outcome { status, module_name: module.and_then(crate::modules::manifest).map(|m| m.name.clone()), module: module.map(Into::into), radio, need }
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
            Some(Fate::Module(_) | Fate::Webserver | Fate::AirzoneAccount) => taken += 1,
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
            let Outcome { status, module, module_name, radio, need } = outcome(fate, home, i);
            Some(IntegrationOut { id: i.id.clone(), domain: i.kind.clone(), title: i.title.clone(), host: i.host.clone(), devices, module, module_name, radio, status, need })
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
        scenes: home
            .scenes
            .iter()
            .map(|s| SceneOut {
                id: s.id.clone(),
                name: s.name.clone(),
                entities: s.entities,
                actions: s.steps.iter().filter(|s| matches!(s, Do::Drive { .. })).count(),
                reason: s.left.first().map(|n| n.reason.clone()),
            })
            .collect(),
        automations: home
            .automations
            .iter()
            .map(|a| AutomationOut { id: a.id.clone(), name: a.name.clone(), enabled: a.enabled, reason: a.rule.as_ref().err().cloned() })
            .collect(),
        left: Left { history: home.history, addons: home.addons.iter().map(|a| a.name.clone()).collect(), files: home.files.clone() },
        missing: missing(source, home),
    }
}
