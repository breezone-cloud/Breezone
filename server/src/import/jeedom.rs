//! A backup of Jeedom (`backup-Jeedom-….tar.gz`): the dump of its database, and the key its
//! passwords are encrypted with. Its history is let go by, and nothing is written to disk.

use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Read};

use aes::cipher::{BlockCipherDecrypt, KeyInit};
use base64::Engine;
use hkdf::hmac::{Hmac, Mac};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::ha_rules::{percent, stray, tell, unknown_action, unknown_condition, unknown_trigger, Known, Raw, Reader, Understood};
use super::model::{Device, Entity, Floor, Home, Integration, Room};
use super::rules::{Do, If, Thing, When};
use super::table::Row;
use super::terms::{self, Act, Op, Says, CONTACT, ON_OFF};
use super::{broken, clean, gladys::starts_automation, mapping, sqldump, ReadError};
use crate::automations::{Condition, Step, Trigger};
use crate::i18n::Text;

const TABLES: [&str; 9] = ["object", "eqLogic", "cmd", "config", "scenario", "scenarioElement", "scenarioSubElement", "scenarioExpression", "update"];
/// Entries gone through: a Jeedom has its own code in its backups.
const MAX_ENTRIES: usize = 1_000_000;
/// What is gone through of the archive, once unzipped.
const MAX_PLAIN: u64 = 64 * 1024 * 1024 * 1024;
/// The key, the version.
const MAX_SMALL: u64 = 4096;
/// Blocks inside one another, in a scenario or its conditions.
const MAX_DEPTH: usize = 16;

/// Reads the home out of a backup.
pub fn read(input: impl Read) -> Result<Home, ReadError> {
    let (mut tables, mut key, mut version, mut made_at) = (None, None, None, None);
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(input).take(MAX_PLAIN));
    for (n, entry) in archive.entries().map_err(|_| ReadError::NotABackup)?.enumerate() {
        if n >= MAX_ENTRIES {
            return Err(broken("too many entries"));
        }
        let mut entry = entry.map_err(|e| if n == 0 { ReadError::NotABackup } else { broken(e) })?;
        match clean(&entry.path_bytes()).as_str() {
            "DB_backup.sql" => {
                made_at = entry.header().mtime().ok().and_then(|t| chrono::DateTime::from_timestamp(t as i64, 0)).map(|t| t.to_rfc3339());
                tables = Some(sqldump::read(BufReader::with_capacity(64 * 1024, entry), &TABLES).map_err(broken)?);
            }
            "data/jeedom_encryption.key" => {
                let mut text = Zeroizing::new(vec![]);
                entry.by_ref().take(MAX_SMALL).read_to_end(&mut text).map_err(broken)?;
                key = Some(Zeroizing::new(<[u8; 32]>::from(Sha256::digest(&*text))));
            }
            "core/config/version" => {
                let mut text = String::new();
                entry.by_ref().take(MAX_SMALL).read_to_string(&mut text).map_err(broken)?;
                version = Some(text.trim().to_string()).filter(|v| !v.is_empty());
            }
            _ => {}
        }
        // The rest is the code of the box.
        if tables.is_some() && key.is_some() && version.is_some() {
            break;
        }
    }
    let box_ = Jeedom { tables: tables.ok_or(ReadError::NoConfiguration)?, key };
    if box_.rows("eqLogic").is_empty() && box_.rows("object").is_empty() {
        return Err(ReadError::NoConfiguration);
    }
    let mut home = Home { name: box_.config("core", "name"), version: box_.config("core", "version").or(version), made_at, history: true, ..Default::default() };
    box_.places(&mut home);
    let entities = box_.devices(&mut home);
    let (entities, uses) = box_.commands(&mut home, entities);
    let raw = Raw { entities, ..Default::default() };
    let made = Scenarios { reader: Reader::new(&home, &raw), jeedom: &box_, uses }.read();
    (home.scenes, home.automations) = made;
    Ok(home)
}

struct Jeedom {
    tables: HashMap<String, Vec<Row>>,
    key: Option<Zeroizing<[u8; 32]>>,
}

/// A row and its settings, their passwords in clear.
struct Conf<'a> {
    jeedom: &'a Jeedom,
    values: Value,
}

impl Conf<'_> {
    fn get(&self, key: &str) -> Option<String> {
        let text = match &self.values[key] {
            Value::String(s) => s.trim().to_string(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => i32::from(*b).to_string(),
            _ => return None,
        };
        self.jeedom.clear(text).filter(|v| !v.is_empty())
    }
}

/// How the settings of a plugin are called: under the names of Home Assistant, then its own. The
/// first one is what it cannot do without.
fn names(plugin: &str) -> &'static [(&'static str, &'static str)] {
    match plugin {
        "networks" | "broadlink" | "denonavr" | "yeelight" | "shelly" | "wled" => &[("host", "ip")],
        "sonos" | "sonos3" => &[("host", "ip_address")],
        "livebox" => &[("host", "ip"), ("username", "username"), ("password", "password")],
        "kodi" => &[("host", "ip"), ("port", "port"), ("username", "username"), ("password", "password")],
        "caldav" => &[("url", "url"), ("username", "username"), ("password", "password")],
        "hyperion" => &[("host", "ip"), ("port", "port")],
        "lgTV" => &[("host", "addr"), ("client_secret", "key")],
        "unifiprotect" => &[("host", "controller_ip"), ("port", "controller_port"), ("api_key", "api_key")],
        "surveillancestation" => &[("host", "ip"), ("port", "port"), ("username", "user"), ("password", "password"), ("ssl", "https")],
        "aristonBoiler" => &[("email", "email"), ("password", "password")],
        _ => &[],
    }
}

/// The domain of Home Assistant a plugin goes by.
fn kind(plugin: &str) -> String {
    match plugin {
        "mqtt2" | "jMQTT" => "mqtt",
        "philipsHue" => "hue",
        "zigbee" => "zha",
        "openzwave" | "zwavejs" => "zwave_js",
        "camera" => "generic",
        "networks" => "ping",
        "sonos3" => "sonos",
        "weather" => "open_meteo",
        "lgTV" => "webostv",
        "ikealight" => "tradfri",
        "surveillancestation" => "synology_dsm",
        "aristonBoiler" => "ariston",
        "tesla" => "tesla_fleet",
        "husqvarna" => "husqvarna_automower",
        "gcast" => "cast",
        "rfxcom" => "rfxtrx",
        "teleinfo" => "linkytic",
        "enedis" => "linky",
        "grdf" => "gazpar",
        "Freebox_OS" => "freebox",
        "tahoma" => "overkiz",
        "sonos" | "broadlink" | "livebox" | "caldav" | "netatmo" | "tado" | "hyperion" | "denonavr" | "unifiprotect" | "shelly" | "kodi" | "yeelight" | "wled" | "ocpp"
        | "matter" => plugin,
        "virtual" | "script" | "thermostat" | "alarm" | "mode" | "agenda" | "heliotrope" | "groupe" => mapping::OWN,
        other => return mapping::unknown(other, "Jeedom"),
    }
    .into()
}

fn title(plugin: &str) -> &str {
    match plugin {
        "mqtt2" => "MQTT Manager",
        "philipsHue" => "Philips Hue",
        "openzwave" | "zwavejs" => "Z-Wave",
        "camera" => "Caméra",
        "networks" => "Réseaux",
        "weather" => "Météo",
        "lgTV" => "LG TV",
        "surveillancestation" => "Surveillance Station",
        "aristonBoiler" => "Ariston",
        "gcast" => "Google Cast",
        "rfxcom" => "RFXCOM",
        "teleinfo" => "Téléinfo",
        "Freebox_OS" => "Freebox",
        "virtual" => "Virtuel",
        p => p,
    }
}

impl Jeedom {
    fn rows(&self, table: &str) -> &[Row] {
        self.tables.get(table).map_or(&[], Vec::as_slice)
    }

    fn config(&self, plugin: &str, key: &str) -> Option<String> {
        self.rows("config").iter().find(|c| c.text("plugin") == plugin && c.text("key") == key).and_then(|c| self.clear(c.text("value").into())).filter(|v| !v.is_empty())
    }

    /// A value in clear; nothing when it cannot be deciphered.
    fn clear(&self, value: String) -> Option<String> {
        match value.strip_prefix("crypt:") {
            None => Some(value),
            Some(sealed) => unseal(sealed, self.key.as_deref()?),
        }
    }

    fn conf(&self, row: &Row) -> Conf<'_> {
        Conf { jeedom: self, values: row.json("configuration") }
    }

    /// The objects: those that hold something are rooms, those above them floors.
    fn places(&self, home: &mut Home) {
        let all = self.rows("object");
        let used: HashSet<&str> = self.enabled().map(|e| e.text("object_id")).collect();
        let parents: HashSet<&str> = all.iter().map(|o| o.text("father_id")).collect();
        let room = |o: &Row| used.contains(o.text("id")) || !parents.contains(o.text("id"));
        let above = |o: &Row| {
            let mut out: Vec<&Row> = vec![];
            let mut at = o.text("father_id");
            while let Some(f) = all.iter().find(|f| f.text("id") == at && !at.is_empty()).filter(|_| out.len() < MAX_DEPTH) {
                out.push(f);
                at = f.text("father_id");
            }
            out
        };
        // A single object above them all is the home itself.
        let roots = all.iter().filter(|o| o.text("father_id").is_empty()).count();
        let whole = roots == 1 || all.iter().any(|o| above(o).len() >= 2);
        let mut floors: Vec<&str> = vec![];
        for o in all.iter().filter(|o| room(o)) {
            let floor = above(o).into_iter().find(|f| !room(f) && !(whole && f.text("father_id").is_empty()));
            if let Some(f) = floor.filter(|f| !floors.contains(&f.text("id"))) {
                floors.push(f.text("id"));
                home.floors.push(Floor { id: f.text("id").into(), name: f.text("name").into(), level: None });
            }
            home.rooms.push(Room { id: o.text("id").into(), name: o.text("name").into(), floor: floor.and_then(|f| f.some("id")) });
        }
    }

    /// One turned off does nothing in the box either.
    fn enabled(&self) -> impl Iterator<Item = &Row> {
        self.rows("eqLogic").iter().filter(|e| e.flag("isEnable", true))
    }

    /// Fills the devices and the integrations. Gives the devices kept, by id.
    fn devices<'a>(&'a self, home: &mut Home) -> Vec<&'a Row> {
        let mut integrations: Vec<Integration> = vec![];
        let mut add = |i: Integration| {
            if !integrations.iter().any(|x| x.id == i.id) {
                integrations.push(i);
            }
        };
        let mut kept = vec![];
        for e in self.enabled() {
            let (plugin, id, conf) = (e.text("eqType_name"), e.text("id"), self.conf(e));
            // The broker itself, whose settings are those of all its devices.
            if plugin == "jMQTT" && conf.get("type").as_deref() == Some("broker") {
                let of = |k: &str| conf.get(k);
                add(Integration::new(
                    format!("jMQTT:{id}"),
                    "mqtt",
                    e.text("name"),
                    json!({"broker": of("mqttAddress"), "port": of("mqttPort"), "username": of("mqttUser"), "password": of("mqttPass")}),
                ));
                continue;
            }
            if plugin == "z2m" && e.text("logicalId").starts_with("bridge") {
                continue;
            }
            let own = match plugin {
                "camera" => camera(&conf),
                _ => names(plugin).first().filter(|(_, k)| conf.get(k).is_some()).map(|_| settings(plugin, |k| conf.get(k))),
            };
            let integration = match (plugin, own) {
                ("z2m", _) => None,
                (_, Some(data)) => {
                    add(Integration::new(format!("{plugin}:{id}"), kind(plugin), e.text("name"), data));
                    Some(format!("{plugin}:{id}"))
                }
                ("philipsHue", _) => {
                    let n = conf.get("bridge").unwrap_or_else(|| "1".into());
                    let data = json!({"host": self.config(plugin, &format!("bridge_ip{n}")), "api_key": self.config(plugin, &format!("bridge_username{n}"))});
                    add(Integration::new(format!("{plugin}:{n}"), "hue", title(plugin), data));
                    Some(format!("{plugin}:{n}"))
                }
                ("jMQTT", _) => conf.get("eqLogic").map(|b| format!("jMQTT:{b}")),
                _ => {
                    let data = if plugin == "mqtt2" { self.broker() } else { settings(plugin, |k| self.config(plugin, k)) };
                    add(Integration::new(plugin, kind(plugin), title(plugin), data));
                    Some(plugin.to_string())
                }
            };
            home.devices.push(Device {
                id: id.into(),
                name: e.text("name").into(),
                named: true,
                room: e.some("object_id").filter(|r| home.rooms.iter().any(|x| x.id == *r)),
                integration,
                manufacturer: conf.get("manufacturer"),
                model: conf.get("model"),
                identifiers: e.some("logicalId").map(|l| if plugin == "z2m" { mapping::zigbee2mqtt(&l) } else { (plugin.to_string(), l) }).into_iter().collect(),
                connections: conf.get("mac").map(|m| ("mac".to_string(), m)).into_iter().collect(),
                ..Default::default()
            });
            kept.push(e);
        }
        home.integrations = integrations;
        kept
    }

    /// The broker of MQTT Manager; its own, inside the box, has no address here.
    fn broker(&self) -> Value {
        if self.config("mqtt2", "mode").as_deref() != Some("remote") || self.config("mqtt2", "remote::protocol").is_some_and(|p| p != "mqtt") {
            return json!({});
        }
        let login = self.config("mqtt2", "mqtt::password").map(Zeroizing::new);
        let (user, password) = login.as_ref().and_then(|l| l.lines().next()?.split_once(':')).unzip();
        json!({"broker": self.config("mqtt2", "remote::ip"), "port": self.config("mqtt2", "remote::port"), "username": user, "password": password})
    }
}

fn settings(plugin: &str, get: impl Fn(&str) -> Option<String>) -> Value {
    let value = |ha: &str, v: String| if ha == "ssl" { json!(v == "1" || v == "https") } else { json!(v) };
    Value::Object(names(plugin).iter().filter_map(|(ha, own)| Some((ha.to_string(), value(ha, get(own)?)))).collect::<Map<_, _>>())
}

/// The addresses of a camera, its placeholders filled.
fn camera(conf: &Conf<'_>) -> Option<Value> {
    let (user, password) = (conf.get("username"), conf.get("password"));
    let fill = |url: String| {
        let of = |v: &Option<String>| urlencoding(v.as_deref().unwrap_or(""));
        url.replace("#username#", &of(&user))
            .replace("#password#", &of(&password))
            .replace("#ip#", &conf.get("ip").unwrap_or_default())
            .replace("#port#", &conf.get("port").unwrap_or_default())
    };
    let stream = conf.get("cameraStreamAccessUrl").map(fill);
    let image = conf.get("urlStream").zip(conf.get("ip")).map(|(path, ip)| {
        let port = conf.get("port").map(|p| format!(":{p}")).unwrap_or_default();
        fill(format!("{}://{ip}{port}/{}", conf.get("protocole").unwrap_or_else(|| "http".into()), path.trim_start_matches('/')))
    });
    (stream.is_some() || image.is_some()).then(|| json!({"stream_source": stream, "still_image_url": image, "username": user, "password": password}))
}

pub(super) fn urlencoding(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// A value Jeedom encrypted: base64 of the IV, of the HMAC of the rest and the IV, then the rest
/// (AES-256-CBC).
fn unseal(sealed: &str, key: &[u8; 32]) -> Option<String> {
    let data = base64::engine::general_purpose::STANDARD.decode(sealed).ok()?;
    let (iv, rest) = data.split_first_chunk::<16>()?;
    let (tag, cipher) = rest.split_first_chunk::<32>()?;
    let mut mac = <Hmac<Sha256> as hkdf::hmac::KeyInit>::new_from_slice(key).ok()?;
    mac.update(cipher);
    mac.update(iv);
    mac.verify_slice(tag).ok()?;
    if cipher.is_empty() || !cipher.len().is_multiple_of(16) {
        return None;
    }
    let aes = aes::Aes256::new(&(*key).into());
    let mut out = Zeroizing::new(Vec::with_capacity(cipher.len()));
    let mut before = *iv;
    for block in cipher.as_chunks::<16>().0 {
        let mut b = aes::Block::from(*block);
        aes.decrypt_block(&mut b);
        out.extend(b.iter().zip(before).map(|(x, y)| x ^ y));
        before = *block;
    }
    let pad = usize::from(*out.last()?);
    if !(1..=16).contains(&pad) {
        return None;
    }
    let len = out.len() - pad;
    String::from_utf8(out[..len].to_vec()).ok()
}

/// What a command is here.
struct Use {
    entity: String,
    name: String,
    kind: Command,
}

enum Command {
    /// It says something; a yes/no when `binary`.
    Tells {
        says: Option<Says>,
        binary: bool,
    },
    Does(&'static str, Value),
    /// A slider of `service`, whose percentage goes in `key`.
    Slides {
        service: &'static str,
        key: &'static str,
        min: f64,
        max: f64,
    },
    /// A slider whose value goes as it is.
    Sets {
        service: &'static str,
        key: &'static str,
    },
    Colors,
    Messages,
    Unknown,
}

const CLOSED_OPEN: Says = Says::States(&[(0.0, "closed"), (1.0, "open")]);
/// A garage door or a gate: 255 when it is open, less while it moves.
const GATE: Says = Says::States(&[(0.0, "closed"), (255.0, "open")]);

fn unit(name: &str, class: Option<&str>) -> Option<String> {
    Some(
        match (name, class) {
            ("lux" | "Lux" | "lx", _) => "lx",
            // Often left out: there is only one it can be.
            ("", Some("temperature")) => "°C",
            ("", Some("humidity" | "battery")) => "%",
            ("", _) => return None,
            (other, _) => other,
        }
        .into(),
    )
}

/// What a command that tells something is: its domain, whether it is the main thing of its device,
/// its class and what its value says.
fn told(generic: &str, binary: bool) -> (&'static str, bool, Option<&'static str>, Option<Says>) {
    let on_off = binary.then_some(ON_OFF);
    let measure = |class| ("sensor", false, class, (!binary).then_some(Says::Measure { whole: false }));
    let detector = |class| ("binary_sensor", false, Some(class), on_off);
    match generic {
        "LIGHT_STATE" | "LIGHT_STATE_BOOL" | "LIGHT_BRIGHTNESS" => ("light", true, None, Some(if binary { ON_OFF } else { Says::Light })),
        "ENERGY_STATE" | "SIREN_STATE" => ("switch", true, None, on_off),
        "FLAP_STATE" => ("cover", true, None, Some(if binary { CLOSED_OPEN } else { Says::Opening })),
        "BARRIER_STATE" | "GARAGE_STATE" => ("cover", true, None, Some(if binary { CLOSED_OPEN } else { GATE })),
        // Which of its two values is « locked » is not said anywhere.
        "LOCK_STATE" => ("lock", true, None, None),
        "HEATING_STATE" => ("climate", true, None, on_off),
        "OPENING" => ("binary_sensor", false, Some("door"), binary.then_some(CONTACT)),
        "OPENING_WINDOW" => ("binary_sensor", false, Some("window"), binary.then_some(CONTACT)),
        "PRESENCE" => detector("presence"),
        "SMOKE" => detector("smoke"),
        "WATER_LEAK" | "FLOOD" => detector("moisture"),
        "SHOCK" => detector("vibration"),
        "TEMPERATURE" => measure(Some("temperature")),
        "HUMIDITY" => measure(Some("humidity")),
        "BRIGHTNESS" => measure(Some("illuminance")),
        "CO2" => measure(Some("carbon_dioxide")),
        "PRESSURE" => measure(Some("pressure")),
        "POWER" => measure(Some("power")),
        "CONSUMPTION" => measure(Some("energy")),
        "BATTERY" => ("sensor", false, Some("battery"), Some(Says::Measure { whole: true })),
        _ if binary => ("binary_sensor", false, None, on_off),
        _ => measure(None),
    }
}

/// What a command that does something is: its domain, and what it does.
fn done(generic: &str, sub: &str, min: f64, max: f64) -> Option<(&'static str, Command)> {
    let does = |s: &'static str| Some((s.split_once('.')?.0, Command::Does(s, json!({}))));
    let slides = |service: &'static str, key| Some((service.split_once('.')?.0, if max > min { Command::Slides { service, key, min, max } } else { Command::Unknown }));
    match generic {
        "LIGHT_ON" => does("light.turn_on"),
        "LIGHT_OFF" => does("light.turn_off"),
        "LIGHT_SLIDER" => slides("light.turn_on", "brightness_pct"),
        "LIGHT_SET_COLOR" => Some(("light", Command::Colors)),
        "LIGHT_SET_COLOR_TEMP" => Some((
            "light",
            match min {
                m if m >= 1000.0 => Command::Sets { service: "light.turn_on", key: "color_temp_kelvin" },
                m if m >= 100.0 => Command::Sets { service: "light.turn_on", key: "color_temp" },
                _ => Command::Unknown,
            },
        )),
        "ENERGY_ON" | "SIREN_ON" => does("switch.turn_on"),
        "ENERGY_OFF" | "SIREN_OFF" => does("switch.turn_off"),
        "FLAP_UP" | "GB_OPEN" => does("cover.open_cover"),
        "FLAP_DOWN" | "GB_CLOSE" => does("cover.close_cover"),
        "FLAP_STOP" => does("cover.stop_cover"),
        "FLAP_SLIDER" => slides("cover.set_cover_position", "position"),
        "LOCK_OPEN" => does("lock.unlock"),
        "LOCK_CLOSE" => does("lock.lock"),
        "HEATING_ON" => does("climate.turn_on"),
        "HEATING_OFF" => does("climate.turn_off"),
        "THERMOSTAT_SET_SETPOINT" => Some(("climate", Command::Sets { service: "climate.set_temperature", key: "temperature" })),
        "SET_VOLUME" => slides("media_player.volume_set", "volume_level"),
        "MEDIA_ON" => does("media_player.turn_on"),
        "MEDIA_OFF" => does("media_player.turn_off"),
        "MEDIA_RESUME" => does("media_player.media_play"),
        "MEDIA_PAUSE" => does("media_player.media_pause"),
        "MEDIA_STOP" => does("media_player.media_stop"),
        "MEDIA_NEXT" => does("media_player.media_next_track"),
        "MEDIA_PREVIOUS" => does("media_player.media_previous_track"),
        "MEDIA_MUTE" => Some(("media_player", Command::Does("media_player.volume_mute", json!({"is_volume_muted": true})))),
        "MEDIA_UNMUTE" => Some(("media_player", Command::Does("media_player.volume_mute", json!({"is_volume_muted": false})))),
        "FAN_SPEED" => slides("fan.set_percentage", "percentage"),
        "DOCK" => does("vacuum.return_to_base"),
        _ if sub == "message" => Some(("notify", Command::Messages)),
        _ => None,
    }
}

/// « On » or « Off » by its name, for a command nothing else describes.
fn on_off(name: &str) -> Option<bool> {
    match name.trim().to_lowercase().as_str() {
        "on" | "marche" | "allumer" | "activer" => Some(true),
        "off" | "arrêt" | "arret" | "éteindre" | "eteindre" | "désactiver" => Some(false),
        _ => None,
    }
}

impl Jeedom {
    fn commands(&self, home: &mut Home, devices: Vec<&Row>) -> (Vec<Known>, HashMap<String, Use>) {
        let mut of: HashMap<&str, Vec<&Row>> = HashMap::new();
        self.rows("cmd").iter().for_each(|c| of.entry(c.text("eqLogic_id")).or_default().push(c));
        let (mut known, mut uses) = (vec![], HashMap::new());
        for d in devices {
            let own = of.remove(d.text("id")).unwrap_or_default();
            // What an action changes, when it is a yes/no.
            let binary = |id: &str| own.iter().any(|c| c.text("id") == id && c.text("subType") == "binary");
            let generic = |c: &Row| match (c.text("generic_type"), c.text("type"), on_off(c.text("name"))) {
                ("", "action", Some(on)) if binary(c.text("value").trim_matches('#')) => (if on { "ENERGY_ON" } else { "ENERGY_OFF" }).to_string(),
                ("", "info", _) if own.iter().any(|a| a.text("type") == "action" && a.text("value").trim_matches('#') == c.text("id") && on_off(a.text("name")).is_some()) => {
                    "ENERGY_STATE".into()
                }
                (g, ..) => g.to_string(),
            };
            // Several of one kind: each goes with the state it changes.
            let several = |on: &str| own.iter().filter(|c| generic(c) == on).count() > 1;
            let (lamps, plugs, flaps) = (several("LIGHT_ON"), several("ENERGY_ON"), several("FLAP_UP"));
            for c in &own {
                let (id, name, info, sub) = (c.text("id"), c.text("name"), c.text("type") == "info", c.text("subType"));
                let conf = self.conf(c);
                let of = |key: &str, else_: f64| conf.get(key).and_then(|v| v.parse().ok()).unwrap_or(else_);
                let generic = generic(c);
                let (domain, main, class, kind) = if info {
                    let (domain, main, class, says) = told(&generic, sub == "binary");
                    (domain, main, class, Command::Tells { says: says.filter(|_| sub != "string"), binary: sub == "binary" })
                } else {
                    match done(&generic, sub, of("minValue", 0.0), of("maxValue", 100.0)) {
                        Some((domain, kind)) => (domain, true, None, kind),
                        None if sub == "other" => ("button", false, None, Command::Does("button.press", json!({}))),
                        None => ("button", false, None, Command::Unknown),
                    }
                };
                let split = match domain {
                    "light" => lamps,
                    "switch" => plugs,
                    "cover" => flaps,
                    _ => false,
                };
                let whole = main && !split;
                let state = if info { id } else { Some(c.text("value").trim_matches('#')).filter(|v| !v.is_empty()).unwrap_or(id) };
                let entity = if whole { format!("{domain}.{}", d.text("id")) } else { format!("{domain}.{}_{state}", d.text("id")) };
                if !known.iter().any(|k: &Known| k.entity == entity) {
                    let row = own.iter().find(|c| c.text("id") == state).unwrap_or(c);
                    home.entities.push(Entity { id: entity.clone(), device: d.some("id"), name: row.some("name"), room: d.some("object_id") });
                    known.push(Known {
                        entity: entity.clone(),
                        unique_id: row.text("logicalId").into(),
                        device: d.some("id"),
                        room: d.some("object_id"),
                        original_name: row.some("name").filter(|_| !whole),
                        class: class.map(Into::into),
                        unit: unit(c.text("unite"), class),
                        ..Default::default()
                    });
                }
                uses.insert(id.to_string(), Use { entity, name: format!("{} · {name}", d.text("name")), kind });
            }
        }
        (known, uses)
    }
}

fn computed() -> Text {
    crate::text!("utilise une valeur calculée", "uses a computed value", "usa un valor calculado")
}

/// The id of a command (`#12#`).
fn command(text: &str) -> Option<&str> {
    text.trim().strip_prefix('#')?.strip_suffix('#').filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

struct Scenarios<'a> {
    reader: Reader<'a>,
    jeedom: &'a Jeedom,
    uses: HashMap<String, Use>,
}

impl Scenarios<'_> {
    fn read(&self) -> (Vec<super::model::Scene>, Vec<super::model::Automation>) {
        let (mut scenes, mut automations) = (vec![], vec![]);
        for s in self.jeedom.rows("scenario") {
            let (id, name) = (s.text("id"), s.text("name"));
            let acts = self.flow(&ids(&s.json("scenarioElement")), 0);
            let triggers = starts(s);
            if triggers.is_empty() {
                scenes.push(terms::scene(id, name, acts));
                continue;
            }
            let rule = || {
                let when = triggers.iter().map(|t| self.start(t)).collect::<Understood<Vec<_>>>()?.concat();
                terms::rule(when, acts.into_iter().map(|(_, a)| a).collect::<Understood<_>>()?)
            };
            automations.push(terms::automation(id, name, s.flag("isActive", true), rule()));
        }
        (scenes, automations)
    }

    fn used(&self, id: &str) -> Understood<(&Use, &Known)> {
        let u = self.uses.get(id).ok_or_else(|| stray(&format!("#{id}#")))?;
        Ok((u, self.reader.known(&u.entity)?))
    }

    fn compared(&self, id: &str, op: Op, value: f64) -> Understood<(Thing, Vec<super::rules::Sign>)> {
        let (u, k) = self.used(id)?;
        match u.kind {
            Command::Tells { says: Some(says), .. } => terms::compared(&self.reader, k, says, op, value),
            _ => Err(unknown_condition(&u.name)),
        }
    }

    fn start(&self, t: &Start) -> Understood<Vec<When>> {
        match t {
            Start::Cron(c) => cron(c).ok_or_else(|| unknown_trigger(c)),
            Start::Event(e) => {
                let of = |id: &str, op, value| self.compared(id, op, value).map(|(thing, signs)| When::Holds { thing, signs, for_minutes: 0 });
                match parse(e).ok_or_else(|| unknown_trigger(e))? {
                    Test::Is(Operand::Command(id), op, value) => Ok(vec![of(&id, op, value)?]),
                    // At each change: for a yes/no, both of them.
                    Test::Alone(id) => match self.used(&id)?.0.kind {
                        Command::Tells { binary: true, .. } => Ok(vec![of(&id, Op::Eq, 1.0)?, of(&id, Op::Eq, 0.0)?]),
                        _ => Err(crate::text!("part à n'importe quel changement d'état", "starts at any change of state", "se activa con cualquier cambio de estado")),
                    },
                    _ => Err(unknown_trigger(e)),
                }
            }
        }
    }

    /// The steps of these blocks, one after the other.
    fn flow(&self, elements: &[String], depth: usize) -> Vec<(String, Understood<Act>)> {
        let mut out = vec![];
        for id in elements {
            let Some(e) = self.jeedom.rows("scenarioElement").iter().find(|e| e.text("id") == id) else { continue };
            if skipped(e) {
                continue;
            }
            let kind = e.text("type");
            if depth > MAX_DEPTH {
                out.push((kind.into(), Err(unknown_action(kind))));
                continue;
            }
            let sub = |kind: &str| {
                let mut all: Vec<&Row> = self.jeedom.rows("scenarioSubElement").iter().filter(|s| s.text("scenarioElement_id") == id && s.text("type") == kind).collect();
                all.sort_by_key(|s| s.int("order"));
                all.into_iter().filter(|s| !skipped(s)).flat_map(|s| self.expressions(s.text("id"))).collect::<Vec<_>>()
            };
            match kind {
                "action" => out.extend(self.steps(&sub("action"), depth)),
                "if" => out.push((kind.into(), self.branch(&sub("if"), &sub("then"), &sub("else"), depth))),
                "code" => out.push((kind.into(), Err(crate::text!("contient un bloc de code", "holds a block of code", "contiene un bloque de código")))),
                "for" | "while" => out.push((kind.into(), Err(crate::text!("contient une boucle", "holds a loop", "contiene un bucle")))),
                "in" | "at" => out.push((kind.into(), Err(crate::text!("programme des actions pour plus tard", "plans actions for later", "programa acciones para más tarde")))),
                other => out.push((other.into(), Err(unknown_action(other)))),
            }
        }
        out
    }

    fn expressions(&self, sub: &str) -> Vec<&Row> {
        let mut all: Vec<&Row> = self.jeedom.rows("scenarioExpression").iter().filter(|x| x.text("scenarioSubElement_id") == sub).collect();
        all.sort_by_key(|x| x.int("order"));
        all.into_iter().filter(|x| !skipped(x)).collect()
    }

    fn steps(&self, expressions: &[&Row], depth: usize) -> Vec<(String, Understood<Act>)> {
        let mut out = vec![];
        for x in expressions {
            let what = x.text("expression");
            match x.text("type") {
                "element" => out.extend(self.flow(&[what.to_string()], depth + 1)),
                "action" => {
                    let name = command(what).and_then(|id| self.uses.get(id)).map_or(what, |u| &u.name);
                    match self.action(what, &x.json("options")) {
                        Ok(Some(d)) => out.push((name.into(), Ok(Act::Do(d)))),
                        Ok(None) => {}
                        Err(e) => out.push((name.into(), Err(e))),
                    }
                }
                "code" => out.push(("code".into(), Err(crate::text!("contient un bloc de code", "holds a block of code", "contiene un bloque de código")))),
                "comment" => {}
                other => out.push((other.into(), Err(unknown_action(other)))),
            }
        }
        out
    }

    fn branch(&self, test: &[&Row], then: &[&Row], otherwise: &[&Row], depth: usize) -> Understood<Act> {
        let [test] = test else { return Err(unknown_condition("if")) };
        let text = test.text("expression");
        let test = self
            .test(parse(text).ok_or_else(|| crate::text!("condition non comprise : {0}", "condition not understood: {0}", "condición no comprendida: {0}", self.shown(text)))?)?;
        let plain = |list: &[&Row]| {
            let one = |(_, a): (String, Understood<Act>)| match a? {
                Act::Do(d) => Ok(d),
                _ => Err(crate::text!("des tests dans un test", "tests within a test", "comprobaciones dentro de otra")),
            };
            self.steps(list, depth).into_iter().map(one).collect::<Understood<Vec<_>>>()
        };
        Ok(Act::Branch { test, then: plain(then)?, otherwise: plain(otherwise)? })
    }

    /// An expression, its commands by their names.
    fn shown(&self, text: &str) -> String {
        let parts: Vec<&str> = text.split('#').collect();
        let mut out = String::new();
        for (n, part) in parts.iter().enumerate() {
            match self.uses.get(*part).filter(|_| n % 2 == 1) {
                Some(u) => out.extend(["« ", &u.name, " »"]),
                None if n % 2 == 1 => out.extend(["#", part, "#"]),
                None => out.push_str(part),
            }
        }
        out.chars().take(120).collect()
    }

    fn test(&self, t: Test) -> Understood<If> {
        let holds = |(thing, signs)| If::Holds { thing, signs };
        Ok(match t {
            Test::All(l) => If::All(l.into_iter().map(|t| self.test(t)).collect::<Understood<_>>()?),
            Test::Any(l) => If::Any(l.into_iter().map(|t| self.test(t)).collect::<Understood<_>>()?),
            Test::Alone(id) => holds(self.compared(&id, Op::Ne, 0.0)?),
            Test::Is(Operand::Command(id), op, value) => holds(self.compared(&id, op, value)?),
            // 7:05 is 705.
            Test::Is(Operand::Time, op, value) => hours(op, value, |v| (v % 100 < 60).then_some(v / 100 * 60 + v % 100), 1)?,
            Test::Is(Operand::Hour, op, value) => hours(op, value, |v| Some(v * 60), 60)?,
            // Sunday is 0 there, 7 here.
            Test::Is(Operand::Weekday, op, value) => {
                let mut days: Vec<u32> = (0..7).filter(|d| op.met(f64::from(*d), value)).map(|d| if d == 0 { 7 } else { d }).collect();
                days.sort_unstable();
                if days.is_empty() {
                    return Err(unknown_condition("#njour#"));
                }
                If::Fixed(Condition::Days { days })
            }
        })
    }

    /// An action; none for what only writes in the box (its log, a picture).
    fn action(&self, what: &str, options: &Value) -> Understood<Option<Do>> {
        let text = |k: &str| match &options[k] {
            Value::String(s) => s.trim().to_string(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        let number = |k: &str| text(k).parse::<f64>().ok().filter(|n| n.is_finite()).ok_or_else(computed);
        let message = || {
            if [text("title"), text("message")].iter().any(|t| t.contains('#')) {
                return Err(computed());
            }
            Ok(Some(Do::Fixed(tell(&json!({"title": text("title"), "message": text("message")}))?)))
        };
        let Some(id) = command(what) else {
            return match what {
                "sleep" => {
                    let seconds = number("duration")?.round() as i64;
                    Ok((seconds > 0).then_some(Do::Fixed(Step::Wait { seconds })))
                }
                "scenario" if matches!(text("action").as_str(), "start" | "startsync") => {
                    let id = text("scenario_id");
                    let target = self.jeedom.rows("scenario").iter().find(|s| s.text("id") == id).ok_or_else(|| unknown_action(what))?;
                    if !starts(target).is_empty() {
                        return Err(starts_automation(target.text("name")));
                    }
                    Ok(Some(Do::Scene { id, name: target.text("name").into() }))
                }
                "message" | "alert" | "popup" => message(),
                "log" | "icon" => Ok(None),
                other => Err(unknown_action(other)),
            };
        };
        let (u, k) = self.used(id)?;
        let (service, data) = match &u.kind {
            Command::Does(service, data) => (*service, data.clone()),
            Command::Slides { service, key, min, max } => {
                let share = (number("slider")? - min) / (max - min);
                (*service, json!({ *key: if *key == "volume_level" { json!(share.clamp(0.0, 1.0)) } else { json!(percent(share * 100.0)) } }))
            }
            Command::Sets { service, key } => (*service, json!({ *key: number("slider")? })),
            Command::Colors => {
                let color = text("color");
                let rgb = color.strip_prefix('#').filter(|c| c.len() == 6).and_then(|c| u32::from_str_radix(c, 16).ok()).ok_or_else(computed)?;
                ("light.turn_on", json!({ "rgb_color": [rgb >> 16 & 255, rgb >> 8 & 255, rgb & 255] }))
            }
            Command::Messages => return message(),
            Command::Tells { .. } | Command::Unknown => return Err(unknown_action(&u.name)),
        };
        self.reader.drive(k, service, &data).map(Some)
    }
}

/// Hours of the day compared with a number: `minutes` gives the time it is, `step` how long it lasts.
fn hours(op: Op, value: f64, minutes: impl Fn(i64) -> Option<i64>, step: i64) -> Understood<If> {
    let no = || unknown_condition("#time#");
    let at = Some(value).filter(|v| v.fract() == 0.0 && (0.0..=2400.0).contains(v)).and_then(|v| minutes(v as i64)).ok_or_else(no)?;
    let (from, to) = match op {
        Op::AtLeast => (at, 1440),
        Op::Above => (at + step, 1440),
        Op::Below => (0, at),
        Op::AtMost => (0, at + step),
        Op::Eq if step > 1 => (at, at + step),
        Op::Eq | Op::Ne => return Err(no()),
    };
    if from >= to || to > 1440 {
        return Err(no());
    }
    if (from, to) == (0, 1440) {
        return Ok(If::All(vec![]));
    }
    let clock = |m: i64| format!("{:02}:{:02}", m / 60 % 24, m % 60);
    Ok(If::Fixed(Condition::Hours { from: clock(from), to: clock(to) }))
}

fn skipped(r: &Row) -> bool {
    let options = r.json("options");
    options["enable"] == "0" || options["enable"] == 0
}

/// Ids kept as `[12, "13"]`.
fn ids(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string).or_else(|| x.as_i64().map(|n| n.to_string()))).collect()
}

enum Start {
    Event(String),
    Cron(String),
}

/// What starts a scenario by itself.
fn starts(s: &Row) -> Vec<Start> {
    let list = |column: &str| match s.json(column) {
        Value::Array(l) => l.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        Value::String(one) => vec![one],
        // A schedule on its own is kept as it is.
        _ => vec![s.text(column).to_string()],
    };
    let mode = s.text("mode");
    let mut out = vec![];
    if mode != "schedule" {
        out.extend(list("trigger").into_iter().map(Start::Event));
    }
    if mode != "provoke" {
        out.extend(list("schedule").into_iter().map(Start::Cron));
    }
    out.retain(|s| match s {
        Start::Event(t) | Start::Cron(t) => !matches!(t.trim(), "" | "null" | "[]" | "{}"),
    });
    out
}

/// The numbers of a field of a cron line (`1-5`, `7,19`); none for `*` or a step.
fn field(text: &str, max: u32) -> Option<Vec<u32>> {
    let mut out = vec![];
    for part in text.split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let (a, b): (u32, u32) = (a.parse().ok()?, b.parse().ok()?);
        if a > b || b > max {
            return None;
        }
        out.extend(a..=b);
    }
    Some(out)
}

/// A cron line that is a time of day, some days of the week or every day.
fn cron(line: &str) -> Option<Vec<When>> {
    let [m, h, "*", "*", dow] = line.split_whitespace().collect::<Vec<_>>()[..] else { return None };
    let mut days = if dow == "*" { vec![] } else { field(dow, 7)?.into_iter().map(|d| if d == 0 { 7 } else { d }).collect() };
    days.sort_unstable();
    days.dedup();
    times(m, h, &days)
}

/// The times of the minutes and the hours of a cron line.
pub(super) fn times(minutes: &str, hours: &str, days: &[u32]) -> Option<Vec<When>> {
    let (minutes, hours) = (field(minutes, 59)?, field(hours, 23)?);
    // More would be a repetition, not times.
    if minutes.len() * hours.len() > 12 {
        return None;
    }
    Some(hours.iter().flat_map(|h| minutes.iter().map(move |m| format!("{h:02}:{m:02}"))).map(|time| When::Fixed(Trigger::Time { time, days: days.to_vec() })).collect())
}

#[derive(Debug, Clone, PartialEq)]
enum Operand {
    Command(String),
    /// `#time#`: 705 at 7:05.
    Time,
    Hour,
    Weekday,
}

/// A condition of a scenario, as it is written.
#[derive(Debug, Clone, PartialEq)]
enum Test {
    Is(Operand, Op, f64),
    /// A command on its own: it is not zero.
    Alone(String),
    All(Vec<Test>),
    Any(Vec<Test>),
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Open,
    Close,
    And,
    Or,
    Op(Op),
    Tag(String),
    Number(f64),
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut out = vec![];
    let mut rest = text.trim_start();
    while let Some(c) = rest.chars().next() {
        let len = match c {
            '(' | ')' => {
                out.push(if c == '(' { Token::Open } else { Token::Close });
                1
            }
            '#' => {
                let end = rest[1..].find('#')? + 2;
                out.push(Token::Tag(rest[..end].to_string()));
                end
            }
            '=' | '!' | '<' | '>' => {
                let end = rest.find(|c| !"=!<>".contains(c)).unwrap_or(rest.len());
                out.push(Token::Op(Op::read(&rest[..end])?));
                end
            }
            '&' | '|' => {
                out.push(match rest.get(..2)? {
                    "&&" => Token::And,
                    "||" => Token::Or,
                    _ => return None,
                });
                2
            }
            '0'..='9' | '-' | '.' => {
                let end = rest[1..].find(|c: char| !c.is_ascii_digit() && c != '.').map_or(rest.len(), |n| n + 1);
                out.push(Token::Number(rest[..end].parse().ok()?));
                end
            }
            c if c.is_alphabetic() => {
                let end = rest.find(|c: char| !c.is_alphabetic()).unwrap_or(rest.len());
                out.push(match rest[..end].to_uppercase().as_str() {
                    "ET" | "AND" => Token::And,
                    "OU" | "OR" => Token::Or,
                    _ => return None,
                });
                end
            }
            _ => return None,
        };
        rest = rest[len..].trim_start();
    }
    Some(out)
}

fn parse(text: &str) -> Option<Test> {
    let tokens = tokens(text)?;
    let mut at = &tokens[..];
    let test = any(&mut at, 0)?;
    at.is_empty().then_some(test)
}

fn any(at: &mut &[Token], depth: usize) -> Option<Test> {
    joined(at, &Token::Or, Test::Any, |at| joined(at, &Token::And, Test::All, |at| one(at, depth)))
}

fn joined(at: &mut &[Token], with: &Token, join: fn(Vec<Test>) -> Test, part: impl Fn(&mut &[Token]) -> Option<Test>) -> Option<Test> {
    let mut list = vec![part(at)?];
    while at.first() == Some(with) {
        *at = &at[1..];
        list.push(part(at)?);
    }
    Some(if list.len() == 1 { list.remove(0) } else { join(list) })
}

fn one(at: &mut &[Token], depth: usize) -> Option<Test> {
    if at.first()? == &Token::Open {
        *at = &at[1..];
        let inside = if depth < MAX_DEPTH { any(at, depth + 1)? } else { return None };
        return (at.split_off_first()? == &Token::Close).then_some(inside);
    }
    let operand = |tag: &str| {
        Some(match tag {
            "#time#" => Operand::Time,
            "#heure#" => Operand::Hour,
            "#njour#" => Operand::Weekday,
            t => Operand::Command(command(t)?.to_string()),
        })
    };
    let (test, len) = match at {
        [Token::Tag(t), Token::Op(op), Token::Number(n), ..] => (Test::Is(operand(t)?, *op, *n), 3),
        // The other way round.
        [Token::Number(n), Token::Op(op), Token::Tag(t), ..] => {
            let op = match op {
                Op::Above => Op::Below,
                Op::Below => Op::Above,
                Op::AtLeast => Op::AtMost,
                Op::AtMost => Op::AtLeast,
                op => *op,
            };
            (Test::Is(operand(t)?, op, *n), 3)
        }
        [Token::Tag(_), Token::Op(_), ..] => return None,
        [Token::Tag(t), ..] => (Test::Alone(command(t)?.to_string()), 1),
        _ => return None,
    };
    *at = &at[len..];
    Some(test)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conditions_are_read_as_jeedom_does() {
        let is = |id: &str, op, n| Test::Is(Operand::Command(id.into()), op, n);
        assert_eq!(parse("#12# == 1"), Some(is("12", Op::Eq, 1.0)));
        assert_eq!(parse("26.5<#12#"), Some(is("12", Op::Above, 26.5)));
        // AND goes first.
        assert_eq!(
            parse("#1# ET (#time# >= 2200 || #time# < 600) OU #2# != -3"),
            Some(Test::Any(vec![
                Test::All(vec![Test::Alone("1".into()), Test::Any(vec![Test::Is(Operand::Time, Op::AtLeast, 2200.0), Test::Is(Operand::Time, Op::Below, 600.0)])]),
                is("2", Op::Ne, -3.0)
            ]))
        );
        for no in ["", "#1# ==", "#1# == \"x\"", "#1# + 2 > 3", "(#1#", "#1#)", "average(#1#) > 2", "variable(a) == 1", "#1# é", "#trigger_id# == 3", "!#1#", "#time#", "€"] {
            assert_eq!(parse(no), None, "{no}");
        }
        assert_eq!(parse(&"(".repeat(100_000)), None);
    }

    #[test]
    fn times_are_read_from_cron_lines_and_numbers() {
        let at = |time: &str, days: &[u32]| When::Fixed(Trigger::Time { time: time.into(), days: days.to_vec() });
        assert_eq!(cron("30 7 * * 1-5"), Some(vec![at("07:30", &[1, 2, 3, 4, 5])]));
        assert_eq!(cron("0 7,19 * * 0,6"), Some(vec![at("07:00", &[6, 7]), at("19:00", &[6, 7])]));
        for no in ["*/5 * * * *", "0 * * * *", "0 7 1 * *", "0 25 * * *", "0 7 * * * 2026", "x", "0-59 7 * * *"] {
            assert_eq!(cron(no), None, "{no}");
        }
        let of = |op, v| hours(op, v, |v| (v % 100 < 60).then_some(v / 100 * 60 + v % 100), 1).ok();
        let between = |from: &str, to: &str| Some(If::Fixed(Condition::Hours { from: from.into(), to: to.into() }));
        assert_eq!(of(Op::AtLeast, 2200.0), between("22:00", "00:00"));
        assert_eq!(of(Op::Below, 705.0), between("00:00", "07:05"));
        assert_eq!(of(Op::AtMost, 600.0), between("00:00", "06:01"));
        assert_eq!((of(Op::Eq, 600.0), of(Op::Below, 0.0), of(Op::Above, 2359.0), of(Op::Below, 675.0)), (None, None, None, None));
    }
}
