//! Which Breezone module takes over an integration of Home Assistant (its domain), from the
//! survey of the 100 most used integrations.

/// What becomes of an integration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// This module takes it over.
    Module(&'static str),
    /// A radio network: moved or paired again, never copied (see `Radio`).
    Radio(Radio),
    /// An Airzone WebServer, which Breezone drives itself.
    Webserver,
    /// The Airzone account, connected to Breezone itself.
    AirzoneAccount,
    /// Nothing to take over: a tool of the box, not a device.
    Ignored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Radio {
    Zigbee2mqtt,
    Zha,
    ZwaveJs,
    Matter,
}

/// A network of its own, whose devices come through another integration.
pub const ZIGBEE2MQTT: &str = "zigbee2mqtt";

const MODULES: &[(&str, &str)] = &[
    // Weather, energy, services
    ("meteo_france", "meteo_france"),
    ("solcast_solar", "solcast"),
    ("tibber", "tibber"),
    ("dsmr", "dsmr"),
    ("ntfy", "ntfy"),
    ("pushover", "pushover"),
    ("discord", "discord"),
    ("met", "met"),
    ("open_meteo", "weather"),
    ("openweathermap", "openweathermap"),
    ("forecast_solar", "forecast_solar"),
    ("co2signal", "electricity_maps"),
    ("nordpool", "nordpool"),
    ("octopus_energy", "octopus"),
    ("pvpc_hourly_pricing", "pvpc"),
    ("entsoe", "entsoe"),
    ("linky", "linky"),
    ("remote_calendar", "agenda"),
    ("caldav", "agenda"),
    ("google", "agenda"),
    ("workday", "holidays"),
    ("holiday", "holidays"),
    ("waste_collection_schedule", "waste"),
    ("telegram_bot", "telegram"),
    ("ping", "network_presence"),
    ("speedtestdotnet", "internet"),
    // Protocols and hubs
    ("espsomfy_rts", "espsomfy"),
    ("mqtt", "mqtt"),
    ("tuya", "tuya"),
    ("localtuya", "tuya"),
    ("tuya_local", "tuya"),
    ("homekit_controller", "homekit"),
    ("overkiz", "overkiz"),
    ("fritzbox", "fritzbox"),
    ("xiaomi_home", "xiaomi"),
    ("xiaomi_miot", "xiaomi"),
    ("xiaomi_miio", "xiaomi"),
    ("deltadore_tydom", "tydom"),
    ("bond", "bond"),
    // Plugs, lights, DIY
    ("tedee", "tedee"),
    ("hydrawise", "hydrawise"),
    ("airthings", "airthings"),
    ("flipr", "flipr"),
    ("iopool", "iopool"),
    ("intex_spa", "intex_spa"),
    ("esphome", "esphome"),
    ("shelly", "shelly"),
    ("tplink", "tplink"),
    ("tasmota", "tasmota"),
    ("sonoff", "sonoff"),
    ("meross_lan", "meross"),
    ("meross_cloud", "meross_cloud"),
    ("wemo", "wemo"),
    ("broadlink", "broadlink"),
    ("hue", "hue"),
    ("wled", "wled"),
    ("wiz", "wiz"),
    ("lifx", "lifx"),
    ("yeelight", "yeelight"),
    ("nanoleaf", "nanoleaf"),
    ("elgato", "elgato"),
    ("twinkly", "twinkly"),
    ("flux_led", "magichome"),
    ("govee_light_local", "govee"),
    ("switchbot", "switchbot"),
    ("switchbot_cloud", "switchbot"),
    ("ecowitt", "ecowitt"),
    ("homewizard", "homewizard"),
    ("nut", "nut"),
    ("smlight", "smlight"),
    ("synology_dsm", "synology_dsm"),
    ("nuki", "nuki"),
    ("rainbird", "rainbird"),
    // TV and audio
    ("kodi", "kodi"),
    ("jellyfin", "jellyfin"),
    ("onkyo", "onkyo"),
    ("bluesound", "bluesound"),
    ("linkplay", "linkplay"),
    ("wiim", "linkplay"),
    ("devialet", "devialet"),
    ("huesyncbox", "huesyncbox"),
    ("sonos", "sonos"),
    ("cast", "google_cast"),
    ("androidtv_remote", "androidtv"),
    ("braviatv", "androidtv"),
    ("philips_js", "androidtv"),
    ("samsungtv", "samsungtv"),
    ("webostv", "webos"),
    ("apple_tv", "appletv"),
    ("roku", "roku"),
    ("denonavr", "denonavr"),
    ("heos", "heos"),
    ("yamaha_musiccast", "musiccast"),
    ("soundtouch", "soundtouch"),
    ("alexa_devices", "alexa"),
    ("alexa_media", "alexa"),
    ("dlna_dmr", "dlna"),
    // Cameras
    ("doorbird", "doorbird"),
    ("generic", "generic_camera"),
    ("onvif", "onvif"),
    ("mjpeg", "generic_camera"),
    ("tapo_control", "generic_camera"),
    ("reolink", "reolink"),
    ("hikvision", "hikvision"),
    ("ezviz", "ezviz"),
    ("unifiprotect", "unifiprotect"),
    ("frigate", "frigate"),
    ("music_assistant", "music_assistant"),
    ("milight", "milight"),
    ("limitlessled", "milight"),
    ("artnet_led", "artnet"),
    ("openrgb", "openrgb"),
    ("niko_home_control", "niko"),
    ("tradfri", "tradfri"),
    ("hyperion", "hyperion"),
    ("dali2_iot", "lunatone"),
    ("lunatone", "lunatone"),
    ("mystrom", "mystrom"),
    ("blebox", "blebox"),
    ("f1atb", "f1atb"),
    ("msunpv", "msunpv"),
    ("sunology", "sunology"),
    ("beem_energy", "beem"),
    ("alphaess", "alphaess"),
    ("solarlog", "solarlog"),
    ("fenecon", "openems"),
    ("openems", "openems"),
    ("sonnenbatterie_v2", "sonnen"),
    ("sonnenbatterie", "sonnen"),
    ("foxess_modbus", "foxess"),
    ("foxess", "foxess"),
    ("opendtu", "opendtu"),
    ("solax", "solax"),
    ("e3dc", "e3dc"),
    ("e3dc_rscp", "e3dc"),
    ("kostal_plenticore_modbus", "kostal"),
    ("kostal_plenticore", "kostal"),
    ("sigen", "sigenergy"),
    ("sungrow", "sungrow"),
    ("sungrow_modbus", "sungrow"),
    ("victron", "victron"),
    ("bosch_shc", "bosch_shc"),
    ("comfoconnect", "zehnder"),
    ("enocean", "enocean"),
    ("atmofrance", "atmo_france"),
    ("electrolux", "electrolux"),
    ("electrolux_status", "electrolux"),
    ("ariston", "ariston"),
    ("husqvarna_automower", "automower"),
    ("enki", "enki"),
    ("gazpar", "grdf"),
    ("withings", "withings"),
    ("frisquet_connect", "frisquet"),
    ("eufy_security", "eufy"),
    ("hon", "hon"),
    ("stellantis_vehicles", "stellantis"),
    ("wallbox", "wallbox"),
    ("easee", "easee"),
    ("growatt_server", "growatt"),
    ("mypyllant", "vaillant"),
    ("cozytouch", "cozytouch"),
    ("ocpp", "ocpp"),
    ("knx", "knx"),
    ("rfxtrx", "rfxcom"),
    ("velux", "klf200"),
    ("dahua", "dahua"),
    ("dirigera", "ikea"),
    ("dirigera_platform", "ikea"),
    ("powerwall", "powerwall"),
    ("tesla_fleet", "tesla"),
    ("tessie", "tesla"),
    ("teslemetry", "tesla"),
    ("ecoflow_cloud", "ecoflow"),
    ("gardena_smart_system", "gardena"),
    ("ondilo_ico", "ondilo"),
    ("vicare", "viessmann"),
    ("hyundai_kia_connect", "hyundai_kia"),
    ("kia_uvo", "hyundai_kia"),
    ("renault", "renault"),
    ("sfr_box", "sfr_box"),
    ("bbox", "bbox"),
    ("pysmaplus", "sma"),
    ("sma", "sma"),
    ("linkytic", "linky_tic"),
    ("zendure", "zendure"),
    ("zendure_ha", "zendure"),
    ("marstek_local_api", "marstek"),
    ("marstek", "marstek"),
    ("apsystemsapi_local", "apsystems"),
    ("apsystems_ecur", "apsystems"),
    ("apsystems", "apsystems"),
    ("huawei_solar", "huawei_solar"),
    ("solaredge_modbus_multi", "solaredge"),
    ("solaredge_modbus", "solaredge"),
    ("solaredge", "solaredge"),
    ("dreame_vacuum", "dreame"),
    ("roomba", "roomba"),
    ("vesync", "vesync"),
    ("miele", "miele"),
    ("fritz", "fritzbox"),
    ("unifi", "unifi"),
    ("livebox", "livebox"),
    ("freebox", "freebox"),
    ("ring", "ring"),
    ("blink", "blink"),
    // Heating, appliances
    ("duco", "duco"),
    ("nest", "nest"),
    ("netatmo", "netatmo"),
    ("gree", "gree"),
    ("midea_ac", "midea"),
    ("midea_ac_lan", "midea"),
    ("mitsubishi_wf_rac", "mitsubishi_heavy"),
    ("dyson_local", "dyson"),
    ("dyson_cloud", "dyson_cloud"),
    ("philips_airpurifier_coap", "philips_air"),
    ("daikin", "daikin"),
    ("daikin_onecta", "daikin_onecta"),
    ("renson", "renson"),
    ("heatzy", "heatzy"),
    ("tado", "tado"),
    ("melcloud", "melcloud"),
    ("melcloud_home", "melcloud_home"),
    ("melcloudhome", "melcloud_home"),
    ("panasonic_cc", "panasonic"),
    ("sensibo", "sensibo"),
    ("home_connect", "homeconnect"),
    ("lg_thinq", "lg_thinq"),
    ("smartthinq_sensors", "lg_thinq"),
    ("roborock", "roborock"),
    ("ecovacs", "ecovacs"),
    // Solar and charging
    ("goodwe", "goodwe"),
    ("goecharger_api2", "goecharger"),
    ("keba", "keba"),
    ("evcc_intg", "evcc"),
    ("enphase_envoy", "enphase"),
    ("fronius", "fronius"),
    ("solarman", "solarman"),
    ("modbus", "sunspec"),
    ("hoymiles_wifi", "hoymiles"),
    ("anker_solix", "anker_cloud"),
    ("tesla_wall_connector", "tesla_wall_connector"),
];

/// The kind given to what a box makes up itself (a virtual switch, a mode, a thermostat of its own).
pub const OWN: &str = "own";

/// The box's own tools, its hardware, its phones, the router of the network: nothing to take over.
const IGNORED: &[&str] = &[
    "backup",
    "bluetooth",
    "cloud",
    "go2rtc",
    "google_translate",
    "hacs",
    "hassio",
    "homeassistant_green",
    "homeassistant_hardware",
    "homeassistant_sky_connect",
    "homeassistant_yellow",
    "ibeacon",
    "mobile_app",
    "otbr",
    OWN,
    "radio_browser",
    "shopping_list",
    "sun",
    "thread",
    "upnp",
    "usb",
];

pub fn fate(domain: &str) -> Option<Fate> {
    match domain {
        "zha" => return Some(Fate::Radio(Radio::Zha)),
        "zwave_js" => return Some(Fate::Radio(Radio::ZwaveJs)),
        "matter" => return Some(Fate::Radio(Radio::Matter)),
        "airzone" => return Some(Fate::Webserver),
        "airzone_cloud" => return Some(Fate::AirzoneAccount),
        _ => {}
    }
    if IGNORED.contains(&domain) {
        return Some(Fate::Ignored);
    }
    MODULES.iter().find(|(d, _)| *d == domain).map(|(_, m)| Fate::Module(m))
}

/// The kind of something of another box Breezone does not know: under its own name, unless a domain
/// of Home Assistant is called the same (it could be something else).
pub fn unknown(name: &str, source: &str) -> String {
    if fate(name).is_some() {
        format!("{name} ({source})")
    } else {
        name.to_string()
    }
}

/// How a device of Zigbee2MQTT is told from the others, whatever the box: see `is_zigbee2mqtt`.
pub fn zigbee2mqtt(id: &str) -> (String, String) {
    ("mqtt".into(), format!("zigbee2mqtt_{id}"))
}

/// A device that Zigbee2MQTT gives Home Assistant through MQTT (`zigbee2mqtt_0x…`).
pub fn is_zigbee2mqtt(identifiers: &[(String, String)]) -> bool {
    identifiers.iter().any(|(domain, id)| domain == "mqtt" && id.starts_with("zigbee2mqtt_"))
}

/// The module that drives the devices of a radio network once they are here; `None` for Z-Wave, which
/// goes through the MQTT broker with others.
pub fn module_of(radio: Radio) -> Option<&'static str> {
    match radio {
        Radio::Zigbee2mqtt | Radio::Zha => Some("zigbee2mqtt"),
        Radio::Matter => Some("matter"),
        Radio::ZwaveJs => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_module_of_the_table_exists() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../modules");
        for (domain, module) in MODULES {
            assert!(dir.join(module).join("manifest.json").is_file(), "{domain} → {module}: no such module");
        }
    }

    #[test]
    fn a_domain_has_one_fate() {
        for (domain, _) in MODULES {
            assert!(!IGNORED.contains(domain), "{domain}");
            assert_eq!(MODULES.iter().filter(|(d, _)| d == domain).count(), 1, "{domain}");
        }
        assert_eq!(fate("zha"), Some(Fate::Radio(Radio::Zha)));
        assert_eq!(fate("hue"), Some(Fate::Module("hue")));
        assert_eq!(fate("upnp"), Some(Fate::Ignored), "the router");
        assert_eq!(fate("ring"), Some(Fate::Module("ring")));
        assert_eq!(fate("not_a_brand"), None);
    }
}
