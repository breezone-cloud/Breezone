//! What an integration of the other box was set up with (its address, its key, its account), as the
//! form of the Breezone module that takes it over expects it. What cannot be carried over (a sign-in
//! kept by the maker, a pairing of the box itself, an address the box finds each time) gives
//! nothing: it is to be connected again.
//!
//! The backup is not trusted: values are only ever passed to the form of a module, checked there as
//! if they had been typed.

use serde_json::{json, Map, Value};

use super::mapping::{self, Fate};
use super::model::{Device, Home, Integration, Secret};

/// What to open a module with.
pub struct Access {
    /// The fields of its form, passwords included. Wiped once used.
    pub fields: Fields,
    /// For the modules added by pairing: what the pairing gave, as the module keeps it.
    pub paired: Option<Secret>,
    /// The device it is for, when the integration has one address per device.
    pub device: Option<String>,
}

#[derive(Default)]
pub struct Fields(pub Map<String, Value>);

impl Drop for Fields {
    fn drop(&mut self) {
        for v in self.0.values_mut() {
            if let Value::String(s) = v {
                zeroize::Zeroize::zeroize(s);
            }
        }
    }
}

/// What is asked of the user for an integration whose access is not carried over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Need {
    /// Its account is to be connected again.
    Account,
    /// The hardware is to be paired again (a code on the TV, a button).
    Pair,
    /// Its address is to be found or typed.
    Address,
}

/// The modules added by pairing.
const PAIRED: &[&str] = &["androidtv", "appletv", "bond", "firetv", "freebox", "homekit", "hue", "huesyncbox", "ikea", "nanoleaf", "nuki", "samsungtv", "webos"];
/// Those that go through an account or a service's key.
const ACCOUNTS: &[&str] = &[
    "agenda",
    "airthings",
    "alexa",
    "alphaess",
    "anker_cloud",
    "ariston",
    "atmo_france",
    "automower",
    "beem",
    "blink",
    "cozytouch",
    "daikin_onecta",
    "discord",
    "dreame",
    "dyson_cloud",
    "easee",
    "ecoflow",
    "ecovacs",
    "electricity_maps",
    "electrolux",
    "enki",
    "entsoe",
    "eufy",
    "ezviz",
    "flipr",
    "forecast_solar",
    "foxess",
    "frisquet",
    "gardena",
    "grdf",
    "growatt",
    "heatzy",
    "holidays",
    "homeconnect",
    "hon",
    "hydrawise",
    "hyundai_kia",
    "iopool",
    "lg_thinq",
    "linky",
    "melcloud",
    "melcloud_home",
    "meross_cloud",
    "meteo_france",
    "miele",
    "nest",
    "netatmo",
    "ntfy",
    "ondilo",
    "openweathermap",
    "panasonic",
    "pushover",
    "renault",
    "ring",
    "roborock",
    "roomba",
    "sensibo",
    "solcast",
    "sonoff",
    "stellantis",
    "switchbot",
    "tado",
    "telegram",
    "tesla",
    "tibber",
    "tuya",
    "vaillant",
    "vesync",
    "viessmann",
    "wallbox",
    "waste",
    "withings",
];

pub fn need(module: &str) -> Need {
    if PAIRED.contains(&module) {
        Need::Pair
    } else if ACCOUNTS.contains(&module) {
        Need::Account
    } else {
        Need::Address
    }
}

/// An address Breezone reaches too: not one inside the other box (`core-mosquitto`, `localhost`).
fn reachable(host: &str) -> bool {
    let name = bare_host(host);
    let inside = name == "localhost" || name == "::1" || name == "supervisor" || name.starts_with("core-") || name.ends_with(".local.hass.io");
    !(name.is_empty() || inside || (name.starts_with("127.") && !loopback()))
}

/// The tests, and a development server, have their hardware on this machine.
fn loopback() -> bool {
    #[cfg(feature = "wasm")]
    return crate::modules::wasm::loopback_allowed();
    #[cfg(not(feature = "wasm"))]
    false
}

/// The name or IP of an address, without its scheme, port and path, in lower case.
pub fn bare_host(address: &str) -> String {
    let rest = address.trim().split_once("://").map_or(address.trim(), |(_, r)| r);
    let authority = rest.split(['/', '?']).next().unwrap_or(rest);
    let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    if let Some(v6) = authority.strip_prefix('[') {
        return v6.split(']').next().unwrap_or(v6).to_lowercase();
    }
    match authority.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') && p.chars().all(|c| c.is_ascii_digit()) => h.to_lowercase(),
        _ => authority.to_lowercase(),
    }
}

/// The options win over what was first given (as most integrations read them).
struct Kept(Value);

impl Kept {
    fn get(&self, key: &str) -> Option<&Value> {
        ["options", "data"].iter().filter_map(|part| self.0[*part].get(key)).find(|v| !v.is_null())
    }

    fn text(&self, key: &str) -> Option<String> {
        match self.get(key)? {
            Value::String(s) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        }
    }

    fn port(&self) -> Option<u64> {
        self.get("port").and_then(|p| p.as_u64().or_else(|| p.as_str()?.parse().ok())).filter(|p| (1..=65535).contains(p))
    }

    fn on(&self, key: &str) -> bool {
        self.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    fn host(&self) -> Option<String> {
        ["host", "ip_address", "ip"].iter().find_map(|k| self.text(k)).filter(|h| reachable(h))
    }

    /// The host, with its port when it is not the usual one.
    fn host_port(&self, usual: u64) -> Option<String> {
        let host = self.host()?;
        Some(match self.port().filter(|p| *p != usual) {
            Some(p) => format!("{host}:{p}"),
            None => host,
        })
    }

    /// `https://host:5001`, from a port and whether it is encrypted (`tls`), the port left out when
    /// it is the scheme's own.
    fn url(&self, tls: &str) -> Option<String> {
        let host = self.host()?;
        let Some(port) = self.port() else { return Some(host) };
        let (scheme, own) = if self.on(tls) { ("https", 443) } else { ("http", 80) };
        Some(if port == own { format!("{scheme}://{host}") } else { format!("{scheme}://{host}:{port}") })
    }

    fn subentries(&self, kind: &str) -> Vec<&Value> {
        self.0["subentries"].as_array().map(|l| l.iter().filter(|s| s["subentry_type"] == kind).map(|s| &s["data"]).collect()).unwrap_or_default()
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

pub(super) fn wipe(v: &mut Value) {
    match v {
        Value::String(s) => zeroize::Zeroize::zeroize(s),
        Value::Array(l) => l.iter_mut().for_each(wipe),
        Value::Object(o) => o.values_mut().for_each(wipe),
        _ => {}
    }
}

/// Where the Airzone WebServer of an integration is: its host and its port.
pub fn webserver(i: &Integration) -> Option<(String, i64)> {
    let k = Kept(serde_json::from_str(i.settings.expose()).unwrap_or(Value::Null));
    Some((k.host()?, k.port().map_or(3000, |p| p as i64)))
}

/// Fields of a form, those absent left out.
fn form(fields: &[(&str, Option<String>)]) -> Fields {
    Fields(fields.iter().filter_map(|(k, v)| Some(((*k).to_string(), Value::String(v.clone()?)))).collect())
}

fn plain(fields: Fields) -> Option<Access> {
    Some(Access { fields, paired: None, device: None })
}

fn paired(host: String, secret: String) -> Option<Access> {
    Some(Access { fields: form(&[("host", Some(host))]), paired: Some(Secret::new(secret)), device: None })
}

/// The access of an integration kept in a single place.
fn single(kind: &str, k: &Kept) -> Option<Access> {
    let host = || k.host();
    let t = |key: &str| k.text(key);
    let login = |host: Option<String>| plain(form(&[("host", Some(host?)), ("username", t("username")), ("password", t("password"))]));
    match kind {
        // An address is enough.
        "broadlink"
        | "daikin"
        | "denonavr"
        | "devialet"
        | "duco"
        | "elgato"
        | "espsomfy_rts"
        | "flux_led"
        | "fronius"
        | "goecharger_api2"
        | "goodwe"
        | "heos"
        | "homewizard"
        | "hoymiles_wifi"
        | "intex_spa"
        | "lifx"
        | "linkplay"
        | "onkyo"
        | "renson"
        | "roku"
        | "soundtouch"
        | "tesla_wall_connector"
        | "tplink"
        | "twinkly"
        | "wiim"
        | "wiz"
        | "wled"
        | "yamaha_musiccast"
        | "yeelight" => plain(form(&[("host", Some(host()?))])),
        "shelly" => plain(form(&[("host", Some(k.host_port(80)?))])),
        // Home Assistant keeps none for these two: see `of`.
        "sonos" => plain(form(&[("host", Some(host()?))])),
        "tasmota" => plain(form(&[("host", Some(host()?)), ("password", t("password"))])),
        "bluesound" => plain(form(&[("host", Some(k.host_port(11000)?))])),
        "dlna_dmr" => plain(form(&[("host", Some(t("url").filter(|u| reachable(u))?))])),
        // An address and an account of the hardware.
        "doorbird" | "fritz" | "fritzbox" | "livebox" | "smlight" | "rainbird" => login(host()),
        "kodi" => login(k.host_port(8080)),
        "nut" => login(k.host_port(3493)),
        "onvif" => login(k.host_port(80)),
        "synology_dsm" | "hikvision" => login(k.url("ssl")),
        "reolink" => login(if k.port().is_some_and(|p| p != 80 && p != 443) { k.url("use_https") } else { host() }),
        "unifi" => {
            let form =
                form(&[("host", Some(k.host_port(443)?)), ("username", Some(t("username")?)), ("password", Some(t("password")?)), ("site", t("site").filter(|s| s != "default"))]);
            plain(form)
        }
        "unifiprotect" => plain(form(&[("host", Some(k.host_port(443)?)), ("api_key", Some(t("api_key")?))])),
        // As an app of the other box, its address is known there only.
        "frigate" => login(t("url").filter(|u| reachable(u) && !bare_host(u).contains("-frigate")).map(|u| u.trim_end_matches('/').to_string())),
        "esphome" => plain(form(&[("host", Some(k.host_port(6053)?)), ("key", t("noise_psk")), ("password", t("password"))])),
        "mqtt" => {
            let broker = t("broker").filter(|b| reachable(b))?;
            let broker = k.port().filter(|p| *p != 1883).map_or(broker.clone(), |p| format!("{broker}:{p}"));
            plain(form(&[("host", Some(broker)), ("user", t("username")), ("password", t("password"))]))
        }
        "xiaomi_miio" => plain(form(&[("host", Some(host()?)), ("token", Some(t("token")?))])),
        "meross_lan" => plain(form(&[("host", Some(host()?)), ("key", t("key"))])),
        "marstek_local_api" => plain(form(&[("host", Some(host()?)), ("port", k.port().map(|p| p.to_string()))])),
        "dahua" => plain(form(&[("host", Some(t("address")?)), ("username", t("username")), ("password", Some(t("password")?))])),
        "velux" => plain(form(&[("host", Some(host()?)), ("password", Some(t("password")?))])),
        "comfoconnect" => plain(form(&[("host", Some(host()?)), ("pin", t("pin"))])),
        "bosch_shc" => plain(form(&[("host", Some(host()?))])),
        "powerwall" => plain(form(&[("host", Some(t("ip_address")?)), ("password", Some(t("password")?))])),
        "sma" => plain(form(&[("host", Some(host()?)), ("password", Some(t("password")?))])),
        "sfr_box" => plain(form(&[("host", Some(host()?)), ("password", t("password"))])),
        "huawei_solar" | "solaredge_modbus" | "solaredge_modbus_multi" => plain(form(&[("host", Some(host()?)), ("port", k.port().map(|p| p.to_string()))])),
        "victron"
        | "sungrow_modbus"
        | "sigen"
        | "kostal_plenticore"
        | "kostal_plenticore_modbus"
        | "e3dc_rscp"
        | "e3dc"
        | "opendtu"
        | "solarlog"
        | "msunpv"
        | "f1atb"
        | "blebox"
        | "mystrom"
        | "lunatone"
        | "dali2_iot"
        | "niko_home_control" => plain(form(&[("host", Some(host()?))])),
        "openrgb" => plain(form(&[("host", Some(host()?)), ("port", k.port().map(|p| p.to_string()))])),
        "solax" => plain(form(&[("host", Some(host()?)), ("password", t("password"))])),
        "sonnenbatterie_v2" | "hyperion" => plain(form(&[("host", Some(host()?)), ("token", t("token").or_else(|| t("api_token")))])),
        "foxess" => plain(form(&[("api_key", Some(t("apiKey")?))])),
        "beem_energy" => plain(form(&[("email", Some(t("email")?)), ("password", Some(t("password")?))])),
        "music_assistant" => plain(form(&[("host", Some(t("url").filter(|u| reachable(u))?)), ("token", Some(t("token")?))])),
        "solarman" => plain(form(&[("host", Some(host()?)), ("serial", t("serial"))])),
        "enphase_envoy" => plain(form(&[("host", Some(host()?)), ("email", t("username")), ("password", t("password")), ("token", t("token"))])),
        // The box itself with the token of its local API; through the cloud, its address is not kept.
        "overkiz" => plain(form(&[("host", Some(host()?)), ("token", Some(t("token")?))])),
        "deltadore_tydom" => plain(form(&[("host", Some(host()?)), ("mac", Some(t("mac")?)), ("password", Some(t("tydom_password")?))])),
        "tedee" => plain(form(&[("host", Some(host()?)), ("token", Some(t("local_access_token")?))])),
        // Cameras by their addresses; one made from a template only works in the other box.
        "generic" | "mjpeg" => {
            let url = |key: &str| t(key).filter(|u| !u.contains("{{") && !u.contains("{%") && reachable(u));
            let stream = url("stream_source").or_else(|| url("mjpeg_url"));
            let image = url("still_image_url");
            if stream.is_none() && image.is_none() {
                return None;
            }
            plain(form(&[("stream_url", stream), ("image_url", image), ("username", t("username")), ("password", t("password"))]))
        }
        "ping" => plain(form(&[("host", Some(host()?))])),
        // Paired: the key the hardware gave the other box, which serves both.
        "hue" => paired(host()?, t("api_key")?),
        "nanoleaf" => paired(host()?, t("token")?),
        "nuki" => paired(k.host_port(8080)?, t("token")?),
        "bond" => paired(host()?, t("access_token")?),
        "huesyncbox" => paired(host()?, t("access_token")?),
        "webostv" => paired(host()?, t("client_secret")?),
        "homekit_controller" => {
            let ip = t("AccessoryIP").filter(|h| reachable(h))?;
            let port = t("AccessoryPort")?;
            let secret = json!({
                "accessory_id": t("AccessoryPairingID")?,
                "accessory_ltpk": t("AccessoryLTPK")?,
                "controller_id": t("iOSPairingId")?,
                "controller_ltsk": t("iOSDeviceLTSK")?,
            });
            paired(format!("{ip}:{port}"), secret.to_string())
        }
        // Accounts and services.
        "switchbot_cloud" => plain(form(&[("token", Some(t("api_token")?)), ("secret", Some(t("api_key")?))])),
        "hydrawise" | "iopool" | "openweathermap" | "sensibo" | "solcast_solar" => plain(form(&[("api_key", Some(t("api_key")?))])),
        "airthings" => plain(form(&[("client_id", Some(t("id")?)), ("client_secret", Some(t("secret")?))])),
        "pushover" => plain(form(&[("user", Some(t("user_key")?)), ("token", Some(t("api_key")?))])),
        "entsoe" => plain(form(&[("token", Some(t("api_key")?))])),
        "heatzy" | "panasonic_cc" => plain(form(&[("email", Some(t("username")?)), ("password", Some(t("password")?))])),
        // Home Assistant keeps no password of MELCloud: its account is then typed again.
        "ariston" | "flipr" | "melcloud" | "melcloud_home" | "melcloudhome" => plain(form(&[("email", Some(t("email")?)), ("password", Some(t("password")?))])),
        "tuya" => {
            let form = form(&[("access_id", Some(t("access_id")?)), ("access_secret", Some(t("access_secret")?)), ("uid", Some(t("uid")?)), ("region", t("region"))]);
            plain(form)
        }
        "lg_thinq" => plain(form(&[("token", Some(t("access_token")?)), ("country", t("country"))])),
        "anker_solix" => plain(form(&[("email", Some(t("username")?)), ("password", Some(t("password")?)), ("country", t("country"))])),
        "co2signal" => {
            let mut f = form(&[("api_key", Some(t("api_key")?)), ("zone", t("country_code"))]);
            for key in ["latitude", "longitude"] {
                if let Some(v) = k.get(key).filter(|v| v.is_number()) {
                    f.0.insert(key.into(), v.clone());
                }
            }
            plain(f)
        }
        "telegram_bot" => {
            let chats: Vec<String> = k.subentries("allowed_chat_ids").iter().filter_map(|s| s["chat_id"].as_i64()).map(|c| c.to_string()).collect();
            plain(form(&[("token", Some(t("api_key")?)), ("chats", (!chats.is_empty()).then(|| chats.join(",")))]))
        }
        "remote_calendar" | "caldav" => plain(form(&[("url", Some(t("url")?)), ("username", t("username")), ("password", t("password"))])),
        "rfxtrx" => plain(form(&[("host", Some(host()?)), ("port", k.port().map(|p| p.to_string()))])),
        "dsmr" => {
            // A reader on a USB port of the other box has no address.
            let mut fields = form(&[("host", Some(host()?)), ("key", t("encryption_key"))]);
            if let Some(port) = k.port() {
                fields.0.insert("port".into(), port.into());
            }
            plain(fields)
        }
        "ntfy" => {
            // One topic at a time: several are to be set by hand.
            let [topic] = k.subentries("topic")[..] else { return None };
            let server = t("url").map(|u| u.trim_end_matches('/').to_string()).filter(|u| u != "https://ntfy.sh");
            if server.as_deref().is_some_and(|u| !reachable(u)) {
                return None;
            }
            plain(form(&[("topic", Some(topic["topic"].as_str()?.to_string())), ("server", server), ("token", t("token"))]))
        }
        "forecast_solar" => solar(k),
        // Nothing to set.
        "met" | "meteo_france" | "open_meteo" | "nordpool" | "octopus_energy" | "pvpc_hourly_pricing" | "speedtestdotnet" => plain(Fields::default()),
        _ => None,
    }
}

/// The panels: in the subentries since 2026, in the options before. Several planes are to be set by
/// hand (Breezone takes one). North is 0 there, south is 0 here.
fn solar(k: &Kept) -> Option<Access> {
    let planes = k.subentries("plane");
    let plane = match planes[..] {
        [] => &k.0["options"],
        [one] => one,
        _ => return None,
    };
    let watts = plane["modules_power"].as_f64().or_else(|| plane["modules power"].as_f64()).filter(|w| *w > 0.0)?;
    let azimuth = plane["azimuth"].as_f64()?.rem_euclid(360.0) - 180.0;
    plain(form(&[
        ("kwp", Some((watts / 1000.0).to_string())),
        ("declination", Some(plane["declination"].as_f64()?.to_string())),
        ("azimuth", Some(azimuth.to_string())),
        ("api_key", k.text("api_key")),
    ]))
}

/// The address of a device whose integration keeps none: that of its own web page.
fn by_device(d: &Device) -> Option<Access> {
    let host = d.url.as_deref().filter(|u| u.starts_with("http://") || u.starts_with("https://")).map(bare_host).filter(|h| reachable(h))?;
    Some(Access { fields: form(&[("host", Some(host))]), paired: None, device: Some(d.id.clone()) })
}

/// The devices an integration brings, those of Zigbee2MQTT (given through MQTT) left out.
pub fn devices_of<'a>(home: &'a Home, id: &'a str) -> impl Iterator<Item = &'a Device> {
    home.devices.iter().filter(move |d| d.integration.as_deref() == Some(id) && !mapping::is_zigbee2mqtt(&d.identifiers))
}

/// Everything to add for an integration: one source as a rule, one per device for those that find
/// their devices by themselves. Empty: to be connected again.
pub fn of(home: &Home, i: &Integration) -> Vec<Access> {
    if !matches!(mapping::fate(&i.kind), Some(Fate::Module(_))) {
        return vec![];
    }
    let kept = Kept(serde_json::from_str(i.settings.expose()).unwrap_or_default());
    if matches!(i.kind.as_str(), "sonos" | "tasmota") && kept.host().is_none() {
        return devices_of(home, &i.id).filter_map(by_device).collect();
    }
    single(&i.kind, &kept).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(kind: &str, data: Value, options: Value, subentries: Value) -> Option<(Value, Option<String>)> {
        let i = Integration {
            id: "e".into(),
            kind: kind.into(),
            title: String::new(),
            host: None,
            settings: Secret::new(json!({"data": data, "options": options, "subentries": subentries}).to_string()),
        };
        of(&Home::default(), &i).first().map(|a| (Value::Object(a.fields.0.clone()), a.paired.as_ref().map(|s| s.expose().to_string())))
    }

    fn fields(kind: &str, data: Value) -> Option<Value> {
        read(kind, data, json!({}), json!([])).map(|(f, _)| f)
    }

    #[test]
    fn addresses_and_accounts_go_to_the_form_of_the_module() {
        assert_eq!(fields("wled", json!({"host": "192.0.2.1"})), Some(json!({"host": "192.0.2.1"})));
        assert_eq!(fields("shelly", json!({"host": "192.0.2.1", "port": 80})), Some(json!({"host": "192.0.2.1"})));
        assert_eq!(fields("shelly", json!({"host": "192.0.2.1", "port": 8081})), Some(json!({"host": "192.0.2.1:8081"})));
        assert_eq!(
            fields("esphome", json!({"host": "poele.local", "port": 6053, "noise_psk": "clef", "password": ""})),
            Some(json!({"host": "poele.local", "key": "clef"})),
            "an empty password is not one"
        );
        assert_eq!(
            fields("synology_dsm", json!({"host": "192.0.2.1", "port": 5001, "ssl": true, "username": "u", "password": "p"})),
            Some(json!({"host": "https://192.0.2.1:5001", "username": "u", "password": "p"}))
        );
        assert_eq!(
            fields("mqtt", json!({"broker": "192.0.2.9", "port": 1884, "username": "u", "password": "p"})),
            Some(json!({"host": "192.0.2.9:1884", "user": "u", "password": "p"}))
        );
        assert_eq!(
            fields("frigate", json!({"url": "https://192.0.2.1:8971/", "username": "u", "password": "p"})),
            Some(json!({"host": "https://192.0.2.1:8971", "username": "u", "password": "p"}))
        );
        assert_eq!(
            fields("unifi", json!({"host": "192.0.2.1", "port": 8443, "username": "u", "password": "p", "site": "default"})),
            Some(json!({"host": "192.0.2.1:8443", "username": "u", "password": "p"}))
        );
        assert_eq!(
            fields("fritz", json!({"host": "192.0.2.1", "port": 49000, "username": "u", "password": "p"})),
            fields("fritzbox", json!({"host": "192.0.2.1", "username": "u", "password": "p"}))
        );
        assert_eq!(fields("solaredge_modbus_multi", json!({"host": "192.0.2.1", "port": 1502})), Some(json!({"host": "192.0.2.1", "port": "1502"})));
        assert!(fields("frigate", json!({"url": "http://ccab4aaf-frigate:5000"})).is_none(), "inside the other box");
        assert_eq!(fields("met", json!({})), Some(json!({})));
        // What the boxes other than Home Assistant keep.
        assert_eq!(fields("tasmota", json!({"host": "192.0.2.1", "username": "admin", "password": "p"})), Some(json!({"host": "192.0.2.1", "password": "p"})));
        assert_eq!(fields("mqtt", json!({"broker": "192.0.2.9", "port": "1884"})), Some(json!({"host": "192.0.2.9:1884"})));
        assert_eq!(fields("melcloud", json!({"email": "u", "password": "p"})), Some(json!({"email": "u", "password": "p"})));
        assert!(fields("melcloud", json!({"username": "u", "token": "t"})).is_none(), "Home Assistant keeps no password of it");
        assert_eq!(fields("rfxtrx", json!({"host": "192.0.2.1", "port": "10001"})), Some(json!({"host": "192.0.2.1", "port": "10001"})));
        assert_eq!(
            fields("tuya", json!({"access_id": "i", "access_secret": "s", "uid": "u", "region": "us"})),
            Some(json!({"access_id": "i", "access_secret": "s", "uid": "u", "region": "us"}))
        );
        assert!(fields("tuya", json!({"user_code": "x"})).is_none(), "the sign-in of the maker");
        assert_eq!(read("ping", json!({}), json!({"host": "192.0.2.4", "count": 5}), json!([])).unwrap().0, json!({"host": "192.0.2.4"}));
    }

    #[test]
    fn a_pairing_is_kept_as_the_module_keeps_it() {
        assert_eq!(read("hue", json!({"host": "192.0.2.10", "api_key": "k"}), json!({}), json!([])), Some((json!({"host": "192.0.2.10"}), Some("k".into()))));
        let accessory = json!({"AccessoryPairingID": "AA:BB", "AccessoryLTPK": "01", "iOSPairingId": "id", "iOSDeviceLTSK": "02", "iOSDeviceLTPK": "03",
            "AccessoryIP": "192.0.2.5", "AccessoryPort": 5001, "Connection": "IP"});
        let (f, secret) = read("homekit_controller", accessory, json!({}), json!([])).unwrap();
        assert_eq!(f, json!({"host": "192.0.2.5:5001"}));
        assert_eq!(
            serde_json::from_str::<Value>(&secret.unwrap()).unwrap(),
            json!({"accessory_id": "AA:BB", "accessory_ltpk": "01", "controller_id": "id", "controller_ltsk": "02"})
        );
        // Over Bluetooth, no address to reach it at.
        assert!(
            fields("homekit_controller", json!({"AccessoryPairingID": "AA", "AccessoryLTPK": "01", "iOSPairingId": "id", "iOSDeviceLTSK": "02", "Connection": "BLE"})).is_none()
        );
    }

    #[test]
    fn what_breezone_cannot_reach_or_use_is_to_be_connected_again() {
        assert!(fields("mqtt", json!({"broker": "core-mosquitto", "username": "addons", "password": "p"})).is_none());
        assert!(fields("nut", json!({"host": "localhost"})).is_none());
        assert!(fields("hue", json!({"host": "192.0.2.10"})).is_none(), "no key");
        assert!(fields("overkiz", json!({"api_type": "cloud", "username": "u", "password": "p"})).is_none());
        assert!(fields("netatmo", json!({"token": {"access_token": "x"}})).is_none());
        assert!(fields("samsungtv", json!({"host": "192.0.2.3", "token": "x"})).is_none());
        assert!(fields("generic", json!({"still_image_url": "http://192.0.2.3/{{ states('x') }}"})).is_none());
        assert!(fields("zha", json!({"host": "192.0.2.3"})).is_none());
        assert_eq!((need("netatmo"), need("samsungtv"), need("google_cast")), (Need::Account, Need::Pair, Need::Address));
        for module in ["alphaess", "beem", "foxess"] {
            assert_eq!(need(module), Need::Account, "{module}");
        }
    }

    #[test]
    fn solar_panels_turn_from_north_to_south_and_watts_to_kilowatts() {
        let plane = json!({"declination": 25, "azimuth": 170, "modules_power": 4500});
        let expected = json!({"kwp": "4.5", "declination": "25", "azimuth": "-10"});
        assert_eq!(read("forecast_solar", json!({}), plane.clone(), json!([])).unwrap().0, expected);
        let one = json!([{"subentry_type": "plane", "data": plane}]);
        assert_eq!(read("forecast_solar", json!({}), json!({}), one).unwrap().0, expected);
        let two = json!([{"subentry_type": "plane", "data": plane}, {"subentry_type": "plane", "data": plane}]);
        assert!(read("forecast_solar", json!({}), json!({}), two).is_none());
    }

    #[test]
    fn a_bot_keeps_its_conversations() {
        let chats = json!([{"subentry_type": "allowed_chat_ids", "data": {"chat_id": 12}}, {"subentry_type": "allowed_chat_ids", "data": {"chat_id": -34}}]);
        assert_eq!(read("telegram_bot", json!({"api_key": "t"}), json!({}), chats).unwrap().0, json!({"token": "t", "chats": "12,-34"}));
    }

    #[test]
    fn a_topic_and_a_meter_keep_their_server() {
        let topic = |t: &str| json!({"subentry_type": "topic", "data": {"topic": t}});
        let mine = json!({"url": "https://ntfy.example.org/", "token": "tk"});
        assert_eq!(read("ntfy", mine.clone(), json!({}), json!([topic("maison")])).unwrap().0, json!({"topic": "maison", "server": "https://ntfy.example.org", "token": "tk"}));
        assert_eq!(read("ntfy", json!({"url": "https://ntfy.sh/"}), json!({}), json!([topic("maison")])).unwrap().0, json!({"topic": "maison"}));
        assert!(read("ntfy", mine, json!({}), json!([topic("a"), topic("b")])).is_none());
        assert_eq!(fields("dsmr", json!({"host": "192.0.2.7", "port": 23})), Some(json!({"host": "192.0.2.7", "port": 23})));
        assert!(fields("dsmr", json!({"port": "/dev/ttyUSB0"})).is_none());
        assert_eq!(fields("bluesound", json!({"host": "192.0.2.8", "port": 11010})), Some(json!({"host": "192.0.2.8:11010"})));
    }

    #[test]
    fn hosts_are_compared_without_what_surrounds_them() {
        for a in ["192.0.2.1", "http://192.0.2.1", "https://u:p@192.0.2.1:8443/x?y", "192.0.2.1:80", " 192.0.2.1 "] {
            assert_eq!(bare_host(a), "192.0.2.1", "{a}");
        }
        assert_eq!(bare_host("http://[2001:db8::1]:80/"), "2001:db8::1");
        assert_eq!(bare_host("2001:db8::1"), "2001:db8::1");
        assert_eq!(bare_host("Box.LOCAL"), "box.local");
    }

    /// Every module that asks for something is known as paired or not, as its manifest says.
    #[test]
    fn what_is_asked_follows_the_manifests() {
        let modules = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../modules");
        for id in PAIRED.iter().chain(ACCOUNTS) {
            let text = std::fs::read_to_string(modules.join(id).join("manifest.json")).unwrap_or_else(|_| panic!("{id}: no such module"));
            let m: Value = serde_json::from_str(&text).unwrap();
            if PAIRED.contains(id) {
                assert!(!m["pairing"].is_null(), "{id} is not paired");
            }
        }
    }
}
