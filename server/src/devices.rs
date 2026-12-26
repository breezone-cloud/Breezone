//! The devices of the home (ADR 0013), whatever their source: an Airzone zone (trait
//! `climate.zone@1`) or a device of a module (a Shelly relay, a Hue light…). What the API, the
//! automations, the routines, the timers and the surplus steering read and drive.
//!
//! The zones are recorded as devices by the hub when it learns them ([`zone_refs`]); the devices of
//! the modules by their source when it is read. Listing them writes nothing.

use crate::db::{self, Db};
use crate::drivers::SourceDevice;
use crate::error::{ApiError, ApiResult};
use crate::hub::{InstallationView, ZoneView};
use crate::AppState;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct DeviceView {
    pub id: i64,
    /// Main trait ("climate.zone").
    pub kind: String,
    /// `trait@version` the device has.
    pub traits: Vec<String>,
    /// Driver that provides it: "airzone", or the id of a module.
    pub source: String,
    /// Configured source (drivers other than Airzone).
    pub source_id: Option<i64>,
    pub installation_id: Option<i64>,
    /// The other Breezone server that shares it (`node.id` of its installations), none for a
    /// device of this server.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<i64>,
    /// Where to find it in its source (Airzone: `{system_id, zone_id}`).
    pub reference: Value,
    /// Custom name, else the one given by the source.
    pub name: String,
    pub room_id: Option<i64>,
    /// For an energy measure: what it stands for ("grid", "grid_backup", "solar", "battery", "consumption").
    pub role: Option<String>,
    /// What a "consumption" measure measures.
    pub measures: Measures,
    pub position: i64,
    /// The source currently provides it (a zone removed from its installation is not).
    pub available: bool,
    /// Values of its traits (fields described in the catalog).
    pub state: Value,
    /// The user who asked may drive it (set by [`for_user`]; `true` inside the server).
    pub can_control: bool,
    /// What a plug feeds: one of [`USAGES`] (« light » also shows it with the lights).
    pub usage: Option<String>,
    /// Left on by « all off », the scenes and the automations.
    pub keep_on: bool,
    /// Switched off after so many minutes on without a break.
    pub auto_off: Option<i64>,
    /// A switch on the home.
    pub favorite: bool,
    /// Openings: left out of « open all » and of the groups of the automations and the timers
    /// (driven one by one, or when named); a gate or a garage door is unless told otherwise.
    pub apart: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Measures {
    pub device_id: Option<i64>,
    pub room_id: Option<i64>,
    /// Its name on the energy page, over that of what it measures.
    pub label: Option<String>,
}

impl DeviceView {
    pub fn has_trait(&self, id: &str) -> bool {
        self.traits.iter().any(|t| t == id)
    }

    /// The version of the trait `name` it has, whatever it is.
    pub fn trait_version(&self, name: &str) -> Option<u32> {
        self.traits.iter().find_map(|t| t.split_once('@').filter(|(n, _)| *n == name)?.1.parse().ok())
    }

    /// The trait `name`, at the version it has, as the catalog describes it.
    pub fn trait_def(&self, name: &str) -> Option<&'static crate::traits::Trait> {
        crate::traits::get(name, self.trait_version(name)?)
    }

    /// Every trait it has that the catalog describes.
    pub fn trait_defs(&self) -> impl Iterator<Item = &'static crate::traits::Trait> + '_ {
        self.traits.iter().filter_map(|t| {
            let (name, version) = t.split_once('@')?;
            crate::traits::get(name, version.parse().ok()?)
        })
    }
}

/// The zone an Airzone device stands for, written `installation/system/zone` in its `source_ref`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ZoneRef {
    pub installation_id: i64,
    pub system_id: i64,
    pub zone_id: i64,
}

/// The source of the devices that stand for Airzone zones.
pub const ZONE_SOURCE: &str = "airzone";

impl ZoneRef {
    /// The zone a device row stands for, if it stands for one.
    pub fn of_device(d: &db::Device) -> Option<Self> {
        Self::of(d.installation_id, &d.source_ref).filter(|_| d.source == ZONE_SOURCE)
    }

    /// Read from the device's installation and its `source_ref`.
    pub fn of(installation_id: Option<i64>, source_ref: &str) -> Option<Self> {
        let installation_id = installation_id?;
        match source_ref.split('/').collect::<Vec<_>>()[..] {
            [_, system, zone] => Some(Self { installation_id, system_id: system.parse().ok()?, zone_id: zone.parse().ok()? }),
            _ => None,
        }
    }

    pub fn source_ref(self) -> String {
        format!("{}/{}/{}", self.installation_id, self.system_id, self.zone_id)
    }
}

/// The kinds of openings left out of the commands of them all unless told otherwise.
pub const APART_KINDS: &[&str] = &["gate", "garage"];

/// Whether an opening is left out of the commands of them all.
pub fn apart(kind: &str, set: Option<bool>) -> bool {
    set.unwrap_or_else(|| APART_KINDS.contains(&kind))
}

/// What a plug may feed (its icon; « light » also shows it with the lights).
pub const USAGES: &[&str] = &["light", "heater", "fan", "appliance", "media", "pump", "fridge", "other"];

/// The longest a safety stop waits (a day).
pub const AUTO_OFF_MAX: i64 = 24 * 60;

/// An action a device kept on is spared from when it does not come from its own controls: a relay
/// switched off.
pub fn spared(view: &DeviceView, input: &ActionInput) -> bool {
    view.keep_on && input.trait_name == "switch.relay" && input.action == "set" && input.params.get("on") == Some(&Value::Bool(false))
}

/// Roles of an energy measure.
pub const ROLES: &[&str] = &["grid", "grid_backup", "solar", "battery", "consumption"];

fn zone_ref(installation_id: i64, system_id: i64, zone_id: i64) -> String {
    ZoneRef { installation_id, system_id, zone_id }.source_ref()
}

/// The zones of an installation, as the hub records them as devices (`source_ref`, installation,
/// kind).
pub fn zone_refs(installation: &InstallationView) -> Vec<(String, Option<i64>, &'static str)> {
    installation.zones.iter().map(|z| (zone_ref(installation.id, z.system_id, z.zone_id), Some(installation.id), "climate.zone")).collect()
}

/// State of a zone as the trait `climate.zone@1` describes it.
fn climate_state(z: &ZoneView) -> Value {
    json!({
        "on": z.on,
        "room_temp": z.room_temp,
        "humidity": z.humidity,
        "setpoint": z.setpoint,
        "cool_setpoint": z.cool_setpoint,
        "heat_setpoint": z.heat_setpoint,
        "mode": z.mode,
        "speed": z.speed,
        "sleep": z.sleep,
        "demand": z.demand,
        "air_quality": z.air_quality.as_ref().and_then(|a| a.level),
    })
}

/// What a device is now, from its row and what its source says of it (the zone of its
/// installation, or the device of its module).
fn view(d: db::Device, zone: Option<&ZoneView>, from_source: Option<SourceDevice>) -> DeviceView {
    let mut v = DeviceView {
        traits: vec![format!("{}@1", d.kind)],
        name: d.name.clone().or_else(|| d.source_name.clone()).unwrap_or_else(|| d.source_ref.clone()),
        reference: json!(d.source_ref),
        available: false,
        state: Value::Null,
        id: d.id,
        source_id: d.source_id,
        installation_id: None,
        node_id: None,
        room_id: d.room_id,
        role: d.role.clone(),
        measures: Measures { device_id: d.measures_device_id, room_id: d.measures_room_id, label: d.energy_label.clone() },
        position: d.position,
        can_control: true,
        usage: d.usage.clone(),
        keep_on: d.keep_on,
        auto_off: d.auto_off,
        favorite: d.favorite,
        apart: apart(&d.kind, d.apart),
        kind: d.kind,
        source: d.source,
    };
    match (d.source_id, from_source) {
        (Some(_), Some(sd)) => {
            v.traits = sd.info.traits;
            v.reference = Value::String(sd.info.reference);
            v.name = d.name.unwrap_or(sd.info.name);
            v.available = sd.online;
            v.state = sd.state.map(Value::Object).unwrap_or(Value::Null);
        }
        // Its source no longer lists it (or is gone): kept, unavailable.
        (Some(_), None) => v.reference = json!(d.source_ref.split_once('/').map(|(_, r)| r).unwrap_or(&d.source_ref)),
        (None, _) => {
            v.installation_id = d.installation_id;
            if let Some(z) = ZoneRef::of(d.installation_id, &d.source_ref) {
                v.reference = json!({ "system_id": z.system_id, "zone_id": z.zone_id });
            }
            if let Some(z) = zone {
                v.name = d.name.unwrap_or_else(|| z.name.clone());
                v.available = true;
                v.state = climate_state(z);
            }
        }
    }
    v
}

fn source_key(source_id: i64, reference: &str) -> String {
    format!("{source_id}/{reference}")
}

/// Every device with its state.
pub async fn list(state: &AppState) -> ApiResult<Vec<DeviceView>> {
    let zones: HashMap<String, ZoneView> =
        state.hub.snapshot().await.into_iter().flat_map(|i| i.zones.into_iter().map(move |z| (zone_ref(i.id, z.system_id, z.zone_id), z))).collect();
    let mut sources: HashMap<String, SourceDevice> = state.drivers.devices().await.into_iter().map(|d| (source_key(d.source_id, &d.info.reference), d)).collect();
    let nodes = state.drivers.node_sources().await;
    // What a source says of a device is moved into its view: a reference starts with the id of
    // its source, so no two rows of sources share one.
    Ok(db::list_devices(&state.db)
        .await?
        .into_iter()
        .map(|d| {
            let zone = zones.get(&d.source_ref).filter(|_| d.source == ZONE_SOURCE);
            let from_source = d.source_id.and_then(|_| sources.remove(&d.source_ref));
            let mut v = view(d, zone, from_source);
            v.node_id = v.source_id.and_then(|s| nodes.get(&s).copied());
            v
        })
        .collect())
}

/// One device with its state.
pub async fn get(state: &AppState, id: i64) -> ApiResult<Option<DeviceView>> {
    let Some(d) = db::device_by_id(&state.db, id).await? else { return Ok(None) };
    let from_source = match d.source_id {
        Some(_) => state.drivers.device(&d.source_ref).await,
        None => None,
    };
    let zone = match ZoneRef::of_device(&d) {
        Some(z) => state.hub.zone(z.installation_id, z.system_id, z.zone_id).await,
        None => None,
    };
    let mut v = view(d, zone.as_ref(), from_source);
    if let Some(s) = v.source_id {
        v.node_id = state.drivers.node_sources().await.get(&s).copied();
    }
    Ok(Some(v))
}

/// The type of a device, as the clients group them (`deviceType` of the web, keep them alike): one
/// of [`TYPES`].
pub fn type_of(kind: &str, traits: &[String]) -> &'static str {
    let has = |prefix: &str| kind.starts_with(prefix) || traits.iter().any(|t| t.starts_with(prefix));
    match kind {
        "shutter" => return "shutter",
        "window" => return "window",
        "door" => return "door",
        _ => {}
    }
    if has("climate.") {
        "climate"
    } else if has("ev.charger") {
        "charger"
    } else if has("light") {
        "light"
    } else if has("cover.") {
        "shutter"
    } else if has("ventilation.unit") {
        "ventilation"
    } else if has("ventilation.room") {
        "room-air"
    } else if has("switch.") {
        "switch"
    } else if has("energy.battery") {
        "battery"
    } else if has("solar.") {
        "solar"
    } else if has("energy.") {
        "energy"
    } else if has("environment.") || has("sensor.") {
        "sensor"
    } else if has("camera") {
        "camera"
    } else if has("media.player") {
        "speaker"
    } else if kind == "remote" || has("button") || has("remote.codes") {
        "remote"
    } else {
        "other"
    }
}

/// The types a grant may name.
pub const TYPES: &[&str] = &[
    "climate",
    "charger",
    "light",
    "shutter",
    "window",
    "door",
    "ventilation",
    "room-air",
    "switch",
    "solar",
    "battery",
    "energy",
    "sensor",
    "camera",
    "speaker",
    "remote",
    "other",
];

/// A device of a module, as an access to it is judged.
pub fn module_device(d: &DeviceView) -> crate::access::ModuleDevice {
    crate::access::ModuleDevice { id: d.id, room_id: d.room_id, kind: type_of(&d.kind, &d.traits) }
}

/// The devices as a user sees them (the zones too), each saying whether they may drive it.
pub fn for_user(devices: Vec<DeviceView>, access: &crate::access::Access) -> Vec<DeviceView> {
    devices
        .into_iter()
        .filter(|d| access.can_view_module(&module_device(d)))
        .map(|mut d| {
            d.can_control = access.can_control_module(&module_device(&d));
            d
        })
        .collect()
}

/// The installation each device belongs to (`None`: a device of a module).
pub async fn installations(db: &Db) -> sqlx::Result<HashMap<i64, Option<i64>>> {
    Ok(db::list_devices(db).await?.into_iter().map(|d| (d.id, d.installation_id)).collect())
}

#[derive(Debug, Clone, Deserialize)]
pub struct ActionInput {
    #[serde(rename = "trait")]
    pub trait_name: String,
    pub action: String,
    #[serde(default)]
    pub params: Map<String, Value>,
}

/// Checks parameters against the catalog: an unknown one is refused (422, ADR 0012), a missing or
/// mistyped one too (400), and one outside the bounds or the choices the device tells in its
/// state (a generic trait), when it tells them.
fn check_params(action: &crate::traits::Action, params: &Map<String, Value>, state: &Value) -> ApiResult<()> {
    let unknown: Vec<String> = params.keys().filter(|k| !action.params.iter().any(|p| &p.name == *k)).cloned().collect();
    if !unknown.is_empty() {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            crate::text!(
                "Ce serveur (Breezone {0}) ne sait pas appliquer : {1}. Mettez-le à jour.",
                "This server (Breezone {0}) cannot apply: {1}. Update it.",
                "Este servidor (Breezone {0}) no sabe aplicar: {1}. Actualícelo.",
                env!("CARGO_PKG_VERSION"),
                unknown.join(", ")
            ),
        )
        .with_detail("code", "unsupported")
        .with_detail("unsupported", &unknown));
    }
    for p in &action.params {
        match params.get(&p.name) {
            None | Some(Value::Null) if !p.optional => return Err(ApiError::bad_request(format!("`{}` is required", p.name))),
            None | Some(Value::Null) => {}
            Some(v) => {
                let ok = match p.kind.as_str() {
                    "bool" => v.is_boolean(),
                    "integer" => v.is_i64() || v.is_u64(),
                    "number" => v.is_number(),
                    "enum" => v.as_str().is_some_and(|s| p.values.iter().any(|x| x == s)),
                    "list" => v.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
                    "objects" => v.as_array().is_some_and(|a| a.iter().all(Value::is_object)),
                    _ => v.is_string(),
                };
                let told = |from: &Option<String>| from.as_ref().and_then(|f| state.get(f)).filter(|v| !v.is_null());
                let min = told(&p.min_from).and_then(Value::as_f64).or(p.min);
                let max = told(&p.max_from).and_then(Value::as_f64).or(p.max);
                let in_range = v.as_f64().is_none_or(|x| min.is_none_or(|m| x >= m) && max.is_none_or(|m| x <= m));
                let a_choice = told(&p.values_from).and_then(Value::as_array).is_none_or(|choices| choices.contains(v));
                if !ok || !in_range || !a_choice {
                    return Err(ApiError::bad_request(format!("invalid `{}`", p.name)));
                }
            }
        }
    }
    Ok(())
}

/// What needs an administrator, however it is asked (now, later, by a scene, from another server):
/// adding devices to a radio network or removing them, and naming an address of the local network
/// as the cover of a track (Breezone would fetch it, see `api::relay`).
pub fn beyond_driving(trait_name: &str, action: &str, params: &Map<String, Value>) -> bool {
    let network = match trait_name {
        "network.mesh" => true,
        "zigbee.bridge" => action == "pair",
        _ => false,
    };
    network || params.iter().any(|(k, v)| names_a_cover_here(k, v))
}

/// A cover on the local network, in the parameters or in the JSON one of them holds (the songs of
/// a scenario of the ambience table).
fn names_a_cover_here(key: &str, value: &Value) -> bool {
    match value {
        Value::String(s) if key == "art" => crate::api::relay::on_the_network(s.trim()),
        Value::String(s) if s.trim_start().starts_with(['{', '[']) => serde_json::from_str::<Value>(s).is_ok_and(|v| !v.is_string() && names_a_cover_here(key, &v)),
        Value::Array(list) => list.iter().any(|v| names_a_cover_here(key, v)),
        Value::Object(map) => map.iter().any(|(k, v)| names_a_cover_here(k, v)),
        _ => false,
    }
}

/// The action of a trait the device has, its parameters checked against the catalog.
pub fn check_action(view: &DeviceView, input: &ActionInput) -> ApiResult<()> {
    let action = view.trait_def(&input.trait_name).and_then(|t| t.action(&input.action)).ok_or_else(|| {
        ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, format!("{}.{} is not an action of this device", input.trait_name, input.action)).with_detail("code", "unsupported")
    })?;
    check_params(action, &input.params, &view.state)
}

/// Applies a checked action to a device, whatever its source. The rights of `actor` were checked
/// by the caller.
/// What names a device among the actions Breezone sent (`Hub::note_action`).
pub fn action_key(view: &DeviceView) -> String {
    match (view.installation_id, view.reference["system_id"].as_i64(), view.reference["zone_id"].as_i64()) {
        (Some(inst), Some(system_id), Some(zone_id)) => zone_key(inst, system_id, zone_id),
        _ => format!("device:{}", view.id),
    }
}

pub fn zone_key(installation_id: i64, system_id: i64, zone_id: i64) -> String {
    format!("zone:{installation_id}:{system_id}:{zone_id}")
}

pub async fn apply(state: &AppState, view: &DeviceView, input: &ActionInput, actor: &str) -> ApiResult<()> {
    match (view.installation_id, view.source_id) {
        (Some(inst), _) => {
            let (Some(system_id), Some(zone_id)) = (view.reference["system_id"].as_i64(), view.reference["zone_id"].as_i64()) else {
                return Err(ApiError::not_found("zone not found"));
            };
            let cmd = crate::hub::ZoneCommand::from_value_strict(Value::Object(input.params.clone()))?;
            state.hub.control(inst, system_id, zone_id, &cmd, actor).await?;
            Ok(())
        }
        (None, Some(source_id)) => {
            let reference = view.reference.as_str().unwrap_or_default();
            state.hub.note_action(&action_key(view));
            Ok(state.drivers.act(source_id, reference, &input.trait_name, &input.action, &input.params).await?)
        }
        (None, None) => Err(ApiError::not_found("device not found")),
    }
}

/// Checks and applies an action to a device (a routine, a timer). The rights of `actor` were
/// checked by the caller.
pub async fn act(state: &AppState, id: i64, input: &ActionInput, actor: &str) -> ApiResult<()> {
    let view = get(state, id).await?.ok_or_else(|| ApiError::not_found("device not found"))?;
    check_action(&view, input)?;
    apply(state, &view, input, actor).await
}

/// Like [`act`], for what drives many devices at once (a scene, a group): a device kept on stays on.
pub async fn act_unless_kept(state: &AppState, id: i64, input: &ActionInput, actor: &str) -> ApiResult<()> {
    let view = get(state, id).await?.ok_or_else(|| ApiError::not_found("device not found"))?;
    if spared(&view, input) {
        return Ok(());
    }
    check_action(&view, input)?;
    apply(state, &view, input, actor).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn zone_ref_round_trips_and_needs_an_installation() {
        let z = ZoneRef { installation_id: 3, system_id: 1, zone_id: 7 };
        assert_eq!(z.source_ref(), "3/1/7");
        assert_eq!(ZoneRef::of(Some(3), "3/1/7"), Some(z));
        assert_eq!(ZoneRef::of(None, "3/1/7"), None, "a source's device has no installation");
        assert_eq!(ZoneRef::of(Some(3), "12/switch:0"), None);
        assert_eq!(ZoneRef::of(Some(3), "3/x/7"), None);
    }

    fn params(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn a_device_its_source_does_not_list_keeps_its_last_name() {
        let row = |name: Option<&str>, source_name: Option<&str>| db::Device {
            id: 7,
            source: "hue".into(),
            source_ref: "14/25".into(),
            installation_id: None,
            kind: "light".into(),
            name: name.map(Into::into),
            room_id: None,
            position: 0,
            created_at: 0,
            source_id: Some(14),
            role: None,
            measures_device_id: None,
            measures_room_id: None,
            energy_label: None,
            source_name: source_name.map(Into::into),
            usage: None,
            keep_on: false,
            auto_off: None,
            favorite: false,
            apart: None,
        };
        let unanswered = view(row(None, Some("Hue color spot 1")), None, None);
        assert_eq!((unanswered.name.as_str(), unanswered.available), ("Hue color spot 1", false));
        assert_eq!(view(row(Some("Spot"), Some("Hue color spot 1")), None, None).name, "Spot", "the name given here comes first");
        assert_eq!(view(row(None, None), None, None).name, "14/25", "never read: its reference");
    }

    #[test]
    fn what_needs_an_administrator_is_told_from_driving() {
        let beyond = |t: &str, a: &str, p: Value| beyond_driving(t, a, &params(p));
        assert!(beyond("network.mesh", "remove", json!({"node": "12"})));
        assert!(beyond("zigbee.bridge", "pair", json!({"on": true})));
        assert!(!beyond("light", "set", json!({"on": true})));
        let play = |art: &str| beyond("media.player", "play_url", json!({"url": "/media/a.mp3", "art": art}));
        assert!(play("http://192.168.1.50/relay/0?turn=on") && play(" HTTP://camera.local/snapshot.jpg"));
        assert!(!play("/media/relay/1/2/3/a.jpg") && !play("https://i.scdn.co/image/a"));
        let scenario = |art: &str| beyond("audio.mixer", "save_scenario", json!({"definition": json!({"name": "S", "steps": [{"songs": [{"art": art}]}]}).to_string()}));
        assert!(scenario("http://10.0.0.4/x") && !scenario("/media/a.jpg"));
    }

    #[test]
    fn a_generic_setting_stays_within_what_the_device_tells() {
        let number = crate::traits::get("generic.number", 1).unwrap().action("set").unwrap();
        let state = json!({"value": 20, "min": 10, "max": 30, "unit": "°C"});
        assert!(check_params(number, &params(json!({"value": 25})), &state).is_ok());
        assert!(check_params(number, &params(json!({"value": 31})), &state).is_err());
        assert!(check_params(number, &params(json!({"value": 99})), &json!({})).is_ok(), "no bounds told: any number");

        let select = crate::traits::get("generic.select", 1).unwrap().action("set").unwrap();
        let state = json!({"value": "eco", "options": ["eco", "confort"]});
        assert!(check_params(select, &params(json!({"value": "confort"})), &state).is_ok());
        assert!(check_params(select, &params(json!({"value": "turbo"})), &state).is_err());
    }

    #[test]
    fn a_list_parameter_is_a_list_of_strings() {
        let show = crate::traits::get("light.show", 1).unwrap().action("show").unwrap();
        let ok = json!({"effect": "beat", "color": "#ff0000", "brightness": 80, "colors": ["#00ff00", "#0000ff"]});
        assert!(check_params(show, &params(ok), &json!({})).is_ok());
        assert!(check_params(show, &params(json!({"effect": "beat", "color": "#ff0000", "brightness": 80, "colors": []})), &json!({})).is_ok());
        assert!(check_params(show, &params(json!({"effect": "beat", "color": "#ff0000", "brightness": 80, "colors": "#00ff00"})), &json!({})).is_err());
        assert!(check_params(show, &params(json!({"effect": "beat", "color": "#ff0000", "brightness": 80, "colors": [1]})), &json!({})).is_err());
    }
}
