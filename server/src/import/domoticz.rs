//! The database of Domoticz (`domoticz.db`): its rooms, its hardware, its devices, its scenes and
//! its timers. Its scripts are code: they are told, not read.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;

use base64::Engine;
use serde_json::{json, Value};

use super::ha_rules::{starts_within, stray, unknown_action, unknown_setting, unknown_trigger, Known, Raw, Reader, Understood};
use super::jeedom::urlencoding;
use super::model::{Automation, Device, Entity, Home, Integration, Room, Scene};
use super::rules::{Do, When};
use super::table::Row;
use super::terms::{self, Act};
use super::{mapping, sqlite, ReadError};
use crate::automations::{Step, SunEvent, Trigger, MAX_TRIGGERS};

/// Since this version of the database, « On » opens a shutter.
const ON_OPENS: i64 = 156;

/// Reads the home out of the database.
pub fn read(input: impl Read, aside: &Path) -> Result<Home, ReadError> {
    let mut db = sqlite::open(input, aside, "DeviceStatus")?;
    let preferences = db.table("Preferences", &["Key", "nValue", "sValue"])?;
    let hardware = db.table("Hardware", &["ID", "Name", "Enabled", "Type", "Address", "Port", "Username", "Password", "Extra"])?;
    let devices = db.table("DeviceStatus", &["ID", "HardwareID", "DeviceID", "Unit", "Name", "Used", "Type", "SubType", "SwitchType", "Options"])?;
    let plans = db.table("Plans", &["ID", "Name"])?;
    let placed = db.table("DeviceToPlansMap", &["DeviceRowID", "DevSceneType", "PlanID"])?;
    let scenes = db.table("Scenes", &["ID", "Name", "SceneType"])?;
    let steps = db.table("SceneDevices", &["SceneRowID", "DeviceRowID", "Cmd", "Level", "Color", "OnDelay", "OffDelay", "Order"])?;
    let columns = ["Active", "DeviceRowID", "SceneRowID", "Time", "Type", "Cmd", "Level", "Color", "Temperature", "UseRandomness", "TimerPlan", "Days"];
    let (timers, setpoints, scene_timers) = (db.table("Timers", &columns)?, db.table("SetpointTimers", &columns)?, db.table("SceneTimers", &columns)?);
    let scripts = db.table("EventMaster", &["Name", "Interpreter", "Status"])?;
    let cameras = db.table("Cameras", &["ID", "Name", "Enabled", "Address", "Port", "Protocol", "Username", "Password", "ImageURL"])?;
    drop(db);

    let preference = |key: &str| preferences.iter().find(|p| p.text("Key") == key);
    let mut home = Home {
        history: true,
        name: preference("Title").and_then(|p| p.some("sValue")).filter(|t| t != "Domoticz"),
        version: preference("Domoticz_Version").and_then(|p| p.some("sValue")),
        // One whose name starts with `$` is hidden.
        rooms: plans.iter().filter(|p| !p.text("Name").starts_with('$')).map(|p| Room { id: p.text("ID").into(), name: p.text("Name").into(), floor: None }).collect(),
        ..Default::default()
    };
    take_hardware(&mut home, &hardware);
    let entities = take_devices(&mut home, &devices, &placed);
    take_cameras(&mut home, &cameras);
    let raw = Raw { entities, ..Default::default() };
    let made = {
        let t = Things {
            reader: Reader::new(&home, &raw),
            devices: devices.iter().map(|d| (d.text("ID"), d)).collect(),
            opens: preference("DB_Version").is_some_and(|p| p.int("nValue") >= ON_OPENS),
            plan: preference("ActiveTimerPlan").map_or(0, |p| p.int("nValue")),
        };
        let mut automations = t.timers(&timers, false);
        automations.extend(t.timers(&setpoints, true));
        automations.extend(t.scene_timers(&scene_timers, &scenes));
        distinct(&mut automations);
        automations.extend(scripts.iter().enumerate().map(|(n, s)| script(n, s)));
        (t.scenes(&scenes, &steps), automations)
    };
    (home.scenes, home.automations) = made;
    Ok(home)
}

/// The longest name Breezone takes.
const MAX_NAME: usize = 80;

/// Several automations may turn the same thing on: their names are numbered, one here has a single name.
fn distinct(all: &mut [Automation]) {
    let mut taken = HashSet::new();
    for a in all.iter_mut().filter(|a| a.rule.is_ok()) {
        let short = |len: usize| a.name.trim().chars().take(len).collect::<String>().trim().to_string();
        let mut name = short(MAX_NAME);
        let mut n = 1;
        while !taken.insert(name.to_lowercase()) {
            n += 1;
            let rank = format!(" ({n})");
            name = format!("{}{rank}", short(MAX_NAME - rank.len()));
        }
        a.name = name;
    }
}

/// The timers that do the same thing, as told by these columns: one automation each, as long as it
/// can hold them all.
fn alike<'a>(timers: impl Iterator<Item = &'a Row>, columns: &[&str]) -> Vec<Vec<&'a Row>> {
    let mut groups: Vec<(String, bool, Vec<&Row>)> = vec![];
    for t in timers {
        // What cannot be read of one does not keep the others out.
        let odd = when(t).is_err();
        let key = columns.iter().map(|c| t.text(c)).collect::<Vec<_>>().join("\u{1f}");
        match groups.iter_mut().find(|(k, o, _)| *k == key && *o == odd) {
            Some((.., l)) => l.push(t),
            None => groups.push((key, odd, vec![t])),
        }
    }
    groups.into_iter().flat_map(|(_, odd, l)| if odd { vec![l] } else { l.chunks(MAX_TRIGGERS).map(<[_]>::to_vec).collect() }).collect()
}

fn script(n: usize, s: &Row) -> Automation {
    let language = s.some("Interpreter").unwrap_or_else(|| "?".into());
    let reason = crate::text!("écrite en {0}", "written in {0}", "escrita en {0}", language);
    terms::automation(format!("script{n}"), s.text("Name"), s.int("Status") != 0, Err(reason))
}

/// The domain of Home Assistant some hardware goes by.
fn kind(h: &Row) -> String {
    match h.int("Type") {
        43 | 125 => "mqtt",
        0 | 1 | 2 | 61 => "rfxtrx",
        4 | 5 => "dsmr",
        19 | 124 => "linkytic",
        21 => "zwave_js",
        22 => "limitlessled",
        24 | 31 => "enocean",
        27 => "sma",
        38 => "hue",
        44 => "fritzbox",
        51 => "ping",
        52 | 112 => "nest",
        53 => "open_meteo",
        54 => "netatmo",
        55 => "kodi",
        64 => "solaredge",
        82 => "blebox",
        83 => "openweathermap",
        86 => "daikin",
        87 => "heos",
        91 => "yeelight",
        95 => "xiaomi_aqara",
        104 => "onkyo",
        108 => "enphase_envoy",
        115 => "tado",
        120 => "tesla_fleet",
        121 => "met",
        128 => "mitsubishi_wf_rac",
        129 => "matter",
        // Virtual switches, the counters of the machine, scripts.
        3 | 15 | 23 | 29 | 67 => mapping::OWN,
        39 | 40 | 75 | 106 => return "evohome".into(),
        94 => return h.some("Extra").map_or_else(|| "python".into(), |e| mapping::unknown(&e, "Domoticz")),
        n => return format!("Domoticz {n}"),
    }
    .into()
}

fn take_hardware(home: &mut Home, hardware: &[Row]) {
    let enabled = |h: &&Row| h.flag("Enabled", true);
    // The devices found through a broker, and the bridge to it, are two for the same broker.
    let found: HashSet<(&str, &str)> = hardware.iter().filter(enabled).filter(|h| h.int("Type") == 125).map(|h| (h.text("Address"), h.text("Port"))).collect();
    for h in hardware.iter().filter(enabled) {
        if h.int("Type") == 43 && found.contains(&(h.text("Address"), h.text("Port"))) {
            continue;
        }
        let kind = kind(h);
        let (address, port, user, password) = (h.some("Address"), h.some("Port").filter(|p| p != "0"), h.some("Username"), h.some("Password"));
        let data = match kind.as_str() {
            "mqtt" => json!({"broker": address, "port": port, "username": user, "password": password}),
            "hue" => json!({"host": address, "api_key": user}),
            "openweathermap" => json!({ "api_key": user }),
            _ => json!({"host": address, "port": port, "username": user, "password": password}),
        };
        home.integrations.push(Integration::new(h.text("ID"), kind, h.text("Name"), data));
    }
}

/// The IEEE address of a device of Zigbee2MQTT, in the id its broker gave it.
pub(super) fn ieee(id: &str) -> Option<&str> {
    let id = &id[id.find("0x")?..];
    let end = id[2..].find(|c: char| !c.is_ascii_hexdigit()).map_or(id.len(), |n| n + 2);
    (end == 18).then(|| &id[..end])
}

/// How Domoticz drives a device.
#[derive(Debug, Clone, Copy, PartialEq)]
enum How {
    Switch,
    Dimmer,
    Color,
    Blind {
        percent: bool,
    },
    Selector,
    Lock,
    Media,
    Button,
    Setpoint,
    /// A sensor, or something not known.
    No,
}

fn how(d: &Row) -> How {
    match (d.int("Type"), d.int("SwitchType")) {
        (241, _) => How::Color,
        (242, _) => How::Setpoint,
        (16..=26 | 244, 0) => How::Switch,
        (16..=26 | 244, 7) => How::Dimmer,
        (16..=26 | 244, 13 | 21) => How::Blind { percent: true },
        (16..=26 | 244, 3 | 14 | 15 | 22) => How::Blind { percent: false },
        (16..=26 | 244, 9) => How::Button,
        (16..=26 | 244, 17) => How::Media,
        (16..=26 | 244, 18) => How::Selector,
        (16..=26 | 244, 19) => How::Lock,
        _ => How::No,
    }
}

fn take_devices(home: &mut Home, devices: &[Row], placed: &[Row]) -> Vec<Known> {
    let mut known = vec![];
    // Those it only heard are not used.
    for d in devices.iter().filter(|d| d.int("Used") == 1) {
        let (row, hardware, unique) = (d.text("ID"), d.some("HardwareID"), d.text("DeviceID"));
        let brought = home.integrations.iter().find(|i| Some(&i.id) == hardware.as_ref()).map(|i| i.kind.as_str());
        let zigbee = ieee(unique).filter(|_| unique.to_lowercase().contains("zigbee2mqtt") || brought.is_some_and(|k| k.to_lowercase().contains("zigbee2mqtt")));
        let room = placed.iter().filter(|p| p.text("DeviceRowID") == row && p.int("DevSceneType") == 0).map(|p| p.text("PlanID")).find(|r| home.rooms.iter().any(|x| x.id == *r));
        // Domoticz has a device for each thing its hardware measures or does.
        let device = zigbee.map_or_else(|| row.to_string(), |z| format!("zigbee:{z}"));
        match home.devices.iter_mut().find(|x| x.id == device) {
            Some(x) => x.room = x.room.take().or(room.map(Into::into)),
            None => home.devices.push(Device {
                id: device.clone(),
                name: d.text("Name").into(),
                named: true,
                room: room.map(Into::into),
                integration: hardware.filter(|_| zigbee.is_none()),
                identifiers: vec![zigbee.map_or_else(|| ("domoticz".into(), unique.into()), mapping::zigbee2mqtt)],
                ..Default::default()
            }),
        }
        let domain = match how(d) {
            How::Switch => "switch",
            How::Dimmer | How::Color => "light",
            How::Blind { .. } => "cover",
            How::Selector => "select",
            How::Lock => "lock",
            How::Media => "media_player",
            How::Button => "button",
            How::Setpoint => "climate",
            How::No => "sensor",
        };
        let entity = format!("{domain}.{row}");
        home.entities.push(Entity { id: entity.clone(), device: Some(device.clone()), name: d.some("Name"), room: room.map(Into::into) });
        known.push(Known { entity, unique_id: unique.into(), device: Some(device), room: room.map(Into::into), original_name: d.some("Name"), ..Default::default() });
    }
    known
}

fn plain(sealed: &str) -> Option<String> {
    let text = String::from_utf8(base64::engine::general_purpose::STANDARD.decode(sealed).ok()?).ok()?;
    Some(text).filter(|t| !t.is_empty())
}

fn take_cameras(home: &mut Home, cameras: &[Row]) {
    for c in cameras.iter().filter(|c| c.flag("Enabled", true)) {
        let (user, password) = (plain(c.text("Username")), plain(c.text("Password")));
        let of = |v: &Option<String>| urlencoding(v.as_deref().unwrap_or(""));
        let path = c.text("ImageURL").trim_start_matches('/').replace("#USERNAME", &of(&user)).replace("#PASSWORD", &of(&password));
        let scheme = if c.int("Protocol") == 1 { "https" } else { "http" };
        let port = c.some("Port").filter(|p| p != "0").map(|p| format!(":{p}")).unwrap_or_default();
        let image = c.some("Address").map(|a| format!("{scheme}://{a}{port}/{path}"));
        let id = format!("camera:{}", c.text("ID"));
        home.integrations.push(Integration::new(&id, "generic", c.text("Name"), json!({"still_image_url": image, "username": user, "password": password})));
        home.devices.push(Device { id: id.clone(), name: c.text("Name").into(), named: true, integration: Some(id), ..Default::default() });
    }
}

struct Things<'a> {
    reader: Reader<'a>,
    devices: HashMap<&'a str, &'a Row>,
    opens: bool,
    /// The timer plan in use.
    plan: i64,
}

/// The days of a timer (Monday first); none for every day.
fn days(mask: i64) -> Understood<Vec<u32>> {
    let mask = match mask {
        m if m & 0x80 != 0 => return Ok(vec![]),
        m if m & 0x100 != 0 => 0x1f,
        m if m & 0x200 != 0 => 0x60,
        m => m,
    };
    let days: Vec<u32> = (0..7).filter(|d| mask >> d & 1 == 1).map(|d| d + 1).collect();
    match days.len() {
        0 => Err(unknown_trigger("timer")),
        7 => Ok(vec![]),
        _ => Ok(days),
    }
}

fn when(t: &Row) -> Understood<When> {
    if t.int("UseRandomness") != 0 {
        return Err(crate::text!("part à une heure au hasard", "starts at a random time", "se activa a una hora al azar"));
    }
    let days = days(t.int("Days"))?;
    let time = t.text("Time");
    let minutes = crate::price::clock(time).map(|c| i64::from(chrono::Timelike::hour(&c) * 60 + chrono::Timelike::minute(&c))).ok_or_else(|| unknown_trigger("timer"))?;
    let sun = |event, offset_minutes| Ok(When::Fixed(Trigger::Sun { event, offset_minutes, days: days.clone() }));
    let when = match t.int("Type") {
        0 => sun(SunEvent::Sunrise, -minutes),
        1 => sun(SunEvent::Sunrise, minutes),
        2 => Ok(When::Fixed(Trigger::Time { time: time.into(), days })),
        3 => sun(SunEvent::Sunset, -minutes),
        4 => sun(SunEvent::Sunset, minutes),
        _ => Err(crate::text!(
            "suit un calendrier que Breezone n'a pas (jour du mois, semaine paire…)",
            "follows a calendar Breezone does not have (day of the month, even week…)",
            "sigue un calendario que Breezone no tiene (día del mes, semana par…)"
        )),
    }?;
    starts_within(&when)?;
    Ok(when)
}

impl Things<'_> {
    fn name(&self, id: &str) -> String {
        self.devices.get(id).map_or_else(|| format!("#{id}"), |d| d.text("Name").to_string())
    }

    /// The names a selector shows, by their rank.
    fn option(&self, d: &Row, level: i64) -> Option<String> {
        let sealed = d.text("Options").split(';').find_map(|o| o.strip_prefix("LevelNames:"))?;
        let names = plain(sealed).unwrap_or_else(|| sealed.to_string());
        names.split('|').nth(usize::try_from(level / 10).ok()?).map(str::to_string)
    }

    /// What a command does, shortly: « On », « 40 % », « Lecture ».
    fn shown(&self, id: &str, on: bool, level: i64) -> String {
        let d = self.devices.get(id);
        let share = (0..100).contains(&level).then(|| format!("{level} %"));
        match d.map(|d| (how(d), d)) {
            Some((How::Selector, d)) if on => self.option(d, level).unwrap_or_else(|| level.to_string()),
            Some((How::Dimmer | How::Color, _)) if on => share.unwrap_or_else(|| "On".into()),
            Some((How::Blind { percent: true }, _)) if on => share.unwrap_or_else(|| "100 %".into()),
            Some((How::Blind { .. }, _)) => if on { "100 %" } else { "0 %" }.into(),
            _ => if on { "On" } else { "Off" }.into(),
        }
    }

    /// A device turned on or off, as its kind takes it.
    fn set(&self, id: &str, on: bool, level: i64, color: &str) -> Understood<Do> {
        let d = self.devices.get(id).ok_or_else(|| stray(&format!("#{id}")))?;
        let to = |domain: &str, service: &str, data: Value| self.reader.drive(self.reader.known(&format!("{domain}.{id}"))?, service, &data);
        let turn = |domain: &str| to(domain, &format!("{domain}.turn_{}", if on { "on" } else { "off" }), json!({}));
        // « On » at a level sets this level, even none.
        let level = level.clamp(0, 100);
        match how(d) {
            How::Switch => turn("switch"),
            How::Media => turn("media_player"),
            How::Dimmer | How::Color if !on => turn("light"),
            How::Dimmer => to("light", "light.turn_on", json!({ "brightness_pct": level })),
            How::Color => {
                let c: Value = serde_json::from_str(color).unwrap_or(Value::Null);
                let rgb = match c["m"].as_i64() {
                    // White.
                    None | Some(0 | 1) => Value::Null,
                    Some(3) => json!([c["r"], c["g"], c["b"]]),
                    Some(_) => return Err(unknown_setting("color")),
                };
                to("light", "light.turn_on", json!({"brightness_pct": level, "rgb_color": rgb}))
            }
            How::Blind { .. } if !self.opens => Err(crate::text!(
                "le sens de ce volet n'est pas connu : mettez Domoticz à jour avant de l'exporter",
                "the direction of this shutter is not known: update Domoticz before exporting it",
                "no se conoce el sentido de esta persiana: actualice Domoticz antes de exportarlo"
            )),
            How::Blind { percent: true } if on => to("cover", "cover.set_cover_position", json!({ "position": level })),
            How::Blind { .. } => to("cover", if on { "cover.open_cover" } else { "cover.close_cover" }, json!({})),
            How::Selector => {
                let option = self.option(d, if on { level } else { 0 }).ok_or_else(|| unknown_setting("level"))?;
                to("select", "select.select_option", json!({ "option": option }))
            }
            How::Lock => to("lock", if on { "lock.lock" } else { "lock.unlock" }, json!({})),
            How::Button if on => to("button", "button.press", json!({})),
            _ => Err(unknown_action(&format!("{} · {}", d.text("Name"), if on { "On" } else { "Off" }))),
        }
    }

    /// The timers of a device that do the same thing are one automation.
    fn timers(&self, timers: &[Row], setpoint: bool) -> Vec<Automation> {
        let known = timers.iter().filter(|t| self.devices.contains_key(t.text("DeviceRowID")));
        let groups = alike(known, &["DeviceRowID", "Cmd", "Level", "Color", "Temperature", "Active", "TimerPlan"]);
        let prefix = if setpoint { "setpoint" } else { "timer" };
        groups
            .into_iter()
            .enumerate()
            .map(|(n, list)| {
                let first = list[0];
                let (id, on, level) = (first.text("DeviceRowID"), first.int("Cmd") == 0, first.int("Level"));
                let to = if setpoint { format!("{} °C", first.text("Temperature").trim_end_matches(".0")) } else { self.shown(id, on, level) };
                let rule = || {
                    let when = list.iter().map(|t| when(t)).collect::<Understood<_>>()?;
                    let act = if setpoint {
                        let temperature = first.number("Temperature").ok_or_else(|| unknown_setting("Temperature"))?;
                        self.reader.drive(self.reader.known(&format!("climate.{id}"))?, "climate.set_temperature", &json!({ "temperature": temperature }))?
                    } else {
                        self.set(id, on, level, first.text("Color"))?
                    };
                    terms::rule(when, vec![Act::Do(act)])
                };
                terms::automation(format!("{prefix}{n}"), &format!("{} · {to}", self.name(id)), self.active(first), rule())
            })
            .collect()
    }

    fn active(&self, t: &Row) -> bool {
        t.int("Active") != 0 && t.int("TimerPlan") == self.plan
    }

    fn scene_timers(&self, timers: &[Row], scenes: &[Row]) -> Vec<Automation> {
        let one = |(n, list): (usize, Vec<&Row>)| {
            let first = list[0];
            let s = scenes.iter().find(|s| s.text("ID") == first.text("SceneRowID"))?;
            let on = first.int("Cmd") == 0;
            let rule = || {
                if !on && !group(s) {
                    return Err(unknown_action("Off"));
                }
                let when = list.iter().map(|t| when(t)).collect::<Understood<_>>()?;
                terms::rule(when, vec![Act::Do(Do::Scene { id: scene_id(s, on), name: scene_name(s, on) })])
            };
            Some(terms::automation(format!("scene{n}"), &format!("{} · {}", s.text("Name"), if on { "On" } else { "Off" }), self.active(first), rule()))
        };
        alike(timers.iter(), &["SceneRowID", "Cmd", "Active", "TimerPlan"]).into_iter().enumerate().filter_map(one).collect()
    }

    fn scenes(&self, scenes: &[Row], steps: &[Row]) -> Vec<Scene> {
        // A group is turned off too.
        let wanted = scenes.iter().flat_map(|s| [Some((s, true)), group(s).then_some((s, false))]).flatten();
        wanted.map(|(s, on)| terms::scene(scene_id(s, on), &scene_name(s, on), self.steps(s, on, steps))).collect()
    }

    /// What a scene does, in time: each of its devices waits on its own.
    fn steps(&self, s: &Row, on: bool, steps: &[Row]) -> Vec<(String, Understood<Act>)> {
        let mut own: Vec<&Row> = steps.iter().filter(|d| d.text("SceneRowID") == s.text("ID")).collect();
        own.sort_by_key(|d| d.int("Order"));
        let mut acts: Vec<(i64, &Row, bool)> = vec![];
        for d in own {
            let (after, then) = (d.int("OnDelay").max(0), d.int("OffDelay").max(0));
            if group(s) {
                acts.push((if on { after } else { then }, d, on));
            } else {
                let starts = d.int("Cmd") != 0;
                // One turned off waits for its other delay; a shutter closed does not.
                let blind = self.devices.get(d.text("DeviceRowID")).is_some_and(|d| matches!(how(d), How::Blind { .. }));
                acts.push((if starts || blind { after } else { then }, d, starts));
                if starts && then > 0 {
                    acts.push((after + then, d, false));
                }
            }
        }
        acts.sort_by_key(|(at, ..)| *at);
        let mut now = 0;
        let mut out = vec![];
        for (at, d, on) in acts {
            if at > now {
                out.push(("OnDelay".to_string(), Ok(Act::Do(Do::Fixed(Step::Wait { seconds: at - now })))));
                now = at;
            }
            let (id, level) = (d.text("DeviceRowID"), d.int("Level"));
            out.push((format!("{} · {}", self.name(id), self.shown(id, on, level)), self.set(id, on, level, d.text("Color")).map(Act::Do)));
        }
        out
    }
}

fn group(s: &Row) -> bool {
    s.int("SceneType") == 1
}

fn scene_id(s: &Row, on: bool) -> String {
    format!("{}{}", s.text("ID"), if on { "" } else { "-off" })
}

fn scene_name(s: &Row, on: bool) -> String {
    match (group(s), on) {
        (false, _) => s.text("Name").into(),
        (true, true) => format!("{} · On", s.text("Name")),
        (true, false) => format!("{} · Off", s.text("Name")),
    }
}
