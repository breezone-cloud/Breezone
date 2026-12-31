//! A backup of openHAB (`openhab-backup-….zip`): what was set up in its pages, which it keeps as
//! JSON (its things, its items, their links, its rules). What its user wrote in text files, and the
//! scripts, are told, not read.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufReader, Read};

use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};

use super::domoticz::ieee;
use super::gladys::starts_automation;
use super::ha_rules::{percent, stray, tell, unknown_action, unknown_condition, unknown_trigger, Known, Raw, Reader, Understood};
use super::model::{Automation, Device, Entity, Floor, Home, Integration, Room, Scene};
use super::rules::{Do, If, Sign, Thing as Target, When};
use super::terms::{self, Act, Op, Says, LOCKED, ON_OFF};
use super::{access, broken, mapping, zip, ReadError};
use crate::automations::{Condition, SunEvent, Trigger};
use crate::i18n::Text;

/// A file of its database: that of the things is the largest, some megabytes for a big home.
const MAX_FILE: u64 = 32 * 1024 * 1024;
/// Its version and the date.
const MAX_SMALL: u64 = 4096;
/// Text files told by their name.
const MAX_FILES: usize = 100;
/// Groups inside one another.
const MAX_DEPTH: usize = 16;

/// What the database keeps of anything, beside the class it had in the box.
#[derive(Deserialize)]
struct Stored<T> {
    value: T,
}

#[derive(Deserialize)]
struct Thing {
    #[serde(rename = "thingTypeUID", default)]
    kind: Value,
    #[serde(rename = "bridgeUID", default)]
    bridge: Value,
    label: Option<String>,
    /// Where it is, typed by hand.
    location: Option<String>,
    #[serde(default)]
    configuration: Value,
    #[serde(default)]
    properties: Value,
    #[serde(rename = "semanticEquipmentTag")]
    equipment: Option<String>,
    channels: Option<Vec<Channel>>,
}

impl Drop for Thing {
    fn drop(&mut self) {
        access::wipe(&mut self.configuration);
    }
}

#[derive(Deserialize)]
struct Channel {
    #[serde(default)]
    uid: Value,
    #[serde(rename = "channelTypeUID", default)]
    kind: Value,
    #[serde(rename = "defaultTags")]
    tags: Option<Vec<String>>,
    #[serde(default)]
    configuration: Value,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "groupNames")]
    groups: Option<Vec<String>>,
    #[serde(rename = "itemType")]
    kind: Option<String>,
    tags: Option<Vec<String>>,
    label: Option<String>,
}

impl Item {
    fn groups(&self) -> &[String] {
        self.groups.as_deref().unwrap_or(&[])
    }

    fn tags(&self) -> &[String] {
        self.tags.as_deref().unwrap_or(&[])
    }

    fn kind(&self) -> &str {
        self.kind.as_deref().unwrap_or("")
    }

    fn label(&self) -> Option<&str> {
        self.label.as_deref().map(str::trim).filter(|l| !l.is_empty())
    }
}

#[derive(Deserialize)]
struct Link {
    #[serde(rename = "itemName")]
    item: String,
    #[serde(rename = "channelUID")]
    channel: Value,
}

#[derive(Deserialize)]
struct Rule {
    name: Option<String>,
    triggers: Option<Vec<Module>>,
    conditions: Option<Vec<Module>>,
    actions: Option<Vec<Module>>,
}

impl Rule {
    fn triggers(&self) -> &[Module] {
        self.triggers.as_deref().unwrap_or(&[])
    }

    fn conditions(&self) -> &[Module] {
        self.conditions.as_deref().unwrap_or(&[])
    }

    fn actions(&self) -> &[Module] {
        self.actions.as_deref().unwrap_or(&[])
    }
}

#[derive(Deserialize)]
struct Module {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    configuration: Value,
}

impl Module {
    fn text(&self, key: &str) -> Option<String> {
        settings(&self.configuration, key)
    }

    /// What it is, without the family it is of (`core.ItemCommandAction`).
    fn short(&self) -> &str {
        self.kind.rsplit('.').next().unwrap_or(&self.kind)
    }
}

/// A setting, as text; the versions before 5 keep them one level lower.
fn settings(configuration: &Value, key: &str) -> Option<String> {
    match configuration.get(key).or_else(|| configuration["properties"].get(key))? {
        Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The parts of the id of a thing or of a channel, joined; the versions before 5 keep them apart.
fn uid(v: &Value) -> String {
    let parts = || v["segments"].as_array().map(|s| s.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(":"));
    v.as_str().or_else(|| v["uid"].as_str()).map(str::to_string).or_else(parts).unwrap_or_default()
}

type All<T> = BTreeMap<String, T>;

fn load<T: DeserializeOwned>(name: &str, data: &mut dyn Read) -> Result<All<T>, ReadError> {
    let mut data = BufReader::new(data.take(MAX_FILE + 1));
    let all: Result<All<Stored<T>>, _> = serde_json::from_reader(&mut data);
    if data.get_ref().limit() == 0 {
        return Err(ReadError::TooBig(name.into()));
    }
    Ok(all.map_err(broken)?.into_iter().map(|(k, s)| (k, s.value)).collect())
}

#[derive(Default)]
struct Raws {
    things: All<Thing>,
    items: All<Item>,
    links: All<Link>,
    rules: All<Rule>,
    disabled: HashSet<String>,
    /// The unit of an item, when its user chose it.
    units: HashMap<String, String>,
    /// The tags its user made up, by their short name: `Location_Indoor_Room_Playroom`.
    tags: HashMap<String, String>,
}

/// Reads the home out of a backup.
pub fn read(input: impl Read) -> Result<Home, ReadError> {
    let mut raws = Raws::default();
    let mut home = Home { history: true, ..Default::default() };
    let mut found = false;
    zip::walk(input, |name, data| {
        if name == "backup.properties" {
            let mut text = String::new();
            data.take(MAX_SMALL).read_to_string(&mut text).map_err(broken)?;
            let of = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)).map(str::trim).filter(|v| !v.is_empty());
            home.version = of("version=").map(str::to_string);
            home.made_at = of("timestamp=").and_then(|t| chrono::NaiveDateTime::parse_from_str(t, "%y_%m_%d-%H_%M_%S").ok()).map(|t| t.format("%Y-%m-%dT%H:%M:%S").to_string());
        }
        if let Some(path) = name.strip_prefix("conf/").filter(|p| written(p)) {
            if home.files.len() < MAX_FILES {
                home.files.push(path.rsplit('/').next().unwrap_or(path).to_string());
            }
            found = true;
        }
        let Some(file) = name.strip_prefix("userdata/jsondb/") else { return Ok(()) };
        found = true;
        match file {
            "org.openhab.core.thing.Thing.json" => raws.things = load(file, data)?,
            "org.openhab.core.items.Item.json" => raws.items = load(file, data)?,
            "org.openhab.core.thing.link.ItemChannelLink.json" => raws.links = load(file, data)?,
            "automation_rules.json" => raws.rules = load(file, data)?,
            "automation_rules_disabled.json" => raws.disabled = load::<Value>(file, data)?.into_iter().filter(|(_, v)| *v == true).map(|(k, _)| k).collect(),
            "org.openhab.core.items.Metadata.json" => {
                let all: All<Value> = load(file, data)?;
                raws.units = all.iter().filter_map(|(k, v)| Some((k.strip_prefix("unit:")?.to_string(), v["value"].as_str()?.to_string()))).collect();
            }
            "org.openhab.core.semantics.SemanticTag.json" => {
                let all: All<Value> = load(file, data)?;
                raws.tags = all.into_keys().map(|k| (k.rsplit('_').next().unwrap_or(&k).to_string(), k)).collect();
            }
            _ => {}
        }
        Ok(())
    })?;
    if !found {
        return Err(ReadError::NoConfiguration);
    }
    let made = {
        let places = Places::new(&raws);
        places.take(&mut home);
        let uses = take_things(&mut home, &raws, &places);
        let raw = Raw { entities: uses.known, ..Default::default() };
        let r = Rules { reader: Reader::new(&home, &raw), raws: &raws, uses: uses.items };
        r.read()
    };
    (home.scenes, home.automations) = made;
    Ok(home)
}

/// A file its user wrote: things, items, rules or scripts.
fn written(path: &str) -> bool {
    let ends = |all: &[&str]| all.iter().any(|e| path.ends_with(e));
    match path.split_once('/') {
        Some(("things", _)) => ends(&[".things"]),
        Some(("items", _)) => ends(&[".items"]),
        Some(("rules", _)) => ends(&[".rules"]),
        Some(("yaml", _)) => ends(&[".yaml", ".yml"]),
        // The libraries of its scripts are not its own.
        Some(("automation", p)) => ends(&[".js", ".py", ".rb", ".groovy"]) && !["node_modules/", "lib/", ".gem/"].iter().any(|l| p.contains(l)),
        _ => false,
    }
}

// ---- Rooms -------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Floor(Option<i64>),
    /// A building, or a whole side of the home.
    Building,
    Room,
}

struct Places<'a> {
    raws: &'a Raws,
    /// The groups that are a place.
    all: HashMap<&'a str, Place>,
}

impl<'a> Places<'a> {
    fn new(raws: &'a Raws) -> Self {
        let place = |i: &Item| i.tags().iter().find_map(|t| place(t, raws.tags.get(t)));
        let all = raws.items.iter().filter(|(_, i)| i.kind() == "Group").filter_map(|(n, i)| Some((n.as_str(), place(i)?))).collect();
        Places { raws, all }
    }

    /// The groups above an item, the closest first.
    fn above(&self, item: &str) -> Vec<&'a str> {
        let mut out: Vec<&str> = vec![];
        let mut level: Vec<&str> = vec![item];
        for _ in 0..MAX_DEPTH {
            let mut next = vec![];
            for g in level.iter().filter_map(|n| self.raws.items.get(*n)).flat_map(Item::groups) {
                if !out.contains(&g.as_str()) {
                    out.push(g);
                    next.push(g.as_str());
                }
            }
            level = next;
        }
        out
    }

    /// The place an item is in.
    fn of(&self, item: &str) -> Option<&'a str> {
        self.above(item).into_iter().find(|g| self.all.contains_key(g))
    }

    fn take(&self, home: &mut Home) {
        // The device of an item is directly in it: a floor or a building is then a room too.
        let used: HashSet<&str> = self.raws.links.values().filter_map(|l| self.of(&l.item)).collect();
        let label = |name: &str| self.raws.items.get(name).and_then(Item::label).unwrap_or(name).to_string();
        let buildings = self.all.values().filter(|p| **p == Place::Building).count();
        for name in self.raws.items.keys().map(String::as_str) {
            let Some(place) = self.all.get(name) else { continue };
            if *place != Place::Room && !used.contains(name) {
                continue;
            }
            let above = self.above(name);
            let floor = above
                .iter()
                .find(|g| matches!(self.all.get(*g), Some(Place::Floor(_))))
                .or_else(|| above.iter().find(|g| buildings > 1 && self.all.get(*g) == Some(&Place::Building)))
                .filter(|_| *place == Place::Room);
            if let Some(f) = floor.filter(|f| !home.floors.iter().any(|x| x.id == **f)) {
                let level = if let Some(Place::Floor(level)) = self.all.get(f) { *level } else { None };
                home.floors.push(Floor { id: (*f).into(), name: label(f), level });
            }
            home.rooms.push(Room { id: name.into(), name: label(name), floor: floor.map(|f| (*f).into()) });
        }
    }
}

/// The place a tag is, `made` when its user made it up.
fn place(tag: &str, made: Option<&String>) -> Option<Place> {
    if let Some(path) = made {
        return if path.starts_with("Location_Indoor_Floor") {
            Some(Place::Floor(None))
        } else if path.starts_with("Location_Indoor_Building") {
            Some(Place::Building)
        } else {
            path.starts_with("Location").then_some(Place::Room)
        };
    }
    Some(match tag {
        "Floor" => Place::Floor(None),
        "Basement" => Place::Floor(Some(-1)),
        "GroundFloor" => Place::Floor(Some(0)),
        "FirstFloor" => Place::Floor(Some(1)),
        "SecondFloor" => Place::Floor(Some(2)),
        "ThirdFloor" => Place::Floor(Some(3)),
        "Attic" => Place::Floor(Some(9)),
        "Location" | "Indoor" | "Outdoor" | "Building" | "House" | "Apartment" | "SummerHouse" => Place::Building,
        "Garage" | "Shed" | "Corridor" | "Room" | "Bathroom" | "Bedroom" | "BoilerRoom" | "Cellar" | "DiningRoom" | "Entry" | "FamilyRoom" | "GuestRoom" | "Kitchen"
        | "LaundryRoom" | "LivingRoom" | "Office" | "Veranda" | "Carport" | "Driveway" | "Garden" | "Patio" | "Porch" | "Terrace" => Place::Room,
        _ => return None,
    })
}

// ---- Things ------------------------------------------------------------------------------------

/// The domain of Home Assistant a binding goes by.
fn kind(binding: &str, thing: &str) -> String {
    match binding {
        "mqtt" | "hue" | "openweathermap" | "shelly" | "sonos" | "kodi" | "tuya" | "tado" | "netatmo" | "nanoleaf" | "homewizard" | "onkyo" | "yeelight" | "wled" | "wiz"
        | "lifx" | "unifi" | "unifiprotect" | "dsmr" | "fronius" | "solaredge" | "velux" | "ring" | "roborock" | "easee" | "nuki" | "daikin" | "heos" | "samsungtv" | "matter"
        | "knx" | "ntfy" | "linky" | "broadlink" | "miele" | "hydrawise" | "hyperion" | "dirigera" | "tradfri" | "doorbird" | "linkplay" | "atmofrance" | "entsoe" | "tibber"
        | "solax" | "solarlog" | "e3dc" | "keba" | "jellyfin" | "ecovacs" | "vesync" | "sensibo" | "renault" | "milight" | "mystrom" | "sonnen" | "tedee" | "enocean" | "roku"
        | "wemo" | "nest" | "ocpp" | "pushover" | "goodwe" | "modbus" | "twinkly" => match (binding, thing) {
            ("sonnen", _) => "sonnenbatterie",
            _ => binding,
        },
        "tasmotaplug" => "tasmota",
        "avmfritz" => "fritzbox",
        "tr064" => "fritz",
        "chromecast" => "cast",
        "denonmarantz" => "denonavr",
        "tplinksmarthome" => "tplink",
        "tapocontrol" if thing == "camera" => "tapo_control",
        "tapocontrol" => "tplink",
        "freeboxos" | "freebox" => "freebox",
        "networkupstools" => "nut",
        "network" if thing.ends_with("device") => "ping",
        "enphase" => "enphase_envoy",
        "smaenergymeter" => "sma",
        "melcloud" if thing.starts_with("home") => "melcloud_home",
        "melcloud" => "melcloud",
        "bondhome" => "bond",
        "ipcamera" => match thing {
            "hikvision" | "onvif" | "dahua" | "doorbird" => thing,
            "group" => mapping::OWN,
            _ => "generic",
        },
        "yamahamusiccast" => "yamaha_musiccast",
        "lgwebos" => "webostv",
        "zigbee" => "zha",
        "zwave" | "zwavejs" => "zwave_js",
        "rfxcom" => "rfxtrx",
        "telegram" => "telegram_bot",
        "teleinfo" => "linkytic",
        "meross" => "meross_cloud",
        "mielecloud" => "miele",
        "evcc" => "evcc_intg",
        "homeconnect" | "homeconnectdirect" => "home_connect",
        "boschshc" => "bosch_shc",
        "govee" => "govee_light_local",
        "dahuadoor" => "dahua",
        "bosesoundtouch" => "soundtouch",
        "meteofrance" => "meteo_france",
        "solarforecast" if thing.starts_with("sc-") => "solcast_solar",
        "solarforecast" => "forecast_solar",
        "teslapowerwall" => "powerwall",
        "tesla" | "teslascope" => "tesla_fleet",
        "viessmann" => "vicare",
        "myvaillant" => "mypyllant",
        "gardena" => "gardena_smart_system",
        "somfytahoma" => "overkiz",
        "icalendar" => "remote_calendar",
        "growatt" => "growatt_server",
        "goecharger" => "goecharger_api2",
        "huesync" => "huesyncbox",
        "miio" => "xiaomi_miio",
        "dreame" => "dreame_vacuum",
        "lgthinq" => "lg_thinq",
        "mideaac" => "midea_ac",
        "ecoflow" => "ecoflow_cloud",
        "amazonechocontrol" => "alexa_devices",
        "androidtv" => "androidtv_remote",
        "irobot" => "roomba",
        "fineoffsetweatherstation" => "ecowitt",
        "ondilo" => "ondilo_ico",
        "electroluxappliance" => "electrolux",
        "nikohomecontrol" => "niko_home_control",
        // The sun, the clock, the machine, what is made by hand.
        "astro" | "ntp" | "systeminfo" | "exec" | "http" | "logreader" | "network" => mapping::OWN,
        other => return mapping::unknown(other, "openHAB"),
    }
    .into()
}

/// What a binding was set up with, under the names `access` reads.
fn data(kind: &str, thing: &Thing) -> Value {
    let get = |keys: &[&str]| keys.iter().find_map(|k| settings(&thing.configuration, k));
    // Some take a whole address.
    let host = get(&["ipAddress", "ip", "host", "hostname", "hostName", "deviceIp", "ipaddress", "address", "addr", "hostIP", "doorbirdHost", "url"]);
    let host = host.map(|h| if h.contains('/') { access::bare_host(&h) } else { h });
    let (user, password) = (get(&["username", "userName", "user", "httpUser", "userId", "email"]), get(&["password", "httpPassword", "userPassword"]));
    let port = get(&["port"]);
    match kind {
        // One that is encrypted is left to its user.
        "mqtt" if get(&["secure"]).as_deref() == Some("true") => json!({}),
        "mqtt" => json!({"broker": host, "port": port, "username": user, "password": password}),
        "hue" => json!({"host": host, "api_key": get(&["applicationKey", "userName"])}),
        "openweathermap" | "sensibo" | "solcast_solar" => json!({"api_key": get(&["apikey", "apiKey"])}),
        "entsoe" => json!({"api_key": get(&["securityToken"])}),
        "pushover" => json!({"api_key": get(&["apikey"]), "user_key": user}),
        "telegram_bot" => json!({"api_key": get(&["botToken"])}),
        "nanoleaf" => json!({"host": host, "token": get(&["authToken"])}),
        "nuki" => json!({"host": host, "port": port, "token": get(&["apiToken"])}),
        "tedee" => json!({"host": host, "local_access_token": get(&["apiToken"])}),
        "bond" => json!({"host": host, "access_token": get(&["localToken"])}),
        "webostv" => json!({"host": host, "client_secret": get(&["key"])}),
        "huesyncbox" => json!({"host": host, "access_token": get(&["apiAccessToken"])}),
        "xiaomi_miio" | "overkiz" => json!({"host": host, "token": get(&["token"])}),
        "melcloud" | "melcloud_home" => json!({"email": user, "password": password}),
        "powerwall" => json!({"ip_address": host, "password": password}),
        "remote_calendar" => json!({"url": get(&["url"]), "username": user, "password": password}),
        "kodi" => json!({"host": host, "port": get(&["httpPort"]), "username": user, "password": password}),
        "onvif" => json!({"host": host, "port": get(&["onvifPort"]), "username": user, "password": password}),
        "dahua" => json!({"address": host, "username": user, "password": password}),
        "generic" | "tapo_control" => {
            let url = |key: &str| get(&[key]).filter(|u| u.contains("://"));
            json!({"host": host, "stream_source": url("ffmpegInput"), "still_image_url": url("snapshotUrl"), "username": user, "password": password})
        }
        _ => json!({"host": host, "port": port, "username": user, "password": password}),
    }
}

struct Uses {
    known: Vec<Known>,
    items: HashMap<String, Use>,
}

fn take_things(home: &mut Home, raws: &Raws, places: &Places<'_>) -> Uses {
    // The items of each thing, with their channel.
    let mut linked: HashMap<&str, Vec<(&str, &Item, &Channel)>> = HashMap::new();
    let mut seen = HashSet::new();
    for l in raws.links.values() {
        let channel = uid(&l.channel);
        let Some((item, (thing, t))) = raws.items.get_key_value(&l.item).zip(channel.rsplit_once(':').and_then(|(t, _)| raws.things.get_key_value(t))) else { continue };
        let Some(c) = t.channels.iter().flatten().find(|c| uid(&c.uid) == channel) else { continue };
        // One item for the channels of several things: the first.
        if seen.insert(item.0) {
            linked.entry(thing).or_default().push((item.0, item.1, c));
        }
    }
    let mut uses = Uses { known: vec![], items: HashMap::new() };
    for (id, t) in &raws.things {
        let kind_uid = uid(&t.kind);
        let (binding, thing) = kind_uid.split_once(':').unwrap_or((&kind_uid, ""));
        let own = linked.remove(id.as_str()).unwrap_or_default();
        let name = t.label.as_deref().map(str::trim).filter(|l| !l.is_empty()).unwrap_or_else(|| id.rsplit(':').next().unwrap_or(id));
        // What brings it: the bridge at the top, or itself.
        let mut top = id.as_str();
        for _ in 0..MAX_DEPTH {
            // The plugs of an account have each their own address.
            let above = raws.things.get(top).map(|t| uid(&t.bridge)).filter(|_| binding != "tapocontrol");
            let Some((above, _)) = above.and_then(|b| raws.things.get_key_value(&b)) else { break };
            top = above;
        }
        let bridge = raws.things.values().any(|o| uid(&o.bridge) == *id);
        let mut integration = top.to_string();
        if top == id {
            let kind = kind(binding, thing);
            if kind == mapping::OWN && own.is_empty() {
                continue;
            }
            // The account of the plugs is not one of them.
            if binding == "tapocontrol" && bridge {
                continue;
            }
            let data = data(&kind, t);
            // A port or a password leads nowhere on its own.
            let reached = data.as_object().is_some_and(|d| d.iter().any(|(k, v)| !v.is_null() && !["port", "password"].contains(&k.as_str())));
            let made = Integration::new(id, kind, name, data);
            // Those found without an address nor an access come from the binding as a whole.
            if !reached && !bridge && !own.is_empty() {
                integration = format!("binding:{binding}");
            }
            if !home.integrations.iter().any(|i| i.id == integration) {
                home.integrations.push(if integration == *id { made } else { Integration::new(&integration, made.kind.clone(), made.kind, json!({})) });
            }
        }
        if bridge && own.is_empty() || kind(binding, thing) == mapping::OWN {
            // The sun and the clock are not devices.
            continue;
        }
        let in_places: HashSet<Option<&str>> = own.iter().map(|(n, ..)| places.of(n)).collect();
        let mut room = if in_places.len() == 1 { in_places.into_iter().next().flatten().map(str::to_string) } else { None };
        if room.is_none() {
            room = t.location.as_deref().map(str::trim).filter(|l| !l.is_empty()).map(|l| typed(home, l));
        }
        let config = &t.configuration;
        let property = |keys: &[&str]| keys.iter().find_map(|k| settings(&t.properties, k));
        let zigbee = (binding == "mqtt").then(|| zigbee2mqtt(id, t)).flatten();
        let mut identifiers: Vec<(String, String)> = ["macAddress", "serialNumber", "uniqueId", "deviceId", "zigbee_macaddress", "resourceId"]
            .iter()
            .flat_map(|k| [settings(config, k), settings(&t.properties, k)])
            .flatten()
            // Its own id, and the parts of its topics (`stat/tasmota_A1B2C3/POWER`), when they look like
            // that of a device.
            .chain(id.rsplit(':').next().map(str::to_string))
            .chain(topics(t).flat_map(|t| t.split('/').map(str::to_string).collect::<Vec<_>>()))
            .filter(|i| i.len() >= 8 && i.contains(|c: char| c.is_ascii_digit()))
            .map(|i| ("openhab".to_string(), i))
            .collect();
        if let Some(z) = zigbee {
            identifiers = vec![mapping::zigbee2mqtt(&z)];
        }
        home.devices.push(Device {
            id: id.clone(),
            name: equipment(raws, &own, places).unwrap_or(name).into(),
            named: true,
            room,
            integration: Some(integration),
            manufacturer: property(&["vendor"]),
            model: property(&["modelId", "model"]),
            identifiers,
            ..Default::default()
        });
        take_items(home, &mut uses, raws, (id, t), &own);
    }
    uses
}

/// The room of a name typed by hand.
fn typed(home: &mut Home, name: &str) -> String {
    if let Some(r) = home.rooms.iter().find(|r| super::place::same_name(&r.name, name)) {
        return r.id.clone();
    }
    let id = format!("location:{}", name.to_lowercase());
    home.rooms.push(Room { id: id.clone(), name: name.into(), floor: None });
    id
}

/// The name of the equipment that is this thing and nothing else.
fn equipment<'a>(raws: &'a Raws, own: &[(&str, &'a Item, &Channel)], places: &Places<'_>) -> Option<&'a str> {
    let ((_, first, _), rest) = own.split_first()?;
    let is = |g: &String| !places.all.contains_key(g.as_str()) && raws.items.get(g).is_some_and(|i| !i.tags().is_empty());
    let group = first.groups().iter().find(|g| is(g) && rest.iter().all(|(_, i, _)| i.groups().contains(g)))?;
    let alone = raws.items.iter().filter(|(_, i)| i.groups().contains(group)).all(|(n, _)| own.iter().any(|(o, ..)| o == n));
    raws.items.get(group).filter(|_| alone)?.label()
}

/// The topics of a thing of MQTT.
fn topics(t: &Thing) -> impl Iterator<Item = String> + '_ {
    t.channels.iter().flatten().flat_map(|c| ["stateTopic", "commandTopic"].map(|k| settings(&c.configuration, k))).flatten()
}

/// The name or the address of a device of Zigbee2MQTT, in the topics of a thing.
fn zigbee2mqtt(id: &str, t: &Thing) -> Option<String> {
    let named = topics(t).filter_map(|t| t.strip_prefix("zigbee2mqtt/").and_then(|r| r.split('/').next()).map(str::to_string)).next();
    named.filter(|n| !n.is_empty()).or_else(|| ieee(id).map(str::to_string))
}

// ---- Items -------------------------------------------------------------------------------------

/// What an item says and does here.
struct Use {
    entity: String,
    label: String,
    tells: Tells,
    sets: Sets,
    /// That of its numbers.
    unit: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tells {
    Nothing,
    /// On or open is 1.
    Yes(Says),
    Light,
    Cover,
    Player,
    Measure {
        whole: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sets {
    Nothing,
    OnOff,
    Light,
    Fan,
    Volume,
    Mute,
    Cover,
    Lock,
    Player,
    Setpoint,
}

struct Role {
    domain: &'static str,
    /// One entity with the others of its thing, or its own.
    shared: bool,
    class: Option<&'static str>,
    tells: Tells,
    sets: Sets,
}

/// What an item is, from its type and its tags (those of its channel when it has none).
fn role(item: &str, tags: &[&str]) -> Role {
    let any = |list: &[&str]| tags.iter().any(|t| list.contains(t));
    let own = |domain, class, tells, sets| Role { domain, shared: false, class, tells, sets };
    let shared = |domain, tells, sets| Role { domain, shared: true, class: None, tells, sets };
    let lamp = any(&[
        "Light",
        "Brightness",
        "Color",
        "LightSource",
        "Lightbulb",
        "Lamp",
        "Chandelier",
        "Downlight",
        "FloodLight",
        "LightStrip",
        "LightStripe",
        "Pendant",
        "Sconce",
        "SpotLight",
    ]) || any(&["AccentLight", "TrackLight", "WallLight"]);
    let sensor = [
        ("Motion", "motion"),
        ("MotionDetector", "motion"),
        ("Presence", "presence"),
        ("OccupancySensor", "presence"),
        ("Smoke", "smoke"),
        ("SmokeDetector", "smoke"),
        ("Water", "moisture"),
        ("Moisture", "moisture"),
        ("LeakSensor", "moisture"),
        ("Vibration", "vibration"),
        ("VibrationSensor", "vibration"),
    ];
    let sensor = sensor.iter().find(|(t, _)| tags.contains(t)).map(|(_, c)| *c);
    let two = Tells::Yes(ON_OFF);
    match item.split(':').next().unwrap_or("") {
        "Color" => shared("light", Tells::Light, Sets::Light),
        "Dimmer" if any(&["SoundVolume"]) => shared("media_player", Tells::Nothing, Sets::Volume),
        "Dimmer" if any(&["Fan", "CeilingFan", "ExhaustFan", "KitchenHood", "Speed", "Ventilation", "Airflow"]) => shared("fan", Tells::Nothing, Sets::Fan),
        // A percentage from cold to warm tells no temperature.
        "Dimmer" if any(&["ColorTemperature"]) => own("sensor", None, Tells::Nothing, Sets::Nothing),
        "Dimmer" if lamp => shared("light", Tells::Light, Sets::Light),
        "Switch" if any(&["LockState", "Lock"]) => shared("lock", Tells::Yes(LOCKED), Sets::Lock),
        "Switch" if any(&["SoundVolume"]) => shared("media_player", Tells::Nothing, Sets::Mute),
        "Switch" if any(&["Television", "Receiver"]) && any(&["Power", "Switch", "PowerSwitch"]) => shared("media_player", two, Sets::OnOff),
        "Switch" if sensor.is_some() && !any(&["Control", "Switch"]) => own("binary_sensor", sensor, two, Sets::Nothing),
        "Switch" if any(&["LowBattery"]) => own("binary_sensor", None, two, Sets::Nothing),
        "Switch" if lamp => shared("light", two, Sets::OnOff),
        "Switch" => own("switch", None, two, Sets::OnOff),
        "Rollershutter" => shared("cover", Tells::Cover, Sets::Cover),
        "Contact" => own("binary_sensor", sensor.or(Some(if any(&["Window"]) { "window" } else { "door" })), two, Sets::Nothing),
        "Player" => shared("media_player", Tells::Player, Sets::Player),
        "Number" if any(&["Setpoint"]) && any(&["Temperature"]) => shared("climate", Tells::Nothing, Sets::Setpoint),
        "Number" => {
            let class = match item.split_once(':').map_or("", |(_, d)| d) {
                "Temperature" => Some("temperature"),
                "Power" => Some("power"),
                "Energy" => Some("energy"),
                "Pressure" => Some("pressure"),
                "Illuminance" => Some("illuminance"),
                _ if any(&["Humidity"]) => Some("humidity"),
                _ if any(&["CO2"]) => Some("carbon_dioxide"),
                _ if any(&["StateOfCharge", "LowBattery"]) => Some("battery"),
                _ => None,
            };
            own("sensor", class, Tells::Measure { whole: class == Some("battery") }, Sets::Nothing)
        }
        _ => own("sensor", None, Tells::Nothing, Sets::Nothing),
    }
}

/// The unit openHAB keeps a measure in, when nothing else is said.
fn usual(item: &str) -> Option<&'static str> {
    Some(match item.split_once(':')?.1 {
        "Temperature" => "°C",
        "Power" => "W",
        "Energy" => "kWh",
        "Pressure" => "hPa",
        "Illuminance" => "lx",
        _ => return None,
    })
}

/// The group of a channel (`relay1#output`).
fn channel_group(c: &Channel) -> String {
    let id = uid(&c.uid);
    let id = id.rsplit(':').next().unwrap_or("");
    id.split_once('#').map_or("", |(g, _)| g).to_string()
}

fn take_items(home: &mut Home, uses: &mut Uses, raws: &Raws, (id, t): (&str, &Thing), own: &[(&str, &Item, &Channel)]) {
    let places = Places::new(raws);
    let roles: Vec<(Role, String)> = own
        .iter()
        .map(|(_, i, c)| {
            // The tags of its user win over those of its channel.
            let points = if i.tags().is_empty() { c.tags.as_deref().unwrap_or(&[]) } else { i.tags() };
            let groups = i.groups().iter().filter(|g| !places.all.contains_key(g.as_str())).filter_map(|g| raws.items.get(g)).flat_map(Item::tags);
            let mut tags: Vec<&str> = points.iter().chain(groups).chain(&t.equipment).map(String::as_str).collect();
            match uid(&c.kind).as_str() {
                "system:battery-level" => tags.push("StateOfCharge"),
                "system:brightness" | "mqtt:dimmer" => tags.push("Light"),
                "system:lock" => tags.push("LockState"),
                "system:volume" | "system:mute" => tags.push("SoundVolume"),
                _ => {}
            }
            (role(i.kind(), &tags), channel_group(c))
        })
        .collect();
    for (n, (name, item, channel)) in own.iter().enumerate() {
        let (role, group) = &roles[n];
        // Several of the same in one place are several lamps.
        let twins = |other: &(Role, String)| other.0.shared && other.0.domain == role.domain;
        let same = roles.iter().enumerate().filter(|(o, r)| twins(r) && r.1 == *group && own[*o].1.kind() == item.kind() && r.0.sets == role.sets).count();
        let shared = role.shared && same == 1;
        let several = roles.iter().any(|r| twins(r) && r.1 != *group);
        let entity = if shared { format!("{}.{id}#{group}", role.domain) } else { format!("{}.{name}", role.domain) };
        let label = item.label().unwrap_or(name).to_string();
        let room = places.of(name).map(str::to_string);
        let unit = raws.units.get(*name).cloned().or_else(|| settings(&channel.configuration, "unit")).or_else(|| usual(item.kind()).map(Into::into));
        if !uses.known.iter().any(|k| k.entity == entity) {
            home.entities.push(Entity { id: entity.clone(), device: Some(id.into()), name: Some(label.clone()), room: room.clone() });
            uses.known.push(Known {
                entity: entity.clone(),
                unique_id: uid(&channel.uid),
                device: Some(id.into()),
                room,
                original_name: (!shared || several).then(|| label.clone()),
                class: role.class.map(Into::into),
                unit: unit.clone(),
                ..Default::default()
            });
        }
        uses.items.insert((*name).to_string(), Use { entity, label, tells: role.tells, sets: role.sets, unit });
    }
}

// ---- Rules -------------------------------------------------------------------------------------

struct Rules<'a> {
    reader: Reader<'a>,
    raws: &'a Raws,
    uses: HashMap<String, Use>,
}

fn any_change() -> Text {
    crate::text!("part à n'importe quel changement d'état", "starts at any change of state", "se activa con cualquier cambio de estado")
}

fn code() -> Text {
    crate::text!("contient un bloc de code", "holds a block of code", "contiene un bloque de código")
}

fn of_group() -> Text {
    crate::text!("suit l'état d'un groupe", "follows the state of a group", "sigue el estado de un grupo")
}

/// A number and its unit (`20.5 °C`).
fn measure(text: &str) -> Option<(f64, &str)> {
    let end = text.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))).unwrap_or(text.len());
    let value: f64 = text[..end].parse().ok()?;
    Some((value, text[end..].trim()))
}

/// `30,100,40` (hue, saturation, brightness), as the color at its brightest and its brightness.
fn hsb(text: &str) -> Option<([u8; 3], f64)> {
    let parts: Vec<f64> = text.split(',').map(|p| p.trim().parse().ok().filter(|n: &f64| n.is_finite())).collect::<Option<_>>()?;
    let [h, s, b] = parts[..] else { return None };
    let (h, s) = (h.rem_euclid(360.0) / 60.0, s.clamp(0.0, 100.0) / 100.0);
    let one = |n: f64| {
        let k = (n + h) % 6.0;
        ((1.0 - s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    };
    Some(([one(5.0), one(3.0), one(1.0)], b))
}

fn clock(text: &str) -> Option<String> {
    crate::price::clock(text).map(|c| c.format("%H:%M").to_string())
}

const DAYS: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];

/// A day of a cron line, Monday first; its numbers start on Sunday.
fn day(text: &str) -> Option<u32> {
    match text.parse::<u32>() {
        Ok(n) => (1..=7).contains(&n).then(|| (n + 5) % 7 + 1),
        Err(_) => DAYS.iter().position(|d| d.eq_ignore_ascii_case(text)).map(|n| n as u32 + 1),
    }
}

/// The days of the week of a list (`MON-FRI`, `SAT,SUN`); a range may go over Sunday. openHAB
/// starts a range of numbers on other days than those it names: it is not read.
fn days(text: &str) -> Option<Vec<u32>> {
    let mut out = vec![];
    for part in text.split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        if a != b && part.contains(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let (mut at, end) = (day(a)?, day(b)?);
        out.push(at);
        while at != end {
            at = at % 7 + 1;
            out.push(at);
        }
    }
    out.sort_unstable();
    out.dedup();
    Some(out)
}

/// A cron line (its seconds first) that is some times of the day, every day or some days.
fn cron(line: &str) -> Option<Vec<When>> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let (["0", m, h, "*" | "?" | "1/1" | "*/1", "*", dow] | ["0", m, h, "*" | "?" | "1/1" | "*/1", "*", dow, "*"]) = fields[..] else { return None };
    let days = if matches!(dow, "*" | "?") { vec![] } else { days(dow).map(|d| if d.len() == 7 { vec![] } else { d })? };
    super::jeedom::times(m, h, &days)
}

impl Rules<'_> {
    fn read(&self) -> (Vec<Scene>, Vec<Automation>) {
        let (mut scenes, mut automations) = (vec![], vec![]);
        for (id, r) in &self.raws.rules {
            let name = name(id, r);
            if r.triggers().is_empty() {
                let tests = r.conditions().iter().map(|c| (c.short().to_string(), self.test(c).map(Act::Only)));
                scenes.push(terms::scene(id, name, tests.chain(self.steps(r)).collect()));
                continue;
            }
            automations.push(terms::automation(id, name, !self.raws.disabled.contains(id), self.rule(r)));
        }
        (scenes, automations)
    }

    fn rule(&self, r: &Rule) -> Understood<super::rules::Rule> {
        // A script is why, whatever starts it.
        if r.actions().iter().chain(r.conditions()).any(scripted) {
            return Err(code());
        }
        let mut tests = r.conditions();
        // « At each change, if it is above 26 »: it is when it goes above. With another condition it
        // would also start later, when this one is met.
        let passing = match (r.triggers(), tests) {
            ([t], [c]) if t.short() == "ItemStateChangeTrigger" && c.short() == "ItemStateCondition" && t.text("state").is_none() && t.text("previousState").is_none() => {
                t.text("itemName").filter(|i| Some(i) == c.text("itemName").as_ref() && self.uses.get(i).is_some_and(|u| matches!(u.tells, Tells::Measure { .. }))).map(|_| c)
            }
            _ => None,
        };
        let when = match passing {
            Some(c) => {
                tests = &[];
                let (thing, signs) = self.tested(c)?;
                vec![When::Holds { thing, signs, for_minutes: 0 }]
            }
            None => r.triggers().iter().map(|t| self.trigger(t)).collect::<Understood<Vec<_>>>()?.concat(),
        };
        let mut acts = tests.iter().map(|c| self.test(c).map(Act::Only)).collect::<Understood<Vec<_>>>()?;
        acts.extend(self.steps(r).into_iter().map(|(_, a)| a).collect::<Understood<Vec<_>>>()?);
        terms::rule(when, acts)
    }

    fn used(&self, item: &str) -> Understood<(&Use, &Known)> {
        if self.raws.items.get(item).is_some_and(|i| i.kind() == "Group") {
            return Err(of_group());
        }
        let label = self.raws.items.get(item).and_then(Item::label).unwrap_or(item);
        let u = self.uses.get(item).ok_or_else(|| stray(label))?;
        Ok((u, self.reader.known(&u.entity)?))
    }

    /// What « this item is `op` `state` » tells.
    fn compared(&self, item: &str, op: Op, state: &str) -> Understood<(Target, Vec<Sign>)> {
        let (u, k) = self.used(item)?;
        let no = || unknown_condition(&format!("{} {state}", u.label));
        let compared = |says, op, value| terms::compared(&self.reader, k, says, op, value);
        let yes = match state {
            "ON" | "OPEN" => Some(1.0),
            "OFF" | "CLOSED" => Some(0.0),
            _ => None,
        };
        match u.tells {
            Tells::Nothing => Err(no()),
            Tells::Yes(says) => compared(says, op, yes.ok_or_else(no)?),
            Tells::Light => match (yes, op) {
                (Some(on), Op::Eq | Op::Ne) => compared(Says::Light, if (on == 1.0) == (op == Op::Eq) { Op::Above } else { Op::Eq }, 0.0),
                _ => compared(Says::Light, op, state.parse().map_err(|_| no())?),
            },
            // 0 is open there, closed here.
            Tells::Cover => match (state, op) {
                ("UP", Op::Eq) => compared(Says::Opening, Op::AtLeast, 100.0),
                ("DOWN", _) => compared(Says::Opening, op, 0.0),
                _ => {
                    let op = match op {
                        Op::Above => Op::Below,
                        Op::AtLeast => Op::AtMost,
                        Op::Below => Op::Above,
                        Op::AtMost => Op::AtLeast,
                        same => same,
                    };
                    compared(Says::Opening, op, 100.0 - state.parse::<f64>().map_err(|_| no())?)
                }
            },
            Tells::Player => match (state, op) {
                ("PLAY", Op::Eq) | ("PAUSE", Op::Ne) => self.reader.state(k, "playing"),
                ("PAUSE", Op::Eq) | ("PLAY", Op::Ne) => self.reader.state(k, "paused"),
                _ => Err(no()),
            },
            Tells::Measure { whole } => {
                let (value, unit) = measure(state).ok_or_else(no)?;
                if !unit.is_empty() && u.unit.as_deref() != Some(unit) {
                    return Err(no());
                }
                compared(Says::Measure { whole }, op, value)
            }
        }
    }

    fn tested(&self, c: &Module) -> Understood<(Target, Vec<Sign>)> {
        let of = |key: &str| c.text(key).ok_or_else(|| unknown_condition(key));
        let op = c.text("operator").unwrap_or_else(|| "=".into());
        self.compared(&of("itemName")?, Op::read(&op).ok_or_else(|| unknown_condition(&op))?, &of("state")?)
    }

    fn trigger(&self, t: &Module) -> Understood<Vec<When>> {
        let no = || unknown_trigger(t.short());
        let holds = |(thing, signs)| When::Holds { thing, signs, for_minutes: 0 };
        match t.short() {
            "TimeOfDayTrigger" => {
                let time = t.text("time").and_then(|t| clock(&t)).ok_or_else(no)?;
                Ok(vec![When::Fixed(Trigger::Time { time, days: vec![] })])
            }
            "GenericCronTrigger" => {
                let line = t.text("cronExpression").ok_or_else(no)?;
                cron(&line).ok_or_else(|| unknown_trigger(&line))
            }
            kind @ ("ItemStateChangeTrigger" | "ItemStateUpdateTrigger") => {
                let item = t.text("itemName").ok_or_else(no)?;
                match (t.text("state"), t.text("previousState")) {
                    (Some(state), before) => {
                        // Coming from the other of two states says nothing more.
                        let two = ["ON", "OFF", "OPEN", "CLOSED"];
                        if before.is_some_and(|b| b == state || !two.contains(&b.as_str()) || !two.contains(&state.as_str())) {
                            return Err(unknown_trigger("previousState"));
                        }
                        Ok(vec![holds(self.compared(&item, Op::Eq, &state)?)])
                    }
                    (None, None) if kind == "ItemStateChangeTrigger" && matches!(self.used(&item)?.0.tells, Tells::Yes(_)) => {
                        Ok(vec![holds(self.compared(&item, Op::Eq, "ON")?), holds(self.compared(&item, Op::Eq, "OFF")?)])
                    }
                    _ => Err(any_change()),
                }
            }
            "GroupStateChangeTrigger" | "GroupStateUpdateTrigger" | "GroupCommandTrigger" => Err(of_group()),
            "ItemCommandTrigger" => Err(crate::text!("part à la réception d'une commande", "starts when a command is received", "se activa al recibir una orden")),
            "ChannelEventTrigger" => self.sun(t).map(|w| vec![w]),
            "DateTimeTrigger" => {
                Err(crate::text!("part à une heure calculée par l'autre box", "starts at a time the other box works out", "se activa a una hora calculada por el otro sistema"))
            }
            _ => Err(no()),
        }
    }

    /// The sunrise and the sunset, which are events of a channel.
    fn sun(&self, t: &Module) -> Understood<When> {
        let channel = t.text("channelUID").unwrap_or_default();
        let no = || unknown_trigger(channel.rsplit(':').next().unwrap_or(&channel));
        let (thing, event) = channel.rsplit_once(':').ok_or_else(no)?;
        let event = match event {
            _ if !thing.starts_with("astro:sun:") => return Err(no()),
            "rise#event" => SunEvent::Sunrise,
            "set#event" => SunEvent::Sunset,
            _ => return Err(no()),
        };
        let config = self.raws.things.get(thing).and_then(|t| t.channels.iter().flatten().find(|c| uid(&c.uid) == channel)).map(|c| &c.configuration);
        // Never before, or never after, a given time.
        if config.is_some_and(|c| settings(c, "earliest").is_some() || settings(c, "latest").is_some()) {
            return Err(no());
        }
        let offset_minutes = config.and_then(|c| settings(c, "offset")).map_or(Ok(0.0), |o| o.parse::<f64>()).map_err(|_| no())? as i64;
        Ok(When::Fixed(Trigger::Sun { event, offset_minutes, days: vec![] }))
    }

    fn test(&self, c: &Module) -> Understood<If> {
        let no = || unknown_condition(c.short());
        // The holidays of a country, some days away.
        let today = || c.text("offset").is_none_or(|o| o == "0");
        match c.short() {
            _ if scripted(c) => Err(code()),
            "ItemStateCondition" => self.tested(c).map(|(thing, signs)| If::Holds { thing, signs }),
            "TimeOfDayCondition" => {
                let of = |key: &str| c.text(key).and_then(|t| clock(&t)).ok_or_else(no);
                Ok(If::Fixed(Condition::Hours { from: of("startTime")?, to: of("endTime")? }))
            }
            "DayOfWeekCondition" => {
                let list = c.configuration.get("days").or_else(|| c.configuration["properties"].get("days"));
                let list: Vec<&str> = list.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
                let days = days(&list.join(",")).filter(|d| !d.is_empty()).ok_or_else(no)?;
                Ok(If::Fixed(Condition::Days { days }))
            }
            "WeekdayCondition" if today() => Ok(If::Fixed(Condition::Days { days: (1..=5).collect() })),
            "WeekendCondition" if today() => Ok(If::Fixed(Condition::Days { days: vec![6, 7] })),
            _ => Err(no()),
        }
    }

    fn steps(&self, r: &Rule) -> Vec<(String, Understood<Act>)> {
        let mut out = vec![];
        for a in r.actions() {
            let short = a.short().to_string();
            match a.short() {
                _ if scripted(a) => out.push((short, Err(code()))),
                "ItemCommandAction" => {
                    let (item, command) = (a.text("itemName").unwrap_or_default(), a.text("command").unwrap_or_default());
                    let shown = |item: &str| format!("{} · {command}", self.raws.items.get(item).and_then(Item::label).unwrap_or(item));
                    if self.raws.items.get(&item).is_none_or(|i| i.kind() != "Group") {
                        out.push((shown(&item), self.set(&item, &command).map(Act::Do)));
                        continue;
                    }
                    // A group passes it on to those of its items that take it.
                    let members: Vec<&str> = self.members(&item).into_iter().filter(|m| self.uses.get(*m).is_some_and(|u| takes(u.sets, &command))).collect();
                    if members.is_empty() {
                        out.push((shown(&item), Err(stray(self.raws.items.get(&item).and_then(Item::label).unwrap_or(&item)))));
                    }
                    out.extend(members.into_iter().map(|m| (shown(m), self.set(m, &command).map(Act::Do))));
                }
                "RunRuleAction" => {
                    let list = a.configuration.get("ruleUIDs").or_else(|| a.configuration["properties"].get("ruleUIDs"));
                    for id in list.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                        out.push(match self.raws.rules.get(id) {
                            None => (short.clone(), Err(unknown_action(id))),
                            Some(r) if !r.triggers().is_empty() => (name(id, r).into(), Err(starts_automation(name(id, r)))),
                            Some(r) => (name(id, r).into(), Ok(Act::Do(Do::Scene { id: id.into(), name: name(id, r).into() }))),
                        });
                    }
                }
                _ if a.kind.starts_with("notification.Send") => {
                    let step = tell(&json!({"title": a.text("title"), "message": a.text("message")}));
                    out.push((short, step.map(|s| Act::Do(Do::Fixed(s)))));
                }
                _ => out.push((short.clone(), Err(unknown_action(&short)))),
            }
        }
        out
    }

    /// The items of a group, and of the groups in it.
    fn members<'b>(&'b self, group: &'b str) -> Vec<&'b str> {
        let (mut groups, mut out) = (vec![group], vec![]);
        let mut at = 0;
        while let Some(g) = groups.get(at).copied() {
            at += 1;
            for (n, i) in self.raws.items.iter().filter(|(_, i)| i.groups().iter().any(|x| x == g)) {
                let list = if i.kind() == "Group" { &mut groups } else { &mut out };
                if !list.contains(&n.as_str()) {
                    list.push(n);
                }
            }
        }
        out
    }

    fn set(&self, item: &str, command: &str) -> Understood<Do> {
        let (u, k) = self.used(item)?;
        let no = || unknown_action(&format!("{} · {command}", u.label));
        let own = k.entity.split('.').next().unwrap_or("");
        let on = match command {
            "ON" => Some(true),
            "OFF" => Some(false),
            _ => None,
        };
        let turn = |on: bool| (format!("{own}.turn_{}", if on { "on" } else { "off" }), json!({}));
        let share = || command.parse::<f64>().ok().filter(|n| n.is_finite()).map(percent).ok_or_else(no);
        let (service, data) = match (u.sets, on) {
            (Sets::OnOff | Sets::Light | Sets::Fan, Some(on)) => turn(on),
            (Sets::Light, None) => match hsb(command) {
                Some((_, b)) if b <= 0.0 => turn(false),
                Some((rgb, b)) => ("light.turn_on".into(), json!({"rgb_color": rgb, "brightness_pct": b})),
                None => ("light.turn_on".into(), json!({ "brightness_pct": share()? })),
            },
            (Sets::Fan, None) => ("fan.set_percentage".into(), json!({ "percentage": share()? })),
            (Sets::Volume, None) => ("media_player.volume_set".into(), json!({ "volume_level": share()? as f64 / 100.0 })),
            (Sets::Mute, Some(on)) => ("media_player.volume_mute".into(), json!({ "is_volume_muted": on })),
            (Sets::Lock, Some(on)) => (if on { "lock.lock" } else { "lock.unlock" }.into(), json!({})),
            (Sets::Cover, _) => match command {
                "UP" => ("cover.open_cover".into(), json!({})),
                "DOWN" => ("cover.close_cover".into(), json!({})),
                "STOP" => ("cover.stop_cover".into(), json!({})),
                _ => ("cover.set_cover_position".into(), json!({ "position": 100 - share()? })),
            },
            (Sets::Player, _) => {
                let service = match command {
                    "PLAY" => "media_player.media_play",
                    "PAUSE" => "media_player.media_pause",
                    "NEXT" => "media_player.media_next_track",
                    "PREVIOUS" => "media_player.media_previous_track",
                    _ => return Err(no()),
                };
                (service.into(), json!({}))
            }
            (Sets::Setpoint, _) => {
                let (value, unit) = measure(command).ok_or_else(no)?;
                if !matches!((unit, u.unit.as_deref()), ("°C", _) | ("", None | Some("°C"))) {
                    return Err(no());
                }
                ("climate.set_temperature".into(), json!({ "temperature": value }))
            }
            _ => return Err(no()),
        };
        self.reader.drive(k, &service, &data)
    }
}

fn name<'a>(id: &'a str, r: &'a Rule) -> &'a str {
    r.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(id)
}

fn scripted(m: &Module) -> bool {
    m.kind.starts_with("script.") || m.kind.starts_with("jsr223.")
}

/// Whether an item of a group takes a command sent to it.
fn takes(sets: Sets, command: &str) -> bool {
    match command {
        "ON" | "OFF" => matches!(sets, Sets::OnOff | Sets::Light | Sets::Fan | Sets::Mute | Sets::Lock),
        "UP" | "DOWN" | "STOP" => sets == Sets::Cover,
        "PLAY" | "PAUSE" | "NEXT" | "PREVIOUS" => sets == Sets::Player,
        c if c.contains(',') => sets == Sets::Light,
        _ => matches!(sets, Sets::Light | Sets::Fan | Sets::Volume | Sets::Cover | Sets::Setpoint),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_read_as_openhab_does() {
        let at = |time: &str, days: &[u32]| When::Fixed(Trigger::Time { time: time.into(), days: days.to_vec() });
        assert_eq!(cron("0 30 7 ? * MON-FRI *"), Some(vec![at("07:30", &[1, 2, 3, 4, 5])]));
        assert_eq!(cron("0 0 22 ? * 1,7"), Some(vec![at("22:00", &[6, 7])]), "Sunday is 1, Saturday 7");
        assert_eq!(cron("0 0 22 ? * SAT-MON"), Some(vec![at("22:00", &[1, 6, 7])]));
        assert_eq!(cron("0 0 7,19 1/1 * ? *"), Some(vec![at("07:00", &[]), at("19:00", &[])]));
        for no in ["30 0 7 * * ?", "0 0/30 * * * ?", "0 0 7 1 * ?", "0 0 7 ? * 0", "0 0 7 ? * 2-6", "0 0 7 ? * MON 2027", "0 7 * * *", ""] {
            assert_eq!(cron(no), None, "{no}");
        }
    }

    #[test]
    fn colors_and_measures_are_read() {
        assert_eq!(hsb("0,100,40"), Some(([255, 0, 0], 40.0)));
        assert_eq!(hsb("120,100,100"), Some(([0, 255, 0], 100.0)));
        assert_eq!(hsb("240, 50, 10"), Some(([128, 128, 255], 10.0)));
        assert_eq!(hsb("0,0,100"), Some(([255, 255, 255], 100.0)));
        assert_eq!(hsb("40"), None);
        assert_eq!(measure("20.5 °C"), Some((20.5, "°C")));
        assert_eq!(measure("26"), Some((26.0, "")));
        assert_eq!(measure("NULL"), None);
    }
}
