//! What the scenes and the automations of Home Assistant do, in the terms of Breezone: the hours, the
//! sun, the state of a device, an action on a device. An automation is understood whole or not at
//! all: what is not (a template, a blueprint, a branch, a device no module takes over) is told as a
//! reason. A scene keeps what can be set of it, and tells the rest.

use std::collections::HashMap;

use serde_json::{json, Map, Value};

use super::mapping::{self, Fate};
use super::model::{Automation, Device, Home, Scene};
use super::rules::{self, label, Do, If, Is, Note, Rule, Sign, Thing, Way, When};
use crate::automations::{Condition, RunMode, Step, SunEvent, Trigger, MAX_ACTIONS, MAX_CONDITIONS, MAX_FOR_MINUTES, MAX_SUN_OFFSET, MAX_TRIGGERS, MAX_WAIT};
use crate::i18n::Text;

/// Longest message Breezone sends.
const MAX_MESSAGE: usize = 200;
const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

pub(super) type Understood<T> = Result<T, Text>;

/// An entity, as the registry of the box tells it.
#[derive(Debug, Clone, Default)]
pub struct Known {
    pub entity: String,
    /// Its id in the registry, which the automations made in its pages use.
    pub uuid: String,
    pub unique_id: String,
    pub device: Option<String>,
    pub room: Option<String>,
    /// The name its user gave it.
    pub name: Option<String>,
    pub original_name: Option<String>,
    pub class: Option<String>,
    pub unit: Option<String>,
    /// A setting or a diagnosis, not what the device is for.
    pub secondary: bool,
}

/// The files as they are in the backup, until its registries are read.
#[derive(Default)]
pub struct Raw {
    pub scenes: Vec<Value>,
    pub automations: Vec<Value>,
    pub entities: Vec<Known>,
}

pub(super) struct Reader<'a> {
    entities: HashMap<&'a str, &'a Known>,
    by_uuid: HashMap<&'a str, &'a Known>,
    all: &'a [Known],
    devices: HashMap<&'a str, &'a Device>,
    /// The kind of each integration.
    kinds: HashMap<&'a str, &'a str>,
    /// The scenes: their entity, their id here, their name.
    scenes: Vec<(String, String, String)>,
}

/// Fills the scenes and the automations of `home`, whose registries are read.
pub fn read(home: &mut Home, raw: &Raw) {
    let reader = Reader::new(home, raw);
    let scenes = raw.scenes.iter().enumerate().filter_map(|(n, s)| reader.scene(n, s)).collect();
    let automations = raw.automations.iter().enumerate().map(|(n, a)| reader.automation(n, a)).collect();
    (home.scenes, home.automations) = (scenes, automations);
}

/// One value or a list of them, as Home Assistant takes both.
fn list(v: Option<&Value>) -> Vec<&Value> {
    match v {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(l)) => l.iter().collect(),
        Some(one) => vec![one],
    }
}

/// The new name of a key (`triggers`), or the one of before 2024.10 (`trigger`).
fn either<'v>(v: &'v Value, new: &str, old: &str) -> Option<&'v Value> {
    v.get(new).or_else(|| v.get(old))
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()),
        // What its YAML reads as a yes/no.
        Value::Bool(b) => Some(if *b { "on" } else { "off" }.into()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn texts(v: Option<&Value>) -> Vec<String> {
    list(v).into_iter().filter_map(text).flat_map(|t| t.split(',').map(|s| s.trim().to_string()).collect::<Vec<_>>()).filter(|t| !t.is_empty()).collect()
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).filter(|n| n.is_finite())
}

fn templated(v: &Value) -> bool {
    match v {
        Value::String(s) => s.contains("{{") || s.contains("{%"),
        Value::Array(l) => l.iter().any(templated),
        Value::Object(m) => m.values().any(templated),
        _ => false,
    }
}

/// Seconds of « 00:05:00 », « -00:30 », `300` or `{minutes: 5}`.
fn seconds(v: &Value) -> Option<i64> {
    if let Some(n) = number(v) {
        return Some(n.round() as i64);
    }
    match v {
        Value::String(s) => {
            let s = s.trim();
            let (sign, s) = match s.strip_prefix('-') {
                Some(rest) => (-1, rest),
                None => (1, s.strip_prefix('+').unwrap_or(s)),
            };
            let parts: Vec<f64> = s.split(':').map(|p| p.parse().ok().filter(|n: &f64| (0.0..1e6).contains(n))).collect::<Option<_>>()?;
            let [h, m, s] = match parts[..] {
                [h, m] => [h, m, 0.0],
                [h, m, s] => [h, m, s],
                _ => return None,
            };
            Some(sign * (h * 3600.0 + m * 60.0 + s).round() as i64)
        }
        Value::Object(o) => o
            .iter()
            .try_fold(0.0, |sum, (k, v)| {
                let unit = match k.as_str() {
                    "days" => 86400.0,
                    "hours" => 3600.0,
                    "minutes" => 60.0,
                    "seconds" => 1.0,
                    "milliseconds" => 0.001,
                    _ => return None,
                };
                Some(sum + number(v)? * unit)
            })
            .map(|s| s.round() as i64),
        _ => None,
    }
}

/// How long something must last, in whole minutes.
pub(super) fn lasting(v: Option<&Value>) -> Understood<i64> {
    match v {
        None | Some(Value::Null) => Ok(0),
        Some(v) => seconds(v)
            .filter(|s| *s >= 0 && s % 60 == 0)
            .map(|s| s / 60)
            .ok_or_else(|| crate::text!("une durée qui n'est pas en minutes entières", "a duration that is not in whole minutes", "una duración que no es en minutos enteros")),
    }
}

/// « 07:30 » of « 07:30:00 », or of the seconds since midnight an unquoted time is.
fn clock(v: &Value) -> Understood<String> {
    let s = match v {
        Value::String(s) if !s.contains(':') => None,
        v => seconds(v),
    };
    s.filter(|s| (0..86400).contains(s))
        .map(|s| format!("{:02}:{:02}", s / 3600, s / 60 % 60))
        .ok_or_else(|| crate::text!("une heure lue ailleurs : {0}", "a time read elsewhere: {0}", "una hora leída en otro lugar: {0}", text(v).unwrap_or_default()))
}

fn days(v: Option<&Value>) -> Understood<Vec<u32>> {
    texts(v).iter().map(|d| DAYS.iter().position(|x| x == d).map(|n| n as u32 + 1).ok_or_else(|| unknown_setting("weekday"))).collect()
}

pub(super) fn unknown_setting(name: &str) -> Text {
    crate::text!("réglage « {0} » non géré", "setting “{0}” not supported", "ajuste «{0}» no compatible", name)
}

pub(super) fn unknown_trigger(kind: &str) -> Text {
    crate::text!("déclencheur « {0} » non géré", "trigger “{0}” not supported", "disparador «{0}» no compatible", kind)
}

pub(super) fn unknown_condition(kind: &str) -> Text {
    crate::text!("condition « {0} » non gérée", "condition “{0}” not supported", "condición «{0}» no compatible", kind)
}

pub(super) fn unknown_action(kind: &str) -> Text {
    crate::text!("action « {0} » non gérée", "action “{0}” not supported", "acción «{0}» no compatible", kind)
}

fn unknown_state(name: &str, state: &str) -> Text {
    crate::text!("état « {1} » de « {0} » non géré", "state “{1}” of “{0}” not supported", "estado «{1}» de «{0}» no compatible", name, state)
}

/// Only these keys: another would change what is done.
fn only(v: &Value, known: &[&str]) -> Understood<()> {
    match v.as_object().and_then(|o| o.iter().find(|(k, v)| !v.is_null() && !known.contains(&k.as_str()))) {
        Some((k, _)) => Err(unknown_setting(k)),
        None => Ok(()),
    }
}

/// Turned off in its editor: as if it was not there.
fn skipped(v: &Value) -> bool {
    v.get("enabled") == Some(&Value::Bool(false))
}

fn way(trait_name: &str, action: &str, params: Value) -> Way {
    let params: Map<String, Value> = params.as_object().cloned().unwrap_or_default().into_iter().filter(|(_, v)| !v.is_null()).collect();
    Way { trait_name: trait_name.into(), action: action.into(), params }
}

fn is(trait_name: &str, field: &str, value: impl Into<Value>) -> Sign {
    Sign { trait_name: trait_name.into(), field: field.into(), is: Is::Value(value.into()) }
}

fn above(trait_name: &str, field: &str, value: f64) -> Sign {
    Sign { trait_name: trait_name.into(), field: field.into(), is: Is::Above(value) }
}

fn below(trait_name: &str, field: &str, value: f64) -> Sign {
    Sign { trait_name: trait_name.into(), field: field.into(), is: Is::Below(value) }
}

/// The kind of an entity (`light` of `light.salon`).
fn domain(entity: &str) -> &str {
    entity.split_once('.').map_or(entity, |(d, _)| d)
}

pub(super) fn percent(v: f64) -> i64 {
    v.round().clamp(0.0, 100.0) as i64
}

/// `[255, 128, 0]` → `#ff8000`.
fn color(v: &Value) -> Option<String> {
    let rgb: Vec<u8> = v.as_array()?.iter().map(|c| number(c).map(|n| n.round().clamp(0.0, 255.0) as u8)).collect::<Option<_>>()?;
    (rgb.len() == 3).then(|| format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]))
}

/// The mode of a zone, for that of a thermostat.
fn zone_mode(mode: &str) -> Option<&'static str> {
    Some(match mode {
        "heat" => "heating",
        "cool" => "cooling",
        "fan_only" => "fan",
        "dry" => "dry",
        "auto" | "heat_cool" => "auto",
        _ => return None,
    })
}

/// The mode of an electric heater, for the preset of a thermostat.
fn heater_mode(preset: &str) -> Option<&'static str> {
    Some(match preset {
        "comfort" => "comfort",
        "eco" => "eco",
        "frost_protection" => "frost",
        _ => return None,
    })
}

/// What a state of an entity is here, when it is a yes/no or a choice.
fn signs(k: &Known, state: &str) -> Option<Vec<Sign>> {
    let on = match state {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    };
    Some(match domain(&k.entity) {
        "light" => vec![is("light", "on", on?), is("switch.relay", "on", on?)],
        "switch" => vec![is("switch.relay", "on", on?), is("generic.switch", "on", on?), is("light", "on", on?)],
        "fan" => vec![is("fan", "on", on?)],
        "binary_sensor" => {
            let on = on?;
            let mut out = match k.class.as_deref().unwrap_or("") {
                "door" | "window" | "opening" | "garage_door" => vec![is("sensor.contact", "open", on)],
                "motion" | "moving" => vec![is("sensor.motion", "motion", on)],
                "occupancy" | "presence" => vec![is("sensor.presence", "presence", on), is("sensor.motion", "motion", on)],
                "moisture" => vec![is("sensor.leak", "leak", on)],
                "smoke" => vec![is("sensor.smoke", "smoke", on)],
                "vibration" => vec![is("sensor.vibration", "vibration", on)],
                _ => vec![],
            };
            out.push(is("generic.sensor", "code", if on { "yes" } else { "no" }));
            out
        }
        "cover" => match state {
            "closed" => vec![below("cover.position", "position", 1.0)],
            "open" => vec![above("cover.position", "position", 0.0)],
            _ => return None,
        },
        "lock" => match state {
            "locked" => vec![is("lock", "locked", true)],
            "unlocked" => vec![is("lock", "locked", false)],
            _ => return None,
        },
        "climate" => match state {
            "off" => vec![is("climate.zone", "on", false), is("climate.heater", "mode", "off")],
            _ => return None,
        },
        "media_player" => match state {
            "playing" => vec![is("media.player", "playing", true)],
            "paused" => vec![is("media.player", "playing", false)],
            // A television; the speakers of Breezone are neither on nor off.
            "on" | "off" => vec![is("media.tv", "on", state == "on")],
            _ => return None,
        },
        "vacuum" => match state {
            "cleaning" | "returning" | "docked" | "paused" | "idle" | "error" => vec![is("vacuum", "status", state)],
            _ => return None,
        },
        "select" => vec![is("generic.select", "value", state)],
        _ => return None,
    })
}

/// Where a number of the box is read here, and what its value is multiplied by.
fn gauges(k: &Known) -> Option<(Vec<(&'static str, &'static str)>, f64)> {
    if domain(&k.entity) == "number" {
        return Some((vec![("generic.number", "value")], 1.0));
    }
    if domain(&k.entity) != "sensor" {
        return None;
    }
    let unit = k.unit.as_deref().unwrap_or("");
    let (list, factor): (&[(&str, &str)], f64) = match (k.class.as_deref().unwrap_or(""), unit) {
        ("temperature", "°C") => (&[("environment.sensor", "temperature"), ("climate.zone", "room_temp"), ("climate.heater", "room_temp")], 1.0),
        ("humidity", "%") => (&[("environment.sensor", "humidity"), ("climate.zone", "humidity")], 1.0),
        ("atmospheric_pressure" | "pressure", "hPa" | "mbar") => (&[("environment.sensor", "pressure")], 1.0),
        ("carbon_dioxide", "ppm") => (&[("environment.sensor", "co2")], 1.0),
        ("illuminance", "lx") => (&[("environment.sensor", "illuminance")], 1.0),
        ("power", "W") => (&[("energy.power", "power")], 1.0),
        ("power", "kW") => (&[("energy.power", "power")], 1000.0),
        ("energy", "kWh") => (&[("energy.meter", "energy_in")], 1.0),
        ("energy", "Wh") => (&[("energy.meter", "energy_in")], 0.001),
        ("temperature" | "humidity" | "atmospheric_pressure" | "pressure" | "carbon_dioxide" | "illuminance" | "power" | "energy", _) => return None,
        ("battery", "%") => (
            &[
                ("energy.battery", "soc"),
                ("environment.sensor", "battery"),
                ("sensor.contact", "battery"),
                ("sensor.motion", "battery"),
                ("sensor.presence", "battery"),
                ("sensor.leak", "battery"),
                ("sensor.smoke", "battery"),
                ("lock", "battery"),
                ("vacuum", "battery"),
            ],
            1.0,
        ),
        _ => (&[], 1.0),
    };
    let mut list = list.to_vec();
    if factor == 1.0 {
        list.push(("generic.sensor", "value"));
    }
    Some((list, factor))
}

/// The name of an entity no registry holds.
pub(super) fn stray(entity: &str) -> Text {
    crate::text!("« {0} » n'est pas rattaché à un appareil", "“{0}” does not belong to a device", "«{0}» no pertenece a un dispositivo", entity)
}

impl<'a> Reader<'a> {
    pub(super) fn new(home: &'a Home, raw: &'a Raw) -> Self {
        let mut r = Reader {
            entities: raw.entities.iter().map(|e| (e.entity.as_str(), e)).collect(),
            by_uuid: raw.entities.iter().filter(|e| !e.uuid.is_empty()).map(|e| (e.uuid.as_str(), e)).collect(),
            all: &raw.entities,
            devices: home.devices.iter().map(|d| (d.id.as_str(), d)).collect(),
            kinds: home.integrations.iter().map(|i| (i.id.as_str(), i.kind.as_str())).collect(),
            scenes: vec![],
        };
        r.scenes = raw
            .scenes
            .iter()
            .enumerate()
            .filter_map(|(n, s)| {
                let name = s.get("name").and_then(text)?;
                let id = s.get("id").and_then(text);
                let entity = raw.entities.iter().find(|e| domain(&e.entity) == "scene" && id.as_deref() == Some(e.unique_id.as_str())).map(|e| e.entity.clone());
                Some((entity.unwrap_or_else(|| format!("scene.{}", slug(&name))), n.to_string(), name))
            })
            .collect();
        r
    }

    pub(super) fn known(&self, id: &str) -> Understood<&'a Known> {
        self.entities.get(id).or_else(|| self.by_uuid.get(id)).copied().ok_or_else(|| stray(id))
    }

    /// The device of an entity, if something of Breezone takes it over.
    fn thing(&self, k: &Known) -> Understood<Thing> {
        let device = k.device.as_deref().and_then(|d| self.devices.get(d)).ok_or_else(|| stray(&k.entity))?;
        let kind = device.integration.as_deref().and_then(|i| self.kinds.get(i)).copied().unwrap_or("");
        let zigbee2mqtt = mapping::is_zigbee2mqtt(&device.identifiers);
        if !zigbee2mqtt && kind == mapping::OWN {
            return Err(crate::text!("« {0} » n'existe que dans l'autre box", "“{0}” only exists in the other box", "«{0}» solo existe en el otro sistema", device.name));
        }
        if !zigbee2mqtt && matches!(mapping::fate(kind), None | Some(Fate::Ignored)) {
            return Err(crate::text!(
                "« {0} » vient de « {1} », que Breezone ne gère pas encore",
                "“{0}” comes from “{1}”, which Breezone does not support yet",
                "«{0}» viene de «{1}», que Breezone aún no gestiona",
                device.name,
                if kind.is_empty() { "?" } else { kind }
            ));
        }
        let same = |o: &&Known| o.device == k.device && domain(&o.entity) == domain(&k.entity) && o.class == k.class && o.entity != k.entity;
        // The settings of a device do not count beside what it is for.
        let alone = !k.secondary && !self.all.iter().filter(same).any(|o| !o.secondary);
        let mut names: Vec<String> = k.name.iter().chain(&k.original_name).cloned().collect();
        names.extend(k.original_name.iter().map(|n| format!("{} {n}", device.name)));
        if names.is_empty() {
            names.push(device.name.clone());
        }
        let name = match k.name.as_ref().or(k.original_name.as_ref()) {
            Some(n) if !alone => format!("{} · {n}", device.name),
            _ => device.name.clone(),
        };
        Ok(Thing { device: device.id.clone(), name, alone, names, id: k.unique_id.clone() })
    }

    // ---- Triggers ---------------------------------------------------------------------------

    fn trigger(&self, t: &Value) -> Understood<Vec<When>> {
        let kind = either(t, "trigger", "platform").and_then(text).unwrap_or_default();
        let base = |more: &[&str]| only(t, &[&["trigger", "platform", "id", "alias", "enabled", "variables"], more].concat());
        match kind.as_str() {
            "time" => {
                base(&["at", "weekday"])?;
                let days = days(t.get("weekday"))?;
                let at = list(t.get("at"));
                if at.is_empty() {
                    return Err(unknown_trigger("time"));
                }
                at.into_iter().map(|at| Ok(When::Fixed(Trigger::Time { time: clock(at)?, days: days.clone() }))).collect()
            }
            "sun" => {
                base(&["event", "offset"])?;
                let event = match t.get("event").and_then(text).as_deref() {
                    Some("sunrise") => SunEvent::Sunrise,
                    Some("sunset") => SunEvent::Sunset,
                    _ => return Err(unknown_trigger("sun")),
                };
                let offset = match t.get("offset") {
                    None | Some(Value::Null) => 0,
                    Some(o) => seconds(o).ok_or_else(|| unknown_setting("offset"))?,
                };
                Ok(vec![When::Fixed(Trigger::Sun { event, offset_minutes: offset / 60, days: vec![] })])
            }
            "state" => {
                base(&["entity_id", "to", "from", "for"])?;
                let to = texts(t.get("to"));
                if to.is_empty() {
                    return Err(crate::text!("part à n'importe quel changement d'état", "starts at any change of state", "se activa con cualquier cambio de estado"));
                }
                let for_minutes = lasting(t.get("for"))?;
                let mut out = vec![];
                for id in texts(t.get("entity_id")) {
                    for to in &to {
                        // « From off to on » is « becomes on »; from elsewhere, it is less than that.
                        if let Some(from) = texts(t.get("from")).iter().find(|f| opposite(to) != Some(f.as_str())) {
                            return Err(unknown_state(&id, from));
                        }
                        out.push(self.becomes(&id, to, for_minutes)?);
                    }
                }
                Ok(out)
            }
            "numeric_state" => {
                base(&["entity_id", "above", "below", "for"])?;
                let for_minutes = lasting(t.get("for"))?;
                let levels = levels(t)?;
                if levels.len() != 1 {
                    return Err(crate::text!("part entre deux valeurs", "starts between two values", "se activa entre dos valores"));
                }
                texts(t.get("entity_id")).iter().map(|id| self.level(self.known(id)?, levels[0]).map(|(thing, signs)| When::Holds { thing, signs, for_minutes })).collect()
            }
            "device" => {
                base(&["device_id", "domain", "type", "entity_id", "for", "above", "below"])?;
                let for_minutes = lasting(t.get("for"))?;
                let (k, kind) = self.of_device(t).ok_or_else(|| unknown_trigger(&device_kind(t)))?;
                let (thing, signs) = self.device_state(k, &kind, t)?.ok_or_else(|| unknown_trigger(&device_kind(t)))?;
                Ok(vec![When::Holds { thing, signs, for_minutes }])
            }
            other => Err(unknown_trigger(other)),
        }
    }

    fn becomes(&self, id: &str, to: &str, for_minutes: i64) -> Understood<When> {
        if id == "sun.sun" {
            let event = match to {
                "above_horizon" => SunEvent::Sunrise,
                "below_horizon" => SunEvent::Sunset,
                _ => return Err(unknown_state(id, to)),
            };
            return Ok(When::Fixed(Trigger::Sun { event, offset_minutes: for_minutes, days: vec![] }));
        }
        let (thing, signs) = self.state(self.known(id)?, to)?;
        Ok(When::Holds { thing, signs, for_minutes })
    }

    pub(super) fn state(&self, k: &Known, state: &str) -> Understood<(Thing, Vec<Sign>)> {
        let thing = self.thing(k)?;
        let signs = signs(k, state).ok_or_else(|| unknown_state(&thing.name, state))?;
        Ok((thing, signs))
    }

    pub(super) fn level(&self, k: &Known, (up, value): (bool, f64)) -> Understood<(Thing, Vec<Sign>)> {
        let thing = self.thing(k)?;
        let (list, factor) = gauges(k).ok_or_else(|| crate::text!("mesure de « {0} » non gérée", "measure of “{0}” not supported", "medida de «{0}» no compatible", thing.name))?;
        let signs = list.into_iter().map(|(t, f)| if up { above(t, f, value * factor) } else { below(t, f, value * factor) }).collect();
        Ok((thing, signs))
    }

    /// How far open a shutter is.
    pub(super) fn opening(&self, k: &Known, (up, value): (bool, f64)) -> Understood<(Thing, Vec<Sign>)> {
        let to = if up { above } else { below };
        Ok((self.thing(k)?, vec![to("cover.position", "position", value)]))
    }

    /// The entity a trigger, a condition or an action on a device speaks of, and its type.
    fn of_device(&self, v: &Value) -> Option<(&'a Known, String)> {
        let k = self.known(&v.get("entity_id").and_then(text)?).ok()?;
        Some((k, v.get("type").and_then(text)?))
    }

    fn device_state(&self, k: &Known, kind: &str, v: &Value) -> Understood<Option<(Thing, Vec<Sign>)>> {
        let kind = kind.strip_prefix("is_").unwrap_or(kind);
        let state = match (domain(&k.entity), kind) {
            ("light" | "switch" | "fan", "turned_on" | "on") => "on",
            ("light" | "switch" | "fan", "turned_off" | "off") => "off",
            ("media_player", "playing" | "paused" | "on" | "off" | "turned_on" | "turned_off") => kind.strip_prefix("turned_").unwrap_or(kind),
            ("lock", "locked" | "unlocked") => kind,
            ("cover", "opened" | "open") => "open",
            ("cover", "closed") => "closed",
            ("vacuum", "docked" | "cleaning") => kind,
            ("binary_sensor", _) if kind.starts_with("not_") || kind.starts_with("no_") || kind == "turned_off" || kind == "off" => "off",
            ("binary_sensor", _) => "on",
            ("sensor", _) => {
                return match levels(v)?[..] {
                    [one] => self.level(k, one).map(Some),
                    _ => Ok(None),
                }
            }
            _ => return Ok(None),
        };
        self.state(k, state).map(Some)
    }

    // ---- Conditions -------------------------------------------------------------------------

    fn conditions(&self, v: Option<&Value>) -> Understood<Vec<If>> {
        list(v).into_iter().filter(|c| !skipped(c)).map(|c| self.condition(c)).collect()
    }

    fn condition(&self, c: &Value) -> Understood<If> {
        for (short, any) in [("and", false), ("or", true)] {
            if let Some(l) = c.get(short) {
                return self.joined(any, Some(l));
            }
        }
        let kind = c.get("condition").and_then(text).unwrap_or_else(|| if c.get("not").is_some() { "not".into() } else { "?".into() });
        let base = |more: &[&str]| only(c, &[&["condition", "alias", "enabled"], more].concat());
        match kind.as_str() {
            "and" => self.joined(false, c.get("conditions")),
            "or" => self.joined(true, c.get("conditions")),
            "state" => {
                base(&["entity_id", "state", "match"])?;
                let states = texts(c.get("state"));
                let any = c.get("match").and_then(text).as_deref() == Some("any");
                let each: Vec<If> =
                    texts(c.get("entity_id")).iter().map(|id| Ok(If::Any(states.iter().map(|s| self.stands(id, s)).collect::<Understood<_>>()?))).collect::<Understood<_>>()?;
                if each.is_empty() || states.is_empty() {
                    return Err(unknown_condition("state"));
                }
                Ok(if any { If::Any(each) } else { If::All(each) })
            }
            "numeric_state" => {
                base(&["entity_id", "above", "below"])?;
                let levels = levels(c)?;
                let mut out = vec![];
                for id in texts(c.get("entity_id")) {
                    for l in &levels {
                        let (thing, signs) = self.level(self.known(&id)?, *l)?;
                        out.push(If::Holds { thing, signs });
                    }
                }
                if out.is_empty() {
                    return Err(unknown_condition("numeric_state"));
                }
                Ok(If::All(out))
            }
            "time" => {
                base(&["after", "before", "weekday"])?;
                let mut out = vec![];
                let (after, before) = (c.get("after").map(clock).transpose()?, c.get("before").map(clock).transpose()?);
                if after.is_some() || before.is_some() {
                    // On its own, « after » holds until midnight, « before » from midnight on.
                    let midnight = || "00:00".to_string();
                    out.push(If::Fixed(Condition::Hours { from: after.unwrap_or_else(midnight), to: before.unwrap_or_else(midnight) }));
                }
                let days = days(c.get("weekday"))?;
                if !days.is_empty() {
                    out.push(If::Fixed(Condition::Days { days }));
                }
                if out.is_empty() {
                    return Err(unknown_condition("time"));
                }
                Ok(If::All(out))
            }
            "sun" => {
                base(&["after", "before", "options"])?;
                let options = c.get("options").unwrap_or(c);
                if c.get("options").is_some() {
                    only(options, &["after", "before"])?;
                }
                sun(options.get("after").and_then(text).as_deref(), options.get("before").and_then(text).as_deref())
            }
            "device" => {
                base(&["device_id", "domain", "type", "entity_id", "above", "below"])?;
                let (k, kind) = self.of_device(c).ok_or_else(|| unknown_condition(&device_kind(c)))?;
                if domain(&k.entity) == "sensor" {
                    let all = levels(c)?.into_iter().map(|l| self.level(k, l).map(|(thing, signs)| If::Holds { thing, signs })).collect::<Understood<Vec<_>>>()?;
                    return if all.is_empty() { Err(unknown_condition(&device_kind(c))) } else { Ok(If::All(all)) };
                }
                let (thing, signs) = self.device_state(k, &kind, c)?.ok_or_else(|| unknown_condition(&device_kind(c)))?;
                Ok(If::Holds { thing, signs })
            }
            other => Err(unknown_condition(other)),
        }
    }

    fn joined(&self, any: bool, v: Option<&Value>) -> Understood<If> {
        let l = self.conditions(v)?;
        match (any, l.is_empty()) {
            (true, true) => Err(unknown_condition("or")),
            (true, false) => Ok(If::Any(l)),
            (false, _) => Ok(If::All(l)),
        }
    }

    fn stands(&self, id: &str, state: &str) -> Understood<If> {
        if id == "sun.sun" {
            return match state {
                "above_horizon" => Ok(If::Fixed(Condition::Daylight { day: true })),
                "below_horizon" => Ok(If::Fixed(Condition::Daylight { day: false })),
                _ => Err(unknown_state(id, state)),
            };
        }
        self.state(self.known(id)?, state).map(|(thing, signs)| If::Holds { thing, signs })
    }

    // ---- Actions ----------------------------------------------------------------------------

    fn action(&self, a: &Value) -> Understood<Vec<Do>> {
        if let Some(d) = a.get("delay") {
            only(a, &["delay", "alias", "enabled"])?;
            let seconds = seconds(d).ok_or_else(|| unknown_action("delay"))?;
            return Ok(if seconds > 0 { vec![Do::Fixed(Step::Wait { seconds })] } else { vec![] });
        }
        if let Some(s) = a.get("scene").and_then(text) {
            only(a, &["scene", "alias", "enabled", "metadata"])?;
            return Ok(vec![self.scene_step(&s)?]);
        }
        if a.get("device_id").is_some() && a.get("type").is_some() {
            let kind = a.get("type").and_then(text).unwrap_or_default();
            let k = a.get("entity_id").and_then(text).and_then(|e| self.known(&e).ok()).ok_or_else(|| unknown_action(&device_kind(a)))?;
            only(a, &["device_id", "domain", "type", "entity_id", "alias", "enabled", "brightness_pct", "position", "option", "value"])?;
            let (service, data) = match (domain(&k.entity), kind.as_str()) {
                (d, "turn_on" | "turn_off") => (format!("{d}.{kind}"), pick(a, &["brightness_pct"])),
                ("cover", "open" | "close" | "stop") => (format!("cover.{kind}_cover"), json!({})),
                ("cover", "set_position") => ("cover.set_cover_position".into(), pick(a, &["position"])),
                ("lock", "lock" | "unlock" | "open") => (format!("lock.{kind}"), json!({})),
                ("button", "press") => ("button.press".into(), json!({})),
                ("select", "select_option") => ("select.select_option".into(), pick(a, &["option"])),
                ("number", "set_value") => ("number.set_value".into(), pick(a, &["value"])),
                ("vacuum", "clean") => ("vacuum.start".into(), json!({})),
                ("vacuum", "dock") => ("vacuum.return_to_base".into(), json!({})),
                _ => return Err(unknown_action(&device_kind(a))),
            };
            return Ok(vec![self.drive(k, &service, &data)?]);
        }
        let Some(service) = either(a, "action", "service").and_then(text) else {
            let kind = ["if", "choose", "repeat", "parallel", "sequence", "wait_for_trigger", "wait_template", "event", "stop", "variables", "condition"]
                .into_iter()
                .find(|k| a.get(*k).is_some());
            return Err(unknown_action(kind.unwrap_or("?")));
        };
        only(a, &["action", "service", "target", "data", "entity_id", "alias", "enabled", "metadata"])?;
        let mut data = a.get("data").cloned().unwrap_or_else(|| json!({}));
        if service.starts_with("notify.") || service == "persistent_notification.create" {
            return Ok(vec![Do::Fixed(tell(&data)?)]);
        }
        let mut ids = vec![];
        for from in [Some(a), a.get("target"), a.get("data")].into_iter().flatten() {
            ids.extend(texts(from.get("entity_id")));
        }
        let mut inside = vec![];
        for from in [a.get("target"), a.get("data")].into_iter().flatten() {
            inside.extend(texts(from.get("device_id")).into_iter().map(|d| (true, d)));
            inside.extend(texts(from.get("area_id")).into_iter().map(|r| (false, r)));
            if let Some(k) = ["label_id", "floor_id"].into_iter().find(|k| from.get(*k).is_some()) {
                return Err(unknown_setting(k));
            }
        }
        if let Some(d) = data.as_object_mut() {
            d.retain(|k, _| !["entity_id", "device_id", "area_id"].contains(&k.as_str()));
        }
        if service == "scene.turn_on" {
            return if inside.is_empty() && !ids.is_empty() { ids.iter().map(|s| self.scene_step(s)).collect() } else { Err(unknown_action(&service)) };
        }
        let mut entities: Vec<&Known> = ids.iter().map(|id| self.known(id)).collect::<Understood<_>>()?;
        for (device, id) in inside {
            // What the action drives of a device or of a room: the entities of its own kind.
            let found: Vec<_> = self
                .all
                .iter()
                .filter(|e| {
                    domain(&e.entity) == domain(&service) && !e.secondary && if device { e.device.as_deref() == Some(id.as_str()) } else { self.room(e) == Some(id.as_str()) }
                })
                .collect();
            if found.is_empty() {
                return Err(stray(&id));
            }
            entities.extend(found);
        }
        if entities.is_empty() {
            return Err(unknown_action(&service));
        }
        let mut seen = std::collections::HashSet::new();
        entities.into_iter().filter(|k| seen.insert(k.entity.as_str())).map(|k| self.drive(k, &service, &data)).collect()
    }

    fn room(&self, e: &'a Known) -> Option<&'a str> {
        e.room.as_deref().or_else(|| e.device.as_deref().and_then(|d| self.devices.get(d)).and_then(|d| d.room.as_deref()))
    }

    fn scene_step(&self, entity: &str) -> Understood<Do> {
        let (_, id, name) = self.scenes.iter().find(|(e, ..)| e == entity).ok_or_else(|| unknown_action(entity))?;
        Ok(Do::Scene { id: id.clone(), name: name.clone() })
    }

    pub(super) fn drive(&self, k: &Known, service: &str, data: &Value) -> Understood<Do> {
        let thing = self.thing(k)?;
        // « homeassistant.turn_on » does it to anything.
        let own = domain(&k.entity);
        let service = match service.split_once('.') {
            Some(("homeassistant", s @ ("turn_on" | "turn_off"))) => format!("{own}.{s}"),
            Some((d, _)) if d == own => service.to_string(),
            _ => return Err(unknown_action(service)),
        };
        Ok(Do::Drive { thing, ways: ways(&service, data)? })
    }

    // ---- Automations and scenes -------------------------------------------------------------

    fn automation(&self, n: usize, a: &Value) -> Automation {
        let name = a.get("alias").or_else(|| a.get("id")).and_then(text).unwrap_or_else(|| "?".into());
        let enabled = a.get("initial_state").and_then(Value::as_bool) != Some(false);
        Automation { id: n.to_string(), name, enabled, rule: self.rule(a).map_err(|t| label(&t)) }
    }

    fn rule(&self, a: &Value) -> Understood<Rule> {
        if a.get("use_blueprint").is_some() {
            return Err(crate::text!("faite d'un modèle partagé (blueprint)", "made from a blueprint", "hecha a partir de un blueprint"));
        }
        let (triggers, conditions, actions) = (either(a, "triggers", "trigger"), either(a, "conditions", "condition"), either(a, "actions", "action"));
        if [triggers, conditions, actions].into_iter().flatten().any(templated) {
            return Err(crate::text!("demande un modèle (Jinja)", "needs a template (Jinja)", "necesita una plantilla (Jinja)"));
        }
        let kept = |v| list(v).into_iter().filter(|x| !skipped(x)).collect::<Vec<_>>();
        let when = kept(triggers).into_iter().map(|t| self.trigger(t)).collect::<Understood<Vec<_>>>()?.concat();
        let conditions = If::All(self.conditions(conditions)?);
        let steps = kept(actions).into_iter().map(|s| self.action(s)).collect::<Understood<Vec<_>>>()?.concat();
        // Several runs at once only differ from one when a run lasts.
        let lasts = steps.iter().any(|s| matches!(s, Do::Fixed(Step::Wait { .. })));
        let mode = match a.get("mode").and_then(text).as_deref() {
            None | Some("single") => RunMode::Single,
            Some("restart") => RunMode::Restart,
            Some(_) if !lasts => RunMode::Single,
            Some(m) => return Err(unknown_setting(&format!("mode: {m}"))),
        };
        assemble(when, conditions, steps, vec![], mode)
    }

    fn scene(&self, n: usize, s: &Value) -> Option<Scene> {
        let name = s.get("name").and_then(text)?;
        let entities = s.get("entities").and_then(Value::as_object);
        let (mut steps, mut left) = (vec![], vec![]);
        for (id, state) in entities.into_iter().flatten() {
            match self.set(id, state) {
                Ok(step) => steps.push(step),
                Err(reason) => left.push(Note { name: id.clone(), reason: label(&reason) }),
            }
        }
        if steps.is_empty() && left.is_empty() {
            left.push(Note { name: name.clone(), reason: label(&crate::text!("ne règle rien", "sets nothing", "no ajusta nada")) });
        }
        Some(Scene { id: n.to_string(), name, entities: entities.map_or(0, Map::len), steps, left })
    }

    /// An entity as a scene sets it: its state, or its state with its settings.
    fn set(&self, id: &str, v: &Value) -> Understood<Do> {
        let k = self.known(id)?;
        let thing = self.thing(k)?;
        let state = v.get("state").unwrap_or(v);
        let state = text(state).ok_or_else(|| unknown_state(&thing.name, "?"))?;
        let get = |key: &str| v.get(key).filter(|v| !v.is_null());
        let service = |name: &str, data: Value| ways(name, &data);
        let ways = match (domain(&k.entity), state.as_str()) {
            ("light", "on") => {
                if get("effect").and_then(text).is_some_and(|e| !["off", "none", "None"].contains(&e.as_str())) {
                    return Err(unknown_setting("effect"));
                }
                // The colour it shows is always told; it is only one when the light is in colour.
                let white = get("color_mode").and_then(text).is_some_and(|m| ["color_temp", "white", "brightness", "onoff"].contains(&m.as_str()));
                service(
                    "light.turn_on",
                    json!({
                        "brightness": get("brightness"),
                        "color_temp_kelvin": if white || get("color_mode").is_none() { get("color_temp_kelvin") } else { None },
                        "rgb_color": if white || (get("color_mode").is_none() && get("color_temp_kelvin").is_some()) { None } else { get("rgb_color") },
                    }),
                )
            }
            (d @ ("light" | "switch"), "on" | "off") => service(&format!("{d}.turn_{state}"), json!({})),
            ("fan", "on") => service("fan.turn_on", json!({"percentage": get("percentage")})),
            ("fan", "off") => service("fan.turn_off", json!({})),
            ("cover", "open" | "closed") => match get("current_position") {
                Some(p) => service("cover.set_cover_position", json!({"position": p})),
                None => service(if state == "open" { "cover.open_cover" } else { "cover.close_cover" }, json!({})),
            },
            ("lock", "locked") => service("lock.lock", json!({})),
            ("lock", "unlocked") => service("lock.unlock", json!({})),
            ("climate", mode) => {
                let preset = get("preset_mode").and_then(text).filter(|p| heater_mode(p).is_some());
                let mut out = service("climate.set_hvac_mode", json!({"hvac_mode": mode}))?;
                if mode != "off" {
                    if let Some(t) = get("temperature").and_then(number) {
                        out.iter_mut().filter(|w| w.trait_name == "climate.zone").for_each(|w| {
                            w.params.insert("setpoint".into(), json!(t));
                        });
                    }
                    if let Some(p) = preset {
                        out.extend(service("climate.set_preset_mode", json!({"preset_mode": p}))?);
                    }
                }
                Ok(out)
            }
            ("media_player", "playing") => service("media_player.media_play", json!({})),
            ("media_player", "paused" | "idle") => service("media_player.media_pause", json!({})),
            ("media_player", "on" | "off") => service(&format!("media_player.turn_{state}"), json!({})),
            ("select", option) => service("select.select_option", json!({"option": option})),
            ("number", value) => service("number.set_value", json!({"value": value})),
            _ => Err(unknown_state(&thing.name, &state)),
        }?;
        Ok(Do::Drive { thing, ways })
    }
}

/// A rule, once its parts are understood.
pub(super) fn assemble(when: Vec<When>, conditions: If, steps: Vec<Do>, otherwise: Vec<Do>, mode: RunMode) -> Understood<Rule> {
    if when.is_empty() {
        return Err(crate::text!("n'a pas de déclencheur", "has no trigger", "no tiene disparador"));
    }
    let (joined, conditions) =
        rules::shape(conditions).ok_or_else(|| crate::text!("des conditions trop imbriquées", "conditions nested too deep", "condiciones demasiado anidadas"))?;
    if steps.is_empty() {
        return Err(crate::text!("ne fait rien", "does nothing", "no hace nada"));
    }
    let rule = Rule { when, joined, conditions, steps, otherwise, mode };
    within(&rule)?;
    Ok(rule)
}

/// Whether an automation of Breezone can hold this: told in the report, not once it is imported.
fn within(r: &Rule) -> Understood<()> {
    if r.when.len() > MAX_TRIGGERS {
        return Err(crate::text!("plus de {0} déclencheurs", "more than {0} triggers", "más de {0} disparadores", MAX_TRIGGERS));
    }
    r.when.iter().try_for_each(starts_within)?;
    let leaves: usize = r.conditions.iter().map(|c| if let If::All(l) | If::Any(l) = c { l.len() } else { 1 }).sum();
    if leaves > MAX_CONDITIONS {
        return Err(crate::text!("plus de {0} conditions", "more than {0} conditions", "más de {0} condiciones", MAX_CONDITIONS));
    }
    if r.steps.len().max(r.otherwise.len()) > MAX_ACTIONS {
        return Err(crate::text!("plus de {0} actions", "more than {0} actions", "más de {0} acciones", MAX_ACTIONS));
    }
    if r.steps.iter().chain(&r.otherwise).any(|s| matches!(s, Do::Fixed(Step::Wait { seconds }) if *seconds > MAX_WAIT)) {
        return Err(crate::text!("attend plus de 24 heures", "waits for more than 24 hours", "espera más de 24 horas"));
    }
    Ok(())
}

/// The same for what starts it.
pub(super) fn starts_within(w: &When) -> Understood<()> {
    match w {
        When::Fixed(Trigger::Sun { offset_minutes, .. }) if offset_minutes.unsigned_abs() > MAX_SUN_OFFSET.unsigned_abs() => Err(crate::text!(
            "à plus de 3 heures du lever ou du coucher du soleil",
            "more than 3 hours away from sunrise or sunset",
            "a más de 3 horas de la salida o la puesta del sol"
        )),
        When::Holds { for_minutes, .. } if *for_minutes > MAX_FOR_MINUTES => {
            Err(crate::text!("attend un état qui dure plus de 24 heures", "waits for a state that lasts more than 24 hours", "espera un estado que dure más de 24 horas"))
        }
        _ => Ok(()),
    }
}

fn pick(v: &Value, keys: &[&str]) -> Value {
    Value::Object(keys.iter().filter_map(|k| v.get(*k).map(|x| (k.to_string(), x.clone()))).collect())
}

/// « light: turned_on ».
fn device_kind(v: &Value) -> String {
    let of = |k: &str| v.get(k).and_then(text).unwrap_or_else(|| "?".into());
    format!("{}: {}", of("domain"), of("type"))
}

/// The state a yes/no comes from.
fn opposite(state: &str) -> Option<&'static str> {
    Some(match state {
        "on" => "off",
        "off" => "on",
        "locked" => "unlocked",
        "unlocked" => "locked",
        "open" => "closed",
        "closed" => "open",
        "above_horizon" => "below_horizon",
        "below_horizon" => "above_horizon",
        _ => return None,
    })
}

/// The bounds of a measure: above (true) or below what.
fn levels(v: &Value) -> Understood<Vec<(bool, f64)>> {
    [("above", true), ("below", false)]
        .into_iter()
        .filter_map(|(k, up)| v.get(k).filter(|v| !v.is_null()).map(|v| (k, up, v)))
        .map(|(k, up, v)| number(v).map(|n| (up, n)).ok_or_else(|| unknown_setting(k)))
        .collect()
}

/// The sun, as Home Assistant judges it: « after sunset » alone ends at midnight, and « before
/// sunrise » alone starts there; both together are the whole night.
fn sun(after: Option<&str>, before: Option<&str>) -> Understood<If> {
    let sky = |day| If::Fixed(Condition::Daylight { day });
    let half = |morning: bool| {
        let (from, to) = if morning { ("00:00", "12:00") } else { ("12:00", "00:00") };
        If::Fixed(Condition::Hours { from: from.into(), to: to.into() })
    };
    Ok(match (after, before) {
        (Some("sunset"), Some("sunrise")) => sky(false),
        (Some("sunrise"), Some("sunset")) => sky(true),
        (Some("sunset"), None) => If::All(vec![sky(false), half(false)]),
        (None, Some("sunrise")) => If::All(vec![sky(false), half(true)]),
        (Some("sunrise"), None) => If::Any(vec![sky(true), half(false)]),
        (None, Some("sunset")) => If::Any(vec![sky(true), half(true)]),
        _ => return Err(unknown_condition("sun")),
    })
}

pub(super) fn tell(data: &Value) -> Understood<Step> {
    // The options of a phone (its sound, its buttons) are left out; the words are what counts.
    let of = |k: &str| data.get(k).and_then(text).filter(|t| !t.is_empty());
    let message = of("message").ok_or_else(|| unknown_setting("message"))?;
    let message = of("title").map_or(message.clone(), |t| format!("{t} · {message}"));
    if message.chars().count() > MAX_MESSAGE {
        return Err(crate::text!("un message de plus de {0} caractères", "a message over {0} characters", "un mensaje de más de {0} caracteres", MAX_MESSAGE));
    }
    Ok(Step::Notify { message })
}

/// What a service does, by the traits that can do it, the closest first.
fn ways(service: &str, data: &Value) -> Understood<Vec<Way>> {
    let get = |k: &str| data.get(k).filter(|v| !v.is_null());
    let need = |k: &str| get(k).ok_or_else(|| unknown_setting(k));
    let measure = |k: &str| need(k).and_then(|v| number(v).ok_or_else(|| unknown_setting(k)));
    let word = |k: &str| need(k).and_then(|v| text(v).ok_or_else(|| unknown_setting(k)));
    let plain = || only(data, &[]);
    let relay = |on: bool| [way("switch.relay", "set", json!({"on": on})), way("generic.switch", "set", json!({"on": on}))];
    Ok(match service {
        "light.turn_on" => {
            only(data, &["brightness", "brightness_pct", "color_temp_kelvin", "kelvin", "color_temp", "rgb_color", "transition"])?;
            let of = |k: &str| get(k).map(|v| number(v).ok_or_else(|| unknown_setting(k))).transpose();
            let brightness = match (of("brightness_pct")?, of("brightness")?) {
                (Some(p), _) => Some(percent(p)),
                (None, Some(b)) => Some(percent(b / 255.0 * 100.0).max(i64::from(b > 0.0))),
                _ => None,
            };
            if brightness == Some(0) {
                return ways("light.turn_off", &json!({}));
            }
            let kelvin = of("color_temp_kelvin")?.or(of("kelvin")?).or(of("color_temp")?.filter(|m| *m > 0.0).map(|mired| 1e6 / mired)).map(|k| k.round() as i64);
            let color = get("rgb_color").map(|c| color(c).ok_or_else(|| unknown_setting("rgb_color"))).transpose()?;
            let bare = brightness.is_none() && kelvin.is_none() && color.is_none();
            let fade = of("transition")?.map(|s| (s * 1000.0).round() as i64);
            let mut out = vec![way("light", "set", json!({"on": true, "brightness": brightness, "color_temp": kelvin, "color": color, "transition_ms": fade}))];
            if bare {
                out.extend(relay(true));
            }
            out
        }
        "light.turn_off" => {
            only(data, &["transition"])?;
            let fade = get("transition").and_then(number).map(|s| (s * 1000.0).round() as i64);
            [vec![way("light", "set", json!({"on": false, "transition_ms": fade}))], relay(false).to_vec()].concat()
        }
        "switch.turn_on" | "switch.turn_off" => {
            plain()?;
            let on = service.ends_with("on");
            [relay(on).to_vec(), vec![way("light", "set", json!({"on": on}))]].concat()
        }
        "fan.turn_on" | "fan.set_percentage" => {
            only(data, &["percentage"])?;
            let speed = get("percentage").map(|v| number(v).map(percent).ok_or_else(|| unknown_setting("percentage"))).transpose()?;
            if speed == Some(0) {
                return ways("fan.turn_off", &json!({}));
            }
            vec![way("fan", "set", json!({"on": true, "speed": speed}))]
        }
        "fan.turn_off" => {
            plain()?;
            vec![way("fan", "set", json!({"on": false}))]
        }
        "fan.set_preset_mode" => vec![way("fan", "set", json!({"preset": word("preset_mode")?}))],
        "cover.open_cover" | "cover.close_cover" => {
            plain()?;
            vec![way("cover.position", "set", json!({"position": if service.contains("open") { 100 } else { 0 }}))]
        }
        "cover.set_cover_position" => {
            only(data, &["position"])?;
            vec![way("cover.position", "set", json!({"position": percent(measure("position")?)}))]
        }
        "cover.stop_cover" => vec![way("cover.position", "stop", json!({}))],
        "lock.lock" | "lock.unlock" => {
            plain()?;
            vec![way("lock", "set", json!({"locked": service == "lock.lock"}))]
        }
        "lock.open" => {
            plain()?;
            vec![way("lock", "open", json!({}))]
        }
        "climate.turn_off" => ways("climate.set_hvac_mode", &json!({"hvac_mode": "off"}))?,
        "climate.turn_on" => vec![way("climate.zone", "set", json!({"on": true}))],
        "climate.set_hvac_mode" => {
            only(data, &["hvac_mode"])?;
            let mode = word("hvac_mode")?;
            match mode.as_str() {
                "off" => vec![way("climate.zone", "set", json!({"on": false})), way("climate.heater", "set", json!({"mode": "off"}))],
                m => vec![way("climate.zone", "set", json!({"on": true, "mode": zone_mode(m).ok_or_else(|| unknown_setting(m))?}))],
            }
        }
        "climate.set_temperature" => {
            only(data, &["temperature", "hvac_mode"])?;
            let mut w = way("climate.zone", "set", json!({"setpoint": measure("temperature")?}));
            if get("hvac_mode").is_some() {
                let mode = ways("climate.set_hvac_mode", &pick(data, &["hvac_mode"]))?.remove(0);
                w.params.extend(mode.params);
            }
            vec![w]
        }
        "climate.set_preset_mode" => {
            only(data, &["preset_mode"])?;
            let preset = word("preset_mode")?;
            vec![way("climate.heater", "set", json!({"mode": heater_mode(&preset).ok_or_else(|| unknown_setting(&preset))?}))]
        }
        "media_player.turn_on" | "media_player.turn_off" => {
            plain()?;
            vec![way("media.tv", "set", json!({"on": service.ends_with("on")}))]
        }
        "media_player.media_play" | "media_player.media_pause" | "media_player.media_stop" => {
            plain()?;
            vec![way("media.player", "set", json!({"playing": service.ends_with("play")}))]
        }
        "media_player.volume_set" => {
            only(data, &["volume_level"])?;
            let volume = percent(measure("volume_level")? * 100.0);
            vec![way("media.player", "set", json!({"volume": volume})), way("media.tv", "set", json!({"volume": volume}))]
        }
        "media_player.volume_mute" => {
            only(data, &["is_volume_muted"])?;
            let muted = need("is_volume_muted")?.as_bool().ok_or_else(|| unknown_setting("is_volume_muted"))?;
            vec![way("media.player", "set", json!({"muted": muted})), way("media.tv", "set", json!({"muted": muted}))]
        }
        "media_player.media_next_track" => vec![way("media.player", "next", json!({}))],
        "media_player.media_previous_track" => vec![way("media.player", "previous", json!({}))],
        "vacuum.start" => vec![way("vacuum", "start", json!({}))],
        "vacuum.pause" => vec![way("vacuum", "pause", json!({}))],
        "vacuum.stop" => vec![way("vacuum", "stop", json!({}))],
        "vacuum.return_to_base" => vec![way("vacuum", "dock", json!({}))],
        "vacuum.locate" => vec![way("vacuum", "locate", json!({}))],
        "button.press" => vec![way("generic.button", "press", json!({}))],
        "select.select_option" => {
            only(data, &["option"])?;
            vec![way("generic.select", "set", json!({"value": word("option")?}))]
        }
        "number.set_value" => {
            only(data, &["value"])?;
            vec![way("generic.number", "set", json!({"value": measure("value")?}))]
        }
        other => return Err(unknown_action(other)),
    })
}

/// « Soirée film » → `soiree_film`, as Home Assistant names an entity.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => out.push('a'),
            'ç' => out.push('c'),
            'è' | 'é' | 'ê' | 'ë' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' => out.push('i'),
            'ñ' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => out.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => out.push('u'),
            'œ' => out.push_str("oe"),
            c if c.is_ascii_alphanumeric() => out.push(c),
            _ if !out.ends_with('_') && !out.is_empty() => out.push('_'),
            _ => {}
        }
    }
    out.trim_end_matches('_').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::model::{Integration, Secret};

    /// A made-up home: a lamp, a plug, a door, a thermometer, a relay of two channels, a heater, and a
    /// gadget of a brand Breezone does not know.
    fn home(scenes: Value, automations: Value) -> Home {
        let device = |id: &str, name: &str, integration: &str, room: &str| Device {
            id: id.into(),
            name: name.into(),
            named: false,
            room: Some(room.into()),
            url: None,
            integration: Some(integration.into()),
            manufacturer: None,
            model: None,
            identifiers: vec![],
            connections: vec![],
        };
        let entity = |entity: &str, device: &str, name: Option<&str>, class: Option<&str>, unit: Option<&str>| Known {
            entity: entity.into(),
            uuid: format!("uuid-{entity}"),
            unique_id: format!("id-{entity}"),
            device: Some(device.into()),
            original_name: name.map(Into::into),
            class: class.map(Into::into),
            unit: unit.map(Into::into),
            ..Default::default()
        };
        let integration = |kind: &str| Integration { id: kind.into(), kind: kind.into(), title: kind.into(), host: None, settings: Secret::default() };
        let mut home = Home {
            integrations: ["hue", "shelly", "made_up_brand"].map(integration).into(),
            devices: vec![
                device("lamp", "Lampe", "hue", "salon"),
                device("plug", "Prise", "shelly", "salon"),
                device("door", "Porte", "hue", "entree"),
                device("weather", "Sonde", "hue", "entree"),
                device("two", "Relais", "shelly", "garage"),
                device("shutter", "Volet", "shelly", "garage"),
                device("odd", "Gadget", "made_up_brand", "garage"),
            ],
            ..Default::default()
        };
        let mut scene = entity("scene.a_part", "none", None, None, None);
        (scene.device, scene.unique_id) = (None, "s2".into());
        let mut lock = entity("switch.child_lock", "plug", Some("Verrou enfant"), None, None);
        lock.secondary = true;
        let raw = Raw {
            scenes: scenes.as_array().unwrap().clone(),
            automations: automations.as_array().unwrap().clone(),
            entities: vec![
                entity("light.lampe", "lamp", None, None, None),
                entity("switch.prise", "plug", None, None, None),
                lock,
                entity("binary_sensor.porte", "door", None, Some("door"), None),
                entity("sensor.temperature", "weather", None, Some("temperature"), Some("°C")),
                entity("sensor.fahrenheit", "weather", None, Some("temperature"), Some("°F")),
                entity("switch.relais_1", "two", Some("Voie 1"), None, None),
                entity("switch.relais_2", "two", Some("Voie 2"), None, None),
                entity("cover.volet", "shutter", None, None, None),
                entity("switch.gadget", "odd", None, None, None),
                scene,
            ],
        };
        read(&mut home, &raw);
        home
    }

    fn automation(a: Value) -> Result<Rule, String> {
        home(json!([{"name": "Soirée film"}, {"id": "s2", "name": "Autre"}]), json!([a])).automations.remove(0).rule.map_err(|l| l.en)
    }

    fn with_trigger(t: Value) -> Result<Vec<When>, String> {
        automation(json!({"alias": "x", "triggers": [t], "actions": [{"action": "light.turn_on", "target": {"entity_id": "light.lampe"}}]})).map(|r| r.when)
    }

    fn with_condition(c: Value) -> Result<(crate::automations::Match, Vec<If>), String> {
        automation(json!({"triggers": [{"trigger": "sun", "event": "sunset"}], "conditions": c, "actions": [{"action": "light.turn_on", "target": {"entity_id": "light.lampe"}}]}))
            .map(|r| (r.joined, r.conditions))
    }

    fn with_action(a: Value) -> Result<Vec<Do>, String> {
        automation(json!({"triggers": [{"trigger": "sun", "event": "sunset"}], "actions": a})).map(|r| r.steps)
    }

    fn driven(steps: &[Do]) -> Vec<(String, Way)> {
        steps.iter().filter_map(|s| if let Do::Drive { thing, ways } = s { Some((thing.name.clone(), ways[0].clone())) } else { None }).collect()
    }

    #[test]
    fn hours_and_the_sun_start_an_automation() {
        let time = |time: &str, days: Vec<u32>| When::Fixed(Trigger::Time { time: time.into(), days });
        // The syntax of today and that of before, a time quoted or not (its YAML then counts seconds).
        assert_eq!(with_trigger(json!({"trigger": "time", "at": ["07:30:00", 25200], "weekday": ["mon", "sun"]})).unwrap(), [time("07:30", vec![1, 7]), time("07:00", vec![1, 7])]);
        let old = automation(json!({"alias": "x", "trigger": {"platform": "time", "at": "21:00"}, "action": {"service": "switch.turn_off", "entity_id": "switch.prise"}})).unwrap();
        assert_eq!((old.when, driven(&old.steps)), (vec![time("21:00", vec![])], vec![("Prise".into(), way("switch.relay", "set", json!({"on": false})))]));
        assert!(with_trigger(json!({"trigger": "time", "at": "input_datetime.reveil"})).unwrap_err().contains("input_datetime.reveil"));

        let sun = |event, offset_minutes| When::Fixed(Trigger::Sun { event, offset_minutes, days: vec![] });
        for (offset, minutes) in [(json!("-00:45:00"), -45), (json!("00:30"), 30), (json!(-600), -10), (json!({"minutes": 5}), 5), (Value::Null, 0)] {
            assert_eq!(with_trigger(json!({"trigger": "sun", "event": "sunset", "offset": offset})).unwrap(), [sun(SunEvent::Sunset, minutes)]);
        }
        assert_eq!(with_trigger(json!({"trigger": "state", "entity_id": "sun.sun", "to": "above_horizon"})).unwrap(), [sun(SunEvent::Sunrise, 0)]);
    }

    #[test]
    fn the_state_of_a_device_starts_an_automation() {
        let one = |t: Value| {
            with_trigger(t).map(|mut w| match w.remove(0) {
                When::Holds { thing, signs, for_minutes } => (thing.name, signs[0].clone(), for_minutes),
                other => panic!("{other:?}"),
            })
        };
        let door = |open: bool, minutes: i64| Ok(("Porte".to_string(), is("sensor.contact", "open", open), minutes));
        assert_eq!(one(json!({"trigger": "state", "entity_id": ["binary_sensor.porte"], "to": "on", "from": "off", "for": "00:05:00"})), door(true, 5));
        assert_eq!(one(json!({"trigger": "state", "entity_id": "binary_sensor.porte", "to": "off", "for": {"hours": 1}})), door(false, 60));
        // Made in its pages: the entity by its id in the registry.
        assert_eq!(one(json!({"trigger": "device", "device_id": "door", "domain": "binary_sensor", "entity_id": "uuid-binary_sensor.porte", "type": "opened"})), door(true, 0));
        assert_eq!(
            one(json!({"trigger": "device", "device_id": "door", "domain": "binary_sensor", "entity_id": "uuid-binary_sensor.porte", "type": "not_opened"})),
            door(false, 0)
        );
        assert_eq!(
            one(json!({"trigger": "numeric_state", "entity_id": "sensor.temperature", "above": "25.5"})),
            Ok(("Sonde".into(), above("environment.sensor", "temperature", 25.5), 0))
        );
        assert_eq!(one(json!({"trigger": "state", "entity_id": "cover.volet", "to": "closed"})), Ok(("Volet".into(), below("cover.position", "position", 1.0), 0)));

        for (t, why) in [
            (json!({"trigger": "state", "entity_id": "binary_sensor.porte"}), "any change"),
            (json!({"trigger": "state", "entity_id": "binary_sensor.porte", "to": "on", "from": "unavailable"}), "unavailable"),
            (json!({"trigger": "state", "entity_id": "binary_sensor.porte", "to": "on", "for": 30}), "whole minutes"),
            (json!({"trigger": "state", "entity_id": "binary_sensor.porte", "to": "on", "attribute": "x"}), "attribute"),
            (json!({"trigger": "state", "entity_id": "input_boolean.vacances", "to": "on"}), "input_boolean.vacances"),
            (json!({"trigger": "numeric_state", "entity_id": "sensor.temperature", "above": 1, "below": 5}), "between two"),
            (json!({"trigger": "numeric_state", "entity_id": "sensor.fahrenheit", "above": 70}), "measure of"),
            (json!({"trigger": "state", "entity_id": "switch.gadget", "to": "on"}), "made_up_brand"),
            (json!({"trigger": "mqtt", "topic": "x"}), "mqtt"),
        ] {
            let e = with_trigger(t.clone()).unwrap_err();
            assert!(e.contains(why), "{t}: {e}");
        }
    }

    #[test]
    fn conditions_hold_when_theirs_do() {
        use crate::automations::Match;
        let hours = |from: &str, to: &str| If::Fixed(Condition::Hours { from: from.into(), to: to.into() });
        let sky = |day| If::Fixed(Condition::Daylight { day });
        assert_eq!(with_condition(json!({"condition": "time", "after": "22:00:00"})).unwrap(), (Match::All, vec![hours("22:00", "00:00")]));
        assert_eq!(
            with_condition(json!([{"condition": "time", "after": "22:00:00", "before": "06:00:00", "weekday": "sat"}])).unwrap(),
            (Match::All, vec![hours("22:00", "06:00"), If::Fixed(Condition::Days { days: vec![6] })])
        );
        // After the sunset alone ends at midnight there; with « before the sunrise », it is the night.
        assert_eq!(with_condition(json!([{"condition": "sun", "after": "sunset"}])).unwrap(), (Match::All, vec![sky(false), hours("12:00", "00:00")]));
        assert_eq!(with_condition(json!([{"condition": "sun", "after": "sunset", "before": "sunrise"}])).unwrap(), (Match::All, vec![sky(false)]));
        assert_eq!(with_condition(json!([{"condition": "sun", "before": "sunset"}])).unwrap(), (Match::Any, vec![sky(true), hours("00:00", "12:00")]));
        let either =
            json!([{"condition": "or", "conditions": [{"condition": "state", "entity_id": "sun.sun", "state": "below_horizon"}, {"condition": "time", "before": "08:00"}]}]);
        assert_eq!(with_condition(either).unwrap(), (Match::Any, vec![sky(false), hours("00:00", "08:00")]));
        // One turned off in the editor does not count.
        assert_eq!(with_condition(json!([{"condition": "template", "value_template": "x", "enabled": false}])).unwrap(), (Match::All, vec![]));

        for (c, why) in [
            (json!([{"condition": "not", "conditions": []}]), "not"),
            (json!([{"condition": "sun", "after": "sunset", "after_offset": "-01:00:00"}]), "after_offset"),
            (json!([{"condition": "state", "entity_id": "light.lampe", "state": "on", "for": "00:05:00"}]), "for"),
            (json!(["{{ is_state('light.lampe', 'on') }}"]), "template"),
            (json!([{"condition": "trigger", "id": "a"}]), "trigger"),
        ] {
            let e = with_condition(c.clone()).unwrap_err();
            assert!(e.contains(why), "{c}: {e}");
        }
    }

    #[test]
    fn actions_drive_the_same_devices() {
        let set = |t: &str, params: Value| way(t, "set", params);
        let light = |data: Value| with_action(json!([{"action": "light.turn_on", "target": {"entity_id": "light.lampe"}, "data": data}])).map(|s| driven(&s)[0].1.clone());
        assert_eq!(light(json!({"brightness_pct": 40, "color_temp_kelvin": 2700})), Ok(set("light", json!({"on": true, "brightness": 40, "color_temp": 2700}))));
        assert_eq!(
            light(json!({"brightness": 1, "rgb_color": [255, 128, 0], "transition": 2})),
            Ok(set("light", json!({"on": true, "brightness": 1, "color": "#ff8000", "transition_ms": 2000})))
        );
        assert_eq!(light(json!({"brightness_pct": 0})), Ok(set("light", json!({"on": false}))), "off, there");
        assert!(light(json!({"effect": "rainbow"})).unwrap_err().contains("effect"));

        // A whole room, or a device: its switches, without its settings.
        let names = |a: Value| with_action(json!([a])).map(|s| driven(&s).into_iter().map(|(n, _)| n).collect::<Vec<_>>());
        assert_eq!(names(json!({"action": "switch.turn_off", "target": {"area_id": "salon"}})), Ok(vec!["Prise".into()]));
        assert_eq!(names(json!({"action": "switch.turn_off", "target": {"device_id": ["two"]}})), Ok(vec!["Relais · Voie 1".into(), "Relais · Voie 2".into()]));
        assert_eq!(names(json!({"action": "homeassistant.turn_off", "target": {"entity_id": ["light.lampe", "switch.prise"]}})), Ok(vec!["Lampe".into(), "Prise".into()]));
        assert_eq!(names(json!({"device_id": "plug", "domain": "switch", "type": "turn_on", "entity_id": "uuid-switch.prise"})), Ok(vec!["Prise".into()]));

        let steps = with_action(json!([{"action": "cover.close_cover", "target": {"entity_id": "cover.volet"}}, {"delay": {"minutes": 2}}, {"action": "notify.mobile_app_x", "data": {"title": "Maison", "message": "Fermé", "data": {"tag": "x"}}}, {"scene": "scene.soiree_film"}, {"action": "scene.turn_on", "target": {"entity_id": "scene.a_part"}}])).unwrap();
        assert_eq!(driven(&steps)[0].1, set("cover.position", json!({"position": 0})));
        assert_eq!(
            steps[1..],
            [
                Do::Fixed(Step::Wait { seconds: 120 }),
                Do::Fixed(Step::Notify { message: "Maison · Fermé".into() }),
                Do::Scene { id: "0".into(), name: "Soirée film".into() },
                Do::Scene { id: "1".into(), name: "Autre".into() }
            ]
        );

        for (a, why) in [
            (json!([{"choose": []}]), "choose"),
            (json!([{"action": "light.toggle", "target": {"entity_id": "light.lampe"}}]), "light.toggle"),
            (json!([{"action": "light.turn_on", "target": {"entity_id": "switch.prise"}}]), "light.turn_on"),
            (json!([{"action": "light.turn_on", "target": {"label_id": "x"}}]), "label_id"),
            (json!([{"action": "notify.x", "data": {"message": "{{ states('sensor.x') }}"}}]), "template"),
            // One it does not understand, and nothing is taken of it.
            (json!([{"action": "light.turn_on", "target": {"entity_id": "light.lampe"}}, {"action": "shell_command.x"}]), "shell_command.x"),
            (json!([]), "does nothing"),
        ] {
            let e = with_action(a.clone()).unwrap_err();
            assert!(e.contains(why), "{a}: {e}");
        }
    }

    #[test]
    fn several_runs_at_once_only_matter_when_a_run_lasts() {
        let mode = |mode: &str, actions: Value| automation(json!({"mode": mode, "triggers": [{"trigger": "sun", "event": "sunset"}], "actions": actions})).map(|r| r.mode);
        let on = json!({"action": "light.turn_on", "target": {"entity_id": "light.lampe"}});
        assert_eq!(mode("restart", json!([on])), Ok(RunMode::Restart));
        assert_eq!(mode("parallel", json!([on])), Ok(RunMode::Single));
        assert!(mode("queued", json!([on, {"delay": 5}])).unwrap_err().contains("queued"));
        assert!(automation(json!({"use_blueprint": {"path": "x"}})).unwrap_err().contains("blueprint"));
    }

    #[test]
    fn a_scene_keeps_what_can_be_set_and_tells_the_rest() {
        let entities = json!({
            "light.lampe": {"state": "on", "brightness": 128, "color_mode": "color_temp", "color_temp_kelvin": 3000, "rgb_color": [255, 180, 107], "min_color_temp_kelvin": 2000},
            "switch.prise": "off",
            "cover.volet": {"state": "open", "current_position": 40},
            "switch.gadget": {"state": "on"},
            "input_boolean.x": "on"
        });
        let s = home(json!([{"id": "1", "name": "Soir", "entities": entities}, {"name": "Vide", "entities": {}}]), json!([])).scenes;
        let mut set = driven(&s[0].steps);
        set.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            set,
            [
                ("Lampe".to_string(), way("light", "set", json!({"on": true, "brightness": 50, "color_temp": 3000}))),
                ("Prise".to_string(), way("switch.relay", "set", json!({"on": false}))),
                ("Volet".to_string(), way("cover.position", "set", json!({"position": 40}))),
            ]
        );
        assert_eq!((s[0].entities, s[0].left.len()), (5, 2));
        assert!(s[1].steps.is_empty() && s[1].left[0].reason.en.contains("nothing"));
    }
}
