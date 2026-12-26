//! What the modules of Internet boxes and routers share: which devices of their network are
//! followed, and whether each is there.
//!
//! A box remembers every device it ever saw. Those followed are the ones the user names, else the
//! phones the box has there when it is added; the list is then kept, so that the phone of a guest
//! does not become a device of the home. A phone asleep leaves the Wi-Fi for a while: it is away
//! only after some minutes of absence.

use breezone_module_sdk::{device, host, json, serde_json, DeviceInfo, Error, Map, Result, State, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;

pub const ONLINE: &str = "online";
pub const DOWNLOAD: &str = "download";
pub const UPLOAD: &str = "upload";
pub const WIFI: &str = "wifi";
pub const GUEST_WIFI: &str = "guest_wifi";

/// Minutes of absence before a device is away, unless told.
const AWAY_AFTER: i64 = 5;
/// The devices followed at most: a presence each.
const MOST: usize = 40;
/// The store: what was asked and the devices followed since.
const FOLLOWED: &str = "followed";

/// A device of the network, as its box tells it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Host {
    /// Lowercase, with colons: see [`mac`].
    pub mac: String,
    pub name: String,
    pub ip: Option<String>,
    /// The box says it is a phone; its name may tell it too.
    pub phone: bool,
    pub active: bool,
}

/// `aa:bb:cc:dd:ee:ff`, from any way to write it.
pub fn mac(s: &str) -> Option<String> {
    let hex: String = s.chars().filter(|c| !matches!(c, ':' | '-' | '.')).collect::<String>().to_ascii_lowercase();
    (hex.len() == 12 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hex.as_bytes().chunks(2).map(|c| String::from_utf8_lossy(c).to_string()).collect::<Vec<_>>().join(":"))
}

/// Whether a device is a phone by its name (a box that does not tell).
fn phone_name(name: &str) -> bool {
    let n = name.to_lowercase();
    ["iphone", "phone", "galaxy-s", "galaxy-a", "galaxy-z", "galaxy s", "galaxy a", "galaxy z", "pixel", "oneplus", "redmi", "xiaomi-1", "poco", "android"]
        .iter()
        .any(|w| n.contains(w))
}

#[derive(Debug, Clone, PartialEq)]
struct Followed {
    name: String,
    there: bool,
    /// When the box last had it there.
    seen: i64,
}

/// Who is home: the devices followed.
pub struct Follow {
    /// What the user names, in lowercase: names, IP or MAC addresses.
    wanted: Vec<String>,
    /// Seconds.
    away_after: i64,
    /// By MAC address; `None` until the box was asked.
    kept: RefCell<Option<BTreeMap<String, Followed>>>,
}

impl Follow {
    /// From the fields `devices` and `away_after` of the form.
    pub fn open(config: &Value) -> Result<Self> {
        let minutes = config["away_after"].as_i64().unwrap_or(AWAY_AFTER);
        if !(1..=240).contains(&minutes) {
            return Err(Error::Invalid("away after: from 1 to 240 minutes".into()));
        }
        let wanted: Vec<String> = config["devices"].as_str().unwrap_or_default().split([',', ';', '\n']).map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
        let kept = host::store_get(FOLLOWED).and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(|v| v["wanted"] == json!(wanted)).map(|v| {
            // It was there before a restart: its absence starts now.
            let now = host::now();
            let of = |d: &Value| Followed { name: d["name"].as_str().unwrap_or_default().into(), there: d["there"] == true, seen: if d["there"] == true { now } else { 0 } };
            v["devices"].as_object().into_iter().flatten().map(|(mac, d)| (mac.clone(), of(d))).collect()
        });
        Ok(Follow { wanted, away_after: minutes * 60, kept: RefCell::new(kept) })
    }

    fn save(&self, kept: &BTreeMap<String, Followed>) {
        let devices: Map<String, Value> = kept.iter().map(|(mac, d)| (mac.clone(), json!({"name": d.name, "there": d.there}))).collect();
        host::store_set(FOLLOWED, Some(json!({"wanted": self.wanted, "devices": devices}).to_string().as_bytes()));
    }

    /// The devices to follow among those of the box.
    fn choose(&self, hosts: &[Host]) -> Result<BTreeMap<String, Followed>> {
        let mut out = BTreeMap::new();
        let mut take = |h: &Host| {
            if out.len() < MOST {
                out.insert(h.mac.clone(), Followed { name: h.name.clone(), there: false, seen: 0 });
            }
        };
        if self.wanted.is_empty() {
            hosts.iter().filter(|h| h.active && (h.phone || phone_name(&h.name))).for_each(&mut take);
            return Ok(out);
        }
        for w in &self.wanted {
            let as_mac = mac(w);
            let named = |h: &&Host| h.name.trim().to_lowercase() == *w || h.ip.as_deref() == Some(w) || as_mac.as_deref() == Some(&h.mac);
            // Two devices of the same name: the one there.
            let Some(h) = hosts.iter().filter(|h| h.active).find(named).or_else(|| hosts.iter().find(named)) else {
                let mut names: Vec<&str> = hosts.iter().filter(|h| h.active).map(|h| h.name.as_str()).filter(|n| !n.is_empty()).collect();
                names.sort_unstable_by_key(|n| n.to_lowercase());
                names.dedup();
                names.truncate(30);
                host::log("info", &format!("devices the box has now: {}", names.join(", ")));
                return Err(Error::Invalid(format!("the box knows no device named « {w} »")));
            };
            take(h);
        }
        Ok(out)
    }

    /// The devices to describe, chosen at the first time.
    pub fn devices(&self, hosts: &[Host]) -> Result<Vec<DeviceInfo>> {
        if self.kept.borrow().is_none() {
            let chosen = self.choose(hosts)?;
            self.save(&chosen);
            self.kept.replace(Some(chosen));
        }
        let kept = self.kept.borrow();
        Ok(kept.iter().flatten().map(|(mac, d)| device(reference(mac), "sensor", &["sensor.presence@1"], d.name.clone())).collect())
    }

    /// Whether each is there, from what the box says now.
    pub fn states(&self, hosts: &[Host]) -> Vec<(String, State)> {
        let now = host::now();
        let mut kept = self.kept.borrow_mut();
        let Some(kept) = kept.as_mut() else { return vec![] };
        let mut changed = false;
        let mut out = vec![];
        for (mac, d) in kept.iter_mut() {
            if hosts.iter().any(|h| h.active && h.mac == *mac) {
                d.seen = now;
            }
            // A clock set back does not keep it there for ever.
            let there = d.seen > 0 && (now - d.seen).abs() < self.away_after;
            changed |= std::mem::replace(&mut d.there, there) != there;
            let mut state = Map::new();
            state.insert("presence".into(), json!(there));
            out.push((reference(mac), state));
        }
        if changed {
            self.save(kept);
        }
        out
    }
}

fn reference(mac: &str) -> String {
    format!("who:{mac}")
}

/// The connection and the Wi-Fi of a box: what it does not tell is `None`, and is not a device.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Line {
    pub online: Option<bool>,
    /// Bits per second now.
    pub download: Option<f64>,
    pub upload: Option<f64>,
    pub wifi: Option<bool>,
    pub guest_wifi: Option<bool>,
}

impl Line {
    pub fn devices(&self) -> Vec<DeviceInfo> {
        let sensor = |reference: &str, name: &str| device(reference, "sensor", &["generic.sensor@1"], name);
        let switch = |reference: &str, name: &str| device(reference, "other", &["generic.switch@1"], name);
        [
            self.online.map(|_| sensor(ONLINE, "Internet accessible")),
            self.download.map(|_| sensor(DOWNLOAD, "Téléchargement en cours")),
            self.upload.map(|_| sensor(UPLOAD, "Envoi en cours")),
            self.wifi.map(|_| switch(WIFI, "Wi-Fi")),
            self.guest_wifi.map(|_| switch(GUEST_WIFI, "Wi-Fi invité")),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub fn states(&self) -> Vec<(String, State)> {
        let one = |k: &str, v: Value| State::from_iter([(k.to_string(), v)]);
        let rate = |bits: f64| {
            let m = bits.max(0.0) / 1e6;
            let digits = if m < 10.0 { 100.0 } else { 10.0 };
            State::from_iter([("value".to_string(), json!((m * digits).round() / digits)), ("unit".to_string(), json!("Mbit/s"))])
        };
        [
            self.online.map(|on| (ONLINE, one("code", json!(if on { "yes" } else { "no" })))),
            self.download.map(|v| (DOWNLOAD, rate(v))),
            self.upload.map(|v| (UPLOAD, rate(v))),
            self.wifi.map(|on| (WIFI, one("on", json!(on)))),
            self.guest_wifi.map(|on| (GUEST_WIFI, one("on", json!(on)))),
        ]
        .into_iter()
        .flatten()
        .map(|(r, s)| (r.to_string(), s))
        .collect()
    }
}

/// The names of the cookies an answer sets, with their values, for the next requests.
pub fn cookies(answer: &host::Answer) -> String {
    let set = answer.headers.iter().filter(|h| h.name.eq_ignore_ascii_case("set-cookie"));
    set.filter_map(|h| h.value.split(';').next()).map(str::trim).filter(|c| c.contains('=')).collect::<Vec<_>>().join("; ")
}

/// The address typed, without its scheme nor what follows it; `default` when empty.
pub fn address(config: &Value, default: Option<&str>) -> Result<String> {
    let typed = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).or(default).ok_or_else(|| Error::Invalid("the address is required".into()))?;
    let h = typed.trim_start_matches("https://").trim_start_matches("http://").split('/').next().unwrap_or_default();
    if h.is_empty() || !h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':')) {
        return Err(Error::Invalid("invalid address".into()));
    }
    Ok(h.to_string())
}

/// `on` of a switch.
pub fn on(params: &State) -> Result<bool> {
    params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` expected".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    fn phone(n: u8, name: &str, active: bool) -> Host {
        Host { mac: format!("02:00:00:00:00:{n:02x}"), name: name.into(), ip: Some(format!("192.168.1.{n}")), phone: n < 10, active }
    }

    fn there(f: &Follow, hosts: &[Host]) -> Vec<bool> {
        f.states(hosts).iter().map(|(_, s)| s["presence"] == true).collect()
    }

    fn names(f: &Follow, hosts: &[Host]) -> Vec<String> {
        f.devices(hosts).unwrap().into_iter().map(|d| d.name).collect()
    }

    #[test]
    fn the_phones_there_at_first_are_followed_and_no_guest_after() {
        testing::reset();
        testing::set_now(10_000);
        let config = json!({});
        let f = Follow::open(&config).unwrap();
        let first = [phone(1, "Emma", true), phone(2, "Old", false), phone(20, "Printer", true), phone(21, "Pixel-8", true)];
        assert_eq!(names(&f, &first), ["Emma", "Pixel-8"]);
        let later = [phone(1, "Emma", true), phone(3, "Guest", true)];
        assert_eq!(names(&f, &later), ["Emma", "Pixel-8"]);
        assert_eq!(names(&Follow::open(&config).unwrap(), &later), ["Emma", "Pixel-8"], "after a restart too");
    }

    #[test]
    fn a_device_is_named_by_its_name_its_address_or_its_mac() {
        testing::reset();
        let hosts = [phone(1, "Emma", false), phone(20, "NAS", true), phone(21, "TV", true), phone(4, "emma", true)];
        let f = Follow::open(&json!({"devices": " EMMA, 192.168.1.20 ; 02-00-00-00-00-15"})).unwrap();
        assert_eq!(names(&f, &hosts), ["emma", "NAS", "TV"], "the Emma that is there");
        let f = Follow::open(&json!({"devices": "Paul"})).unwrap();
        assert!(matches!(f.devices(&hosts), Err(Error::Invalid(m)) if m == "the box knows no device named « paul »"));
    }

    #[test]
    fn a_phone_is_away_only_after_a_while_and_a_restart_changes_nothing() {
        testing::reset();
        testing::set_now(10_000);
        let config = json!({"away_after": 3});
        let f = Follow::open(&config).unwrap();
        let here = [phone(1, "Emma", true)];
        let gone = [phone(1, "Emma", false)];
        f.devices(&here).unwrap();
        assert_eq!(there(&f, &here), [true]);
        testing::set_now(10_179);
        assert_eq!(there(&f, &gone), [true]);
        testing::set_now(90_000);
        let f = Follow::open(&config).unwrap();
        assert_eq!(there(&f, &gone), [true], "it was there: its absence starts now");
        testing::set_now(90_180);
        assert_eq!(there(&f, &[]), [false], "forgotten by the box: away");
        assert_eq!(there(&Follow::open(&config).unwrap(), &gone), [false]);
        assert_eq!(there(&f, &here), [true], "back at once");
        assert!(Follow::open(&json!({"away_after": 0})).is_err());
    }

    #[test]
    fn a_box_gives_only_what_it_tells() {
        let line = Line { online: Some(true), download: Some(12_345_678.0), guest_wifi: Some(false), ..Line::default() };
        assert_eq!(line.devices().len(), 3);
        let states = line.states();
        assert_eq!(states[1].1["value"], 12.3);
        assert_eq!(states[2], (GUEST_WIFI.to_string(), State::from_iter([("on".to_string(), json!(false))])));
    }

    #[test]
    fn an_address_is_read_however_it_is_typed() {
        assert_eq!(address(&json!({"host": " http://192.168.1.1/ "}), None).unwrap(), "192.168.1.1");
        assert_eq!(address(&json!({}), Some("mafreebox.freebox.fr")).unwrap(), "mafreebox.freebox.fr");
        assert!(address(&json!({"host": "a b"}), None).is_err() && address(&json!({}), None).is_err());
        assert_eq!(mac("AA-BB-CC-DD-EE-0F").as_deref(), Some("aa:bb:cc:dd:ee:0f"));
        assert_eq!(mac("nas.home"), None);
    }
}
