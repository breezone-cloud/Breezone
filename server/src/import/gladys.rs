//! The database of Gladys Assistant (`gladys-production.db`): its houses, rooms and devices, the
//! settings of its integrations, its scenes. Its history is elsewhere, and never read.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;

use serde_json::{json, Map, Value};

use super::ha_rules::{lasting, percent, stray, tell, unknown_action, unknown_condition, unknown_trigger, Known, Raw, Reader, Understood};
use super::model::{Device, Entity, Floor, Home, Integration, Room};
use super::rules::{Do, If, Thing, When};
use super::table::Row;
use super::terms::{self, Act, Op, Says, CONTACT, LOCKED, ON_OFF};
use super::{access, mapping, sqlite, ReadError};
use crate::automations::{Condition, Step, SunEvent, Trigger};
use crate::i18n::Text;

const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

/// Reads the home out of the database, or an archive that holds it.
pub fn read(input: impl Read, aside: &Path) -> Result<Home, ReadError> {
    let mut db = sqlite::open(input, aside, "t_device_feature")?;
    let houses = db.table("t_house", &["id", "name", "selector"])?;
    let rooms = db.table("t_room", &["id", "house_id", "name"])?;
    let services = db.table("t_service", &["id", "name"])?;
    let devices = db.table("t_device", &["id", "service_id", "room_id", "name", "selector", "model", "external_id"])?;
    let features = db.table("t_device_feature", &["device_id", "name", "selector", "external_id", "category", "type", "read_only", "unit", "min", "max"])?;
    let params = db.table("t_device_param", &["device_id", "name", "value"])?;
    let variables = db.table("t_variable", &["name", "value", "service_id", "user_id"])?;
    let scenes = db.table("t_scene", &["name", "selector", "active", "triggers", "actions"])?;
    drop(db);

    let mut home = Home {
        history: true,
        name: houses.first().filter(|_| houses.len() == 1).and_then(|h| h.some("name")),
        version: variables.iter().find(|v| v.text("name") == "GLADYS_VERSION").and_then(|v| v.some("value")).map(|v| v.trim_start_matches('v').to_string()),
        // A single house needs no name in front of its rooms.
        floors: houses.iter().filter(|_| houses.len() > 1).map(|h| Floor { id: h.text("id").into(), name: h.text("name").into(), level: None }).collect(),
        rooms: rooms.iter().map(|r| Room { id: r.text("id").into(), name: r.text("name").into(), floor: r.some("house_id").filter(|_| houses.len() > 1) }).collect(),
        ..Default::default()
    };
    let services: HashMap<&str, &str> = services.iter().map(|s| (s.text("id"), s.text("name"))).collect();
    let set = Settings { params: &params, variables: &variables, services: &services };
    take_devices(&mut home, &devices, &set);
    let (known, uses) = take_features(&mut home, &devices, &features);
    let raw = Raw { entities: known, ..Default::default() };
    let made = {
        let r = Scenes { reader: Reader::new(&home, &raw), uses, devices: &devices, features: &features, houses: houses.len(), all: &scenes };
        r.read()
    };
    (home.scenes, home.automations) = made;
    Ok(home)
}

/// What the integrations were set up with.
struct Settings<'a> {
    params: &'a [Row],
    variables: &'a [Row],
    services: &'a HashMap<&'a str, &'a str>,
}

impl Settings<'_> {
    fn param(&self, device: &Row, name: &str) -> Option<String> {
        self.params.iter().find(|p| p.text("device_id") == device.text("id") && p.text("name") == name).and_then(|p| p.some("value"))
    }

    fn variable(&self, service: &str, name: &str) -> Option<String> {
        self.variables.iter().find(|v| self.services.get(v.text("service_id")) == Some(&service) && v.text("name") == name).and_then(|v| v.some("value"))
    }
}

/// The domain of Home Assistant an integration of Gladys goes by.
fn kind(service: &str) -> String {
    match service {
        "philips-hue" => "hue",
        "tp-link" => "tplink",
        "rtsp-camera" => "generic",
        "openweather" => "openweathermap",
        "telegram" => "telegram_bot",
        "ewelink" => "sonoff",
        "google-cast" => "cast",
        "xiaomi" => "xiaomi_aqara",
        "zwavejs-ui" => "zwave_js",
        "enedis" => "linky",
        "lan-manager" => "ping",
        "tasmota" | "sonos" | "nuki" | "mqtt" | "matter" | "caldav" | "netatmo" | "tuya" | "melcloud" | "broadlink" | "bluetooth" => service,
        "thermostat" | "energy-monitoring" | "matterbridge" | "example" => mapping::OWN,
        other => return mapping::unknown(other, "Gladys"),
    }
    .into()
}

/// The name of an integration, as its page calls it.
fn title(service: &str) -> String {
    match service {
        "philips-hue" => "Philips Hue",
        "tp-link" => "TP-Link",
        "rtsp-camera" => "Caméras RTSP",
        "openweather" => "OpenWeather",
        "telegram" => "Telegram",
        "ewelink" => "eWeLink",
        "google-cast" => "Google Cast",
        "xiaomi" => "Xiaomi",
        "zwavejs-ui" => "Z-Wave JS UI",
        "enedis" => "Enedis",
        "lan-manager" => "LAN Manager",
        "mqtt" => "MQTT",
        "caldav" => "CalDAV",
        "melcloud" => "MELCloud",
        other => {
            let mut c = other.chars();
            return c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
        }
    }
    .into()
}

fn take_devices(home: &mut Home, devices: &[Row], set: &Settings<'_>) {
    let mut integrations: Vec<Integration> = vec![];
    let service_of = |d: &Row| set.services.get(d.text("service_id")).copied().unwrap_or("");
    for d in devices {
        let (service, external) = (service_of(d), d.text("external_id"));
        // The bridge is what drives the lamps, not one of them.
        if service == "philips-hue" && external.starts_with("philips-hue-bridge:") {
            let data = json!({"host": set.param(d, "BRIDGE_IP_ADDRESS"), "api_key": set.param(d, "BRIDGE_USERNAME")});
            integrations.push(Integration::new(d.text("id"), "hue", d.text("name"), data));
            continue;
        }
        let named = mapping_id(external);
        let zigbee2mqtt = service == "zigbee2mqtt" || external.starts_with("homeassistant:zigbee2mqtt_");
        // One address per device, or one for them all.
        let own = match service {
            "tasmota" if set.param(d, "protocol").as_deref() == Some("http") => {
                Some(json!({"host": external.split(':').nth(1), "username": set.param(d, "username"), "password": set.param(d, "password")}))
            }
            "tp-link" => set.param(d, "TP_LINK_IP_ADDRESS").map(|ip| json!({ "host": ip })),
            "rtsp-camera" => set.param(d, "CAMERA_URL").map(|url| json!({ "stream_source": url })),
            _ => None,
        };
        let integration = if service.is_empty() || service == "zigbee2mqtt" {
            None
        } else if let Some(data) = own {
            integrations.push(Integration::new(d.text("id"), kind(service), d.text("name"), data));
            Some(d.text("id").to_string())
        } else if service == "philips-hue" {
            // `philips-hue-light:<serial of its bridge>:<number>`
            let serial = external.split(':').nth(1).unwrap_or("");
            devices.iter().find(|b| b.text("external_id") == format!("philips-hue-bridge:{serial}")).map(|b| b.text("id").to_string()).or(Some(service.into()))
        } else {
            Some(service.to_string())
        };
        home.devices.push(Device {
            id: d.text("id").into(),
            name: d.text("name").into(),
            named: true,
            room: d.some("room_id"),
            integration,
            model: d.some("model"),
            identifiers: if zigbee2mqtt { vec![mapping::zigbee2mqtt(named.trim_start_matches("zigbee2mqtt_"))] } else { ids(external) },
            ..Default::default()
        });
    }
    // What tells one device from another: not the serial number of the bridge they all have.
    let mut seen: HashMap<String, usize> = HashMap::new();
    home.devices.iter().flat_map(|d| &d.identifiers).for_each(|(_, id)| *seen.entry(id.clone()).or_default() += 1);
    home.devices.iter_mut().for_each(|d| d.identifiers.retain(|(_, id)| seen[id] == 1));

    let used: HashSet<&str> = home.devices.iter().filter_map(|d| d.integration.as_deref()).collect();
    let mut services: Vec<&str> = set.services.values().copied().collect();
    services.sort_unstable();
    for service in services {
        let v = |name: &str| set.variable(service, name);
        let data = match service {
            "mqtt" => broker(v("MQTT_URL"), v("MQTT_USERNAME"), v("MQTT_PASSWORD")),
            "openweather" => v("OPENWEATHER_API_KEY").map(|k| json!({ "api_key": k })),
            "telegram" => v("TELEGRAM_API_KEY").map(|k| json!({ "api_key": k })),
            "melcloud" => v("MELCLOUD_USERNAME").map(|u| json!({"email": u, "password": v("MELCLOUD_PASSWORD")})),
            "tuya" => v("TUYA_ACCESS_KEY").map(|k| {
                let region = match v("TUYA_ENDPOINT").as_deref() {
                    Some("china") => "cn",
                    Some("westernAmerica") => "us",
                    Some("easternAmerica") => "ueaz",
                    Some("westernEurope") => "weu",
                    Some("india") => "in",
                    _ => "eu",
                };
                json!({"access_id": k, "access_secret": v("TUYA_SECRET_KEY"), "uid": v("TUYA_APP_ACCOUNT_UID"), "region": region})
            }),
            "netatmo" => v("NETATMO_CLIENT_ID").map(|_| json!({})),
            _ => None,
        };
        if used.contains(service) || data.is_some() {
            integrations.push(Integration::new(service, kind(service), title(service), data.unwrap_or_else(|| json!({}))));
        }
    }
    // The calendar of each user.
    for url in set.variables.iter().filter(|v| v.text("name") == "CALDAV_URL" && !v.text("value").is_empty()) {
        let user = url.text("user_id");
        let of = |name: &str| set.variables.iter().find(|v| v.text("user_id") == user && v.text("name") == name).and_then(|v| v.some("value"));
        let data = json!({"url": url.text("value"), "username": of("CALDAV_USERNAME"), "password": of("CALDAV_PASSWORD")});
        integrations.push(Integration::new(format!("caldav:{user}"), "caldav", title("caldav"), data));
    }
    home.integrations = integrations;
}

/// What is after the first part of an external id (`mqtt:porte` → `porte`).
fn mapping_id(external: &str) -> &str {
    external.split_once(':').map_or(external, |(_, id)| id)
}

fn ids(external: &str) -> Vec<(String, String)> {
    let mut parts = external.split(':');
    let service = parts.next().unwrap_or("");
    parts.map(|id| (service.to_string(), id.to_string())).collect()
}

/// An address `mqtt://host:1883`; one that is encrypted or goes through the web is left to its user.
fn broker(url: Option<String>, username: Option<String>, password: Option<String>) -> Option<Value> {
    let url = url?;
    let plain = url.strip_prefix("mqtt://").or_else(|| (!url.contains("://")).then_some(url.as_str()));
    let port = plain.and_then(|u| u.rsplit_once(':')).and_then(|(_, p)| p.trim_end_matches('/').parse::<u16>().ok());
    Some(json!({"broker": plain.map(access::bare_host), "port": port, "username": username, "password": password}))
}

/// What a feature is here: its entity, what its value says, what setting it does.
struct Use {
    entity: String,
    says: Option<Says>,
    sets: Sets,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sets {
    Nothing,
    /// Turned on or off, by the service of its kind.
    OnOff,
    /// A percentage of its range.
    Share {
        service: &'static str,
        key: &'static str,
        min: f64,
        max: f64,
    },
    Mired,
    Kelvin,
    Color,
    Cover,
    Lock,
    Setpoint,
    Mode(&'static [&'static str]),
    Heater,
    /// Whatever the value.
    Press(&'static str),
}

const THERMOSTAT_MODES: &[&str] = &["off", "heat", "cool", "auto"];
const AIR_MODES: &[&str] = &["auto", "cool", "heat", "dry", "fan_only"];

fn unit(name: &str) -> &str {
    match name {
        "celsius" => "°C",
        "fahrenheit" => "°F",
        "percent" => "%",
        "lux" => "lx",
        "milli-bar" => "mbar",
        "watt" => "W",
        "kilowatt" => "kW",
        "watt-hour" => "Wh",
        "kilowatt-hour" => "kWh",
        other => other,
    }
}

/// The class of a measure, for its category.
fn class(category: &str, kind: &str) -> Option<&'static str> {
    Some(match (category, kind) {
        ("temperature-sensor", _) => "temperature",
        ("humidity-sensor", _) => "humidity",
        ("pressure-sensor", _) => "pressure",
        ("co2-sensor", _) => "carbon_dioxide",
        ("light-sensor", _) => "illuminance",
        ("battery", _) => "battery",
        ("switch" | "energy-sensor", "power") => "power",
        ("switch" | "energy-sensor", "energy" | "index") => "energy",
        _ => return None,
    })
}

fn take_features(home: &mut Home, devices: &[Row], features: &[Row]) -> (Vec<Known>, HashMap<String, Use>) {
    let mut known: Vec<Known> = vec![];
    let mut uses = HashMap::new();
    for d in devices.iter().filter(|d| home.devices.iter().any(|h| h.id == d.text("id"))) {
        let own: Vec<&Row> = features.iter().filter(|f| f.text("device_id") == d.text("id")).collect();
        let lamps = own.iter().filter(|f| f.text("category") == "light" && f.text("type") == "binary").count();
        for f in own {
            let (category, kind, selector) = (f.text("category"), f.text("type"), f.text("selector"));
            let (min, max) = (f.number("min").unwrap_or(0.0), f.number("max").unwrap_or(100.0));
            let settable = !f.flag("read_only", false);
            let share = |service, key| if max > min { Sets::Share { service, key, min, max } } else { Sets::Nothing };
            // The whole of a device for one entity, or one per feature.
            let (domain, whole, class, says, sets) = match (category, kind) {
                ("light", "binary") => ("light", lamps == 1, None, Some(ON_OFF), Sets::OnOff),
                ("light", "brightness") => ("light", lamps <= 1, None, Some(Says::Light), share("light.turn_on", "brightness_pct")),
                ("light", "temperature") => (
                    "light",
                    lamps <= 1,
                    None,
                    None,
                    if min >= 1000.0 {
                        Sets::Kelvin
                    } else if min >= 100.0 {
                        Sets::Mired
                    } else {
                        Sets::Nothing
                    },
                ),
                ("light", "color") => ("light", lamps <= 1, None, None, Sets::Color),
                ("switch" | "siren" | "child-lock" | "input", "binary") => ("switch", false, None, Some(ON_OFF), Sets::OnOff),
                ("shutter" | "curtain", "state") => ("cover", true, None, Some(Says::States(&[(-1.0, "closed"), (1.0, "open")])), Sets::Cover),
                ("shutter" | "curtain", "position") => ("cover", true, None, Some(Says::Opening), share("cover.set_cover_position", "position")),
                ("lock", "binary" | "state") => ("lock", true, None, Some(LOCKED), Sets::Lock),
                ("thermostat" | "air-conditioning" | "water-heater", "target-temperature") => ("climate", true, None, None, Sets::Setpoint),
                ("thermostat", "mode") => ("climate", true, None, None, Sets::Mode(THERMOSTAT_MODES)),
                ("air-conditioning", "mode") => ("climate", true, None, None, Sets::Mode(AIR_MODES)),
                ("air-conditioning", "binary") => ("climate", true, None, None, Sets::OnOff),
                ("heater", "pilot-wire-mode") => ("climate", true, None, None, Sets::Heater),
                ("fan", "percent" | "speed") => ("fan", true, None, None, share("fan.set_percentage", "percentage")),
                ("television", "binary") => ("media_player", true, None, Some(ON_OFF), Sets::OnOff),
                ("television" | "music", "volume") => ("media_player", true, None, None, share("media_player.volume_set", "volume_level")),
                ("television" | "music", "play") => ("media_player", true, None, None, Sets::Press("media_player.media_play")),
                ("television" | "music", "pause") => ("media_player", true, None, None, Sets::Press("media_player.media_pause")),
                ("television" | "music", "next") => ("media_player", true, None, None, Sets::Press("media_player.media_next_track")),
                ("television" | "music", "previous") => ("media_player", true, None, None, Sets::Press("media_player.media_previous_track")),
                ("vacuum-cleaner", "dock") => ("vacuum", true, None, None, Sets::Press("vacuum.return_to_base")),
                ("button", "push") => ("button", false, None, None, Sets::Press("button.press")),
                ("opening-sensor", "binary") => ("binary_sensor", false, Some("door"), Some(CONTACT), Sets::Nothing),
                ("motion-sensor", "binary") => ("binary_sensor", false, Some("motion"), Some(ON_OFF), Sets::Nothing),
                ("presence-sensor", "binary") => ("binary_sensor", false, Some("presence"), Some(ON_OFF), Sets::Nothing),
                ("leak-sensor", "binary") => ("binary_sensor", false, Some("moisture"), Some(ON_OFF), Sets::Nothing),
                ("smoke-sensor", "binary") => ("binary_sensor", false, Some("smoke"), Some(ON_OFF), Sets::Nothing),
                ("vibration-sensor", "binary") => ("binary_sensor", false, Some("vibration"), Some(ON_OFF), Sets::Nothing),
                (_, "binary") => ("binary_sensor", false, None, Some(ON_OFF), Sets::Nothing),
                _ => ("sensor", false, class(category, kind), Some(Says::Measure { whole: kind == "integer" || category == "battery" }), Sets::Nothing),
            };
            let entity = format!("{domain}.{}", if whole { d.text("selector") } else { selector });
            if !known.iter().any(|k| k.entity == entity) {
                home.entities.push(Entity { id: entity.clone(), device: d.some("id"), name: f.some("name"), room: d.some("room_id") });
                known.push(Known {
                    entity: entity.clone(),
                    unique_id: f.text("external_id").into(),
                    device: d.some("id"),
                    room: d.some("room_id"),
                    original_name: f.some("name").filter(|_| !whole),
                    class: class.map(Into::into),
                    unit: f.some("unit").map(|u| unit(&u).to_string()),
                    secondary: category == "child-lock",
                    ..Default::default()
                });
            }
            uses.insert(selector.to_string(), Use { entity, says, sets: if settable { sets } else { Sets::Nothing } });
        }
    }
    (known, uses)
}

struct Scenes<'a> {
    reader: Reader<'a>,
    uses: HashMap<String, Use>,
    devices: &'a [Row],
    features: &'a [Row],
    houses: usize,
    all: &'a [Row],
}

fn computed() -> Text {
    crate::text!("utilise une valeur calculée", "uses a computed value", "usa un valor calculado")
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).filter(|n| n.is_finite())
}

/// The value of a step: typed, or a formula that is only a number.
fn value_of(v: &Value) -> Understood<f64> {
    v.get("evaluate_value").filter(|e| !e.is_null()).or_else(|| v.get("value")).and_then(number).ok_or_else(computed)
}

fn texts(v: &Value, many: &str, one: &str) -> Vec<String> {
    let list: Vec<String> = v[many].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    if list.is_empty() {
        v[one].as_str().map(str::to_string).into_iter().collect()
    } else {
        list
    }
}

fn days(v: &Value) -> Vec<u32> {
    let mut days: Vec<u32> =
        v["days_of_the_week"].as_array().into_iter().flatten().filter_map(|d| DAYS.iter().position(|x| Some(*x) == d.as_str())).map(|n| n as u32 + 1).collect();
    days.sort_unstable();
    days
}

impl Scenes<'_> {
    fn read(&self) -> (Vec<super::model::Scene>, Vec<super::model::Automation>) {
        let (mut scenes, mut automations) = (vec![], vec![]);
        for (n, s) in self.all.iter().enumerate() {
            let (name, actions) = (s.text("name"), s.json("actions"));
            let triggers = triggers(s);
            if triggers.is_empty() {
                scenes.push(terms::scene(n, name, self.flow(&actions, &actions)));
                continue;
            }
            let rule = || {
                let when = triggers.iter().map(|t| self.trigger(t)).collect::<Understood<Vec<_>>>()?.concat();
                let acts = self.flow(&actions, &actions).into_iter().map(|(_, a)| a).collect::<Understood<Vec<_>>>()?;
                terms::rule(when, acts)
            };
            automations.push(terms::automation(n, name, s.flag("active", true), rule()));
        }
        (scenes, automations)
    }

    fn used(&self, selector: &str) -> Understood<(&Use, &Known)> {
        let u = self.uses.get(selector).ok_or_else(|| stray(selector))?;
        Ok((u, self.reader.known(&u.entity)?))
    }

    fn compared(&self, selector: &str, op: &str, value: f64) -> Understood<(Thing, Vec<super::rules::Sign>)> {
        let (u, k) = self.used(selector)?;
        let says = u.says.ok_or_else(|| unknown_condition(k.original_name.as_deref().unwrap_or(selector)))?;
        terms::compared(&self.reader, k, says, Op::read(op).ok_or_else(|| unknown_condition(op))?, value)
    }

    /// The sun and the people of a house: Breezone has a single one of each.
    fn one_house(&self) -> Understood<()> {
        if self.houses > 1 {
            return Err(crate::text!("dépend d'une maison parmi plusieurs", "depends on one house among several", "depende de una casa entre varias"));
        }
        Ok(())
    }

    fn trigger(&self, t: &Value) -> Understood<Vec<When>> {
        let kind = t["type"].as_str().unwrap_or("?");
        match kind {
            "device.new-state" => {
                let op = t["operator"].as_str().unwrap_or("?");
                if op == "changed" {
                    return Err(crate::text!("part à n'importe quel changement d'état", "starts at any change of state", "se activa con cualquier cambio de estado"));
                }
                let for_minutes = match number(&t["for_duration"]) {
                    Some(ms) => lasting(Some(&json!(ms / 1000.0)))?,
                    None => 0,
                };
                let value = number(&t["value"]).ok_or_else(computed)?;
                let of = |s: &String| self.compared(s, op, value).map(|(thing, signs)| When::Holds { thing, signs, for_minutes });
                texts(t, "device_features", "device_feature").iter().map(of).collect()
            }
            "time.changed" => {
                let days = days(t);
                match t["scheduler_type"].as_str().unwrap_or("?") {
                    "every-day" => {}
                    "every-week" if !days.is_empty() => {}
                    "interval" => return Err(crate::text!("se répète à intervalle régulier", "repeats at a regular interval", "se repite a intervalos regulares")),
                    other => return Err(unknown_trigger(&format!("time: {other}"))),
                }
                let time = t["time"].as_str().filter(|t| crate::price::clock(t).is_some()).ok_or_else(|| unknown_trigger("time"))?;
                Ok(vec![When::Fixed(Trigger::Time { time: time.into(), days: if t["scheduler_type"] == "every-week" { days } else { vec![] } })])
            }
            "time.sunrise" | "time.sunset" => {
                self.one_house()?;
                let event = if kind == "time.sunrise" { SunEvent::Sunrise } else { SunEvent::Sunset };
                Ok(vec![When::Fixed(Trigger::Sun { event, offset_minutes: t["offset"].as_i64().unwrap_or(0), days: vec![] })])
            }
            "house.empty" | "house.no-longer-empty" => {
                self.one_house()?;
                Ok(vec![When::Fixed(Trigger::Presence { home: kind != "house.empty", user: None })])
            }
            "user.back-home" | "user.left-home" => Err(crate::text!("suit la présence d'une personne", "follows the presence of a person", "sigue la presencia de una persona")),
            other => Err(unknown_trigger(other)),
        }
    }

    /// The steps of a list of groups: those of a group run at once, the next group after them, once
    /// the longest of its waits is over.
    /// `whole`: the scene, where a variable names the step it comes from.
    fn flow(&self, groups: &Value, whole: &Value) -> Vec<(String, Understood<Act>)> {
        let mut out = vec![];
        for group in groups.as_array().into_iter().flatten() {
            let mut group: Vec<&Value> = group.as_array().into_iter().flatten().collect();
            let checks = |a: &Value| a["type"].as_str().is_some_and(|t| t.starts_with("condition.") || t.starts_with("house.is-"));
            // The others of its group do not wait for a test.
            let mixed = group.iter().any(|a| checks(a)) && group.iter().any(|a| !checks(a));
            group.sort_by_key(|a| a["type"] == "delay");
            let mut longest = 0;
            for a in group {
                let kind = a["type"].as_str().unwrap_or("?").to_string();
                if mixed && checks(a) {
                    out.push((kind, Err(crate::text!("vérifie une condition en cours de route", "checks a condition along the way", "comprueba una condición a mitad de camino"))));
                    continue;
                }
                match self.step(a, whole) {
                    Ok(acts) => {
                        for act in acts {
                            match act {
                                Act::Do(Do::Fixed(Step::Wait { seconds })) => longest = longest.max(seconds),
                                act => out.push((kind.clone(), Ok(act))),
                            }
                        }
                    }
                    Err(e) => out.push((kind, Err(e))),
                }
            }
            if longest > 0 {
                out.push(("delay".into(), Ok(Act::Do(Do::Fixed(Step::Wait { seconds: longest })))));
            }
        }
        out
    }

    fn step(&self, a: &Value, whole: &Value) -> Understood<Vec<Act>> {
        let kind = a["type"].as_str().unwrap_or("?");
        let one = |d: Do| Ok(vec![Act::Do(d)]);
        match kind {
            "light.turn-on" | "light.turn-off" => self.switch(texts(a, "devices", "device").iter().map(|d| self.first(d, "light")), kind.ends_with("on")),
            "switch.turn-on" | "switch.turn-off" => {
                let features = texts(a, "device_features", "device_feature");
                if features.is_empty() {
                    return self.switch(texts(a, "devices", "device").iter().map(|d| self.first(d, "switch")), kind.ends_with("on"));
                }
                self.switch(features.into_iter().map(Ok), kind.ends_with("on"))
            }
            "device.set-value" => one(self.set(a["device_feature"].as_str().ok_or_else(|| unknown_action(kind))?, value_of(a)?)?),
            "delay" => {
                let factor = match a["unit"].as_str() {
                    Some("milliseconds") => 0.001,
                    Some("seconds") => 1.0,
                    Some("minutes") => 60.0,
                    Some("hours") => 3600.0,
                    _ => return Err(unknown_action(kind)),
                };
                let seconds = (value_of(a)? * factor).round() as i64;
                Ok(if seconds > 0 { vec![Act::Do(Do::Fixed(Step::Wait { seconds }))] } else { vec![] })
            }
            "message.send" => {
                let text = a["text"].as_str().unwrap_or("");
                if text.contains("{{") {
                    return Err(computed());
                }
                one(Do::Fixed(tell(&json!({ "message": text }))?))
            }
            "scene.start" => {
                let target = self.all.iter().enumerate().find(|(_, s)| Some(s.text("selector")) == a["scene"].as_str());
                let (n, s) = target.ok_or_else(|| unknown_action(kind))?;
                if !triggers(s).is_empty() {
                    return Err(starts_automation(s.text("name")));
                }
                one(Do::Scene { id: n.to_string(), name: s.text("name").into() })
            }
            // Its value is read where it is used.
            "device.get-value" => Ok(vec![]),
            "condition.if-then-else" => {
                let test = a["if"].as_array().into_iter().flatten().map(|c| self.test(c, whole)).collect::<Understood<_>>()?;
                let branch = |key: &str| {
                    let acts = self.flow(&a[key], whole).into_iter().map(|(_, a)| a).collect::<Understood<Vec<_>>>()?;
                    let plain = |a| match a {
                        Act::Do(d) => Ok(d),
                        _ => Err(crate::text!("des tests dans un test", "tests within a test", "comprobaciones dentro de otra")),
                    };
                    acts.into_iter().map(plain).collect::<Understood<Vec<_>>>()
                };
                Ok(vec![Act::Branch { test: If::All(test), then: branch("then")?, otherwise: branch("else")? }])
            }
            "condition.only-continue-if" | "condition.check-time" | "house.is-empty" | "house.is-not-empty" => Ok(vec![Act::Only(self.test(a, whole)?)]),
            other => Err(unknown_action(other)),
        }
    }

    fn test(&self, c: &Value, whole: &Value) -> Understood<If> {
        let kind = c["type"].as_str().unwrap_or("?");
        match kind {
            "condition.only-continue-if" => {
                let each = c["conditions"].as_array().into_iter().flatten().map(|c| {
                    let selector = match c["device_feature"].as_str() {
                        Some(s) => s,
                        None => c["variable"].as_str().and_then(|v| read_before(whole, v)).ok_or_else(computed)?,
                    };
                    self.compared(selector, c["operator"].as_str().unwrap_or("?"), value_of(c)?).map(|(thing, signs)| If::Holds { thing, signs })
                });
                let each = each.collect::<Understood<Vec<_>>>()?;
                if each.is_empty() {
                    return Err(unknown_condition(kind));
                }
                Ok(If::Any(each))
            }
            "condition.check-time" => {
                let mut all = vec![];
                let (after, before) = (c["after"].as_str(), c["before"].as_str());
                if after.is_some() || before.is_some() {
                    all.push(If::Fixed(Condition::Hours { from: after.unwrap_or("00:00").into(), to: before.unwrap_or("00:00").into() }));
                }
                let days = days(c);
                if !days.is_empty() {
                    all.push(If::Fixed(Condition::Days { days }));
                }
                Ok(If::All(all))
            }
            "house.is-empty" | "house.is-not-empty" => {
                self.one_house()?;
                Ok(If::Fixed(Condition::Presence { home: kind == "house.is-not-empty", user: None }))
            }
            other => Err(unknown_condition(other)),
        }
    }

    /// The first feature of a device that turns it on, as Gladys looks for it.
    fn first(&self, device: &str, category: &str) -> Understood<String> {
        let id = self.devices.iter().find(|d| d.text("selector") == device).map(|d| d.text("id")).ok_or_else(|| stray(device))?;
        let f = self.features.iter().find(|f| f.text("device_id") == id && f.text("category") == category && f.text("type") == "binary");
        f.map(|f| f.text("selector").to_string()).ok_or_else(|| stray(device))
    }

    fn switch(&self, features: impl Iterator<Item = Understood<String>>, on: bool) -> Understood<Vec<Act>> {
        features.map(|f| self.set(&f?, f64::from(u8::from(on))).map(Act::Do)).collect()
    }

    fn set(&self, selector: &str, value: f64) -> Understood<Do> {
        let (u, k) = self.used(selector)?;
        let kind = k.entity.split('.').next().unwrap_or("");
        let named = |list: &[&'static str]| (value >= 0.0 && value.fract() == 0.0).then(|| list.get(value as usize).copied()).flatten();
        let no = || unknown_action(&format!("{} = {value}", k.original_name.as_deref().unwrap_or(kind)));
        let (service, data) = match u.sets {
            Sets::Nothing => return Err(no()),
            Sets::OnOff => (format!("{kind}.{}", if value > 0.0 { "turn_on" } else { "turn_off" }), json!({})),
            Sets::Share { service, key, min, max } => {
                let share = (value - min) / (max - min);
                (service.into(), json!({ key: if key == "volume_level" { json!(share.clamp(0.0, 1.0)) } else { json!(percent(share * 100.0)) } }))
            }
            Sets::Mired => ("light.turn_on".into(), json!({ "color_temp": value })),
            Sets::Kelvin => ("light.turn_on".into(), json!({ "color_temp_kelvin": value })),
            Sets::Color => {
                let rgb = value as u32;
                ("light.turn_on".into(), json!({ "rgb_color": [rgb >> 16 & 255, rgb >> 8 & 255, rgb & 255] }))
            }
            Sets::Cover => (["cover.close_cover", "cover.stop_cover", "cover.open_cover"].get((value + 1.0) as usize).ok_or_else(no)?.to_string(), json!({})),
            Sets::Lock => (if value > 0.0 { "lock.lock" } else { "lock.unlock" }.into(), json!({})),
            Sets::Setpoint => ("climate.set_temperature".into(), json!({ "temperature": value })),
            Sets::Mode(modes) => ("climate.set_hvac_mode".into(), json!({ "hvac_mode": named(modes).ok_or_else(no)? })),
            Sets::Heater => match named(&["off", "frost_protection", "eco", "", "", "comfort"]).filter(|m| !m.is_empty()).ok_or_else(no)? {
                "off" => ("climate.turn_off".into(), json!({})),
                preset => ("climate.set_preset_mode".into(), json!({ "preset_mode": preset })),
            },
            Sets::Press(service) => (service.into(), Value::Object(Map::new())),
        };
        self.reader.drive(k, &service, &data)
    }
}

pub(super) fn starts_automation(name: &str) -> Text {
    crate::text!("lance « {0} », qui devient une automatisation", "starts “{0}”, which becomes an automation", "inicia «{0}», que pasa a ser una automatización", name)
}

fn triggers(s: &Row) -> Vec<Value> {
    match s.json("triggers") {
        Value::Array(l) => l,
        _ => vec![],
    }
}

/// The feature a variable was read from: `0.1.last_value` is the second step of the first group.
fn read_before<'v>(whole: &'v Value, variable: &str) -> Option<&'v str> {
    let variable = variable.replace(['[', ']'], "");
    let step = variable.strip_suffix(".last_value")?.split('.').try_fold(whole, |v, part| match v {
        Value::Array(l) => l.get(part.parse::<usize>().ok()?),
        v => v.get(part),
    })?;
    step["device_feature"].as_str().filter(|_| step["type"] == "device.get-value")
}
