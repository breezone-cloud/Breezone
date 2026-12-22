//! The Internet connection of the home: whether it is up and its response time (a ping of two
//! services every 30 s), its speed when asked or every few hours.
//!
//!   https://speed.cloudflare.com/__down?bytes=<n>   n bytes, as fast as the line takes them
//!   https://speed.cloudflare.com/__up               takes what is posted
//!
//! The speed is measured by Breezone itself (`host::throughput`), 5 s each way: what it moves
//! (250 MB at most each way) never enters the module. It is measured during a reading, and not the
//! one Breezone makes before it answers the button: a measure outlasts the patience of an app.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Map, Result, State, Value};
use std::cell::{Cell, RefCell};

pub const ONLINE: &str = "online";
pub const RESPONSE: &str = "response";
pub const DOWNLOAD: &str = "download";
pub const UPLOAD: &str = "upload";
pub const MEASURE: &str = "measure";

/// Two services of two companies: one of them down is not a cut.
const HOSTS: [&str; 2] = ["speed.cloudflare.com", "dns.google"];
const DOWN: &str = "https://speed.cloudflare.com/__down?bytes=50000000";
const UP: &str = "https://speed.cloudflare.com/__up";
/// Asked when no ping comes back: some lines drop them.
const NOTHING: &str = "https://speed.cloudflare.com/__down?bytes=0";
const SECONDS: u32 = 5;
const TIMEOUT_MS: u32 = 2_000;
/// Readings without any answer before the connection is said down.
const SILENT: u32 = 2;
/// The store: the last measure of the speed, `{"at", "down", "up"}` (Mbit/s).
const SPEED: &str = "speed";

pub struct Internet {
    /// Seconds between two measures of the speed; on demand only when none.
    every: Option<i64>,
    silent: Cell<u32>,
    online: Cell<Option<bool>>,
    /// The speed was asked: readings left before it is measured (the first one answers the button).
    asked: Cell<Option<u32>>,
    speed: RefCell<Speed>,
}

/// The last measure of the speed: when it was last tried, and what it gave (Mbit/s).
#[derive(Debug, Clone, Default, PartialEq)]
struct Speed {
    at: Option<i64>,
    down: Option<f64>,
    up: Option<f64>,
}

impl Speed {
    fn load() -> Self {
        let v: Value = host::store_get(SPEED).and_then(|b| breezone_module_sdk::serde_json::from_slice(&b).ok()).unwrap_or_default();
        Speed { at: v["at"].as_i64(), down: v["down"].as_f64(), up: v["up"].as_f64() }
    }

    fn save(&self) {
        host::store_set(SPEED, Some(json!({"at": self.at, "down": self.down, "up": self.up}).to_string().as_bytes()));
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

impl Internet {
    /// Whether the connection answers now, and in how long (ms).
    fn answers(&self) -> Result<(bool, Option<f64>)> {
        // A server that may not ping still knows by a request whether the connection is up.
        let pongs = host::ping(&HOSTS, TIMEOUT_MS).unwrap_or_default();
        if let Some(ms) = pongs.iter().find_map(|p| p.ms) {
            return Ok((true, Some(round1(f64::from(ms)))));
        }
        Ok((host::request("GET", NOTHING, &[], None, 5_000).is_ok_and(|a| a.status < 500), None))
    }

    fn due(&self, now: i64) -> bool {
        if let Some(left) = self.asked.get().filter(|n| *n > 0) {
            self.asked.set(Some(left - 1));
            return false;
        }
        self.asked.get().is_some() || self.every.is_some_and(|every| self.speed.borrow().at.is_none_or(|at| now - at >= every || now < at))
    }

    /// Measures the speed each way. One that fails keeps no old value: it would pass for today's.
    fn measure(&self, now: i64) {
        self.asked.set(None);
        let mbits = |url: &str, upload: bool| match host::throughput(url, upload, SECONDS) {
            Ok(bits) => Some(round1(bits as f64 / 1e6)),
            Err(e) => {
                host::log("warn", &format!("speed not measured: {e:?}"));
                None
            }
        };
        let speed = Speed { at: Some(now), down: mbits(DOWN, false), up: mbits(UP, true) };
        speed.save();
        *self.speed.borrow_mut() = speed;
    }
}

impl Driver for Internet {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let hours = config["speed_every"].as_i64().unwrap_or(0);
        if !(0..=168).contains(&hours) {
            return Err(Error::Invalid("the speed: every 1 to 168 hours, or 0 for on demand only".into()));
        }
        let speed = Speed::load();
        // A new source is added at once: its first measure waits for its second reading.
        let asked = (hours > 0 && speed.at.is_none()).then_some(1);
        Ok(Internet { every: (hours > 0).then_some(hours * 3600), silent: Cell::new(0), online: Cell::new(None), asked: Cell::new(asked), speed: RefCell::new(speed) })
    }

    fn describe(&self) -> Result<Described> {
        let sensor = |reference: &str, name: &str| device(reference, "sensor", &["generic.sensor@1"], name);
        Ok(Described {
            model: "Connexion internet".into(),
            firmware: None,
            identity: None,
            devices: vec![
                sensor(ONLINE, "Internet accessible"),
                sensor(RESPONSE, "Temps de réponse"),
                sensor(DOWNLOAD, "Débit descendant"),
                sensor(UPLOAD, "Débit montant"),
                device(MEASURE, "other", &["generic.button@1"], "Mesurer le débit"),
            ],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let (up, ms) = self.answers()?;
        self.silent.set(if up { 0 } else { self.silent.get() + 1 });
        // One reading without an answer is not a cut; the first one after a start says what it sees.
        let online = up || (self.silent.get() < SILENT && self.online.get() == Some(true));
        self.online.set(Some(online));
        let now = host::now();
        if up && self.due(now) {
            self.measure(now);
        }
        let mut state = Map::new();
        state.insert("code".into(), json!(if online { "yes" } else { "no" }));
        let mut out = vec![(ONLINE.to_string(), state)];
        let speed = self.speed.borrow();
        for (reference, value, unit) in [(RESPONSE, ms, "ms"), (DOWNLOAD, speed.down, "Mbit/s"), (UPLOAD, speed.up, "Mbit/s")] {
            let mut state = Map::new();
            state.insert("value".into(), json!(value));
            state.insert("unit".into(), json!(unit));
            out.push((reference.into(), state));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        if (reference, trait_name, action) != (MEASURE, "generic.button", "press") {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        // Breezone reads once before it answers, then again a few seconds later: measured then.
        self.asked.set(Some(1));
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        let speed = self.speed.borrow();
        Ok(json!({
            "online": self.online.get(),
            "silent_readings": self.silent.get(),
            "speed": {"measured_at": speed.at, "download_mbits": speed.down, "upload_mbits": speed.up, "every_s": self.every},
        }))
    }
}

module!(Internet);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;
    use std::collections::HashMap;

    const MANIFEST: &str = include_str!("../manifest.json");

    fn up() {
        for h in HOSTS {
            testing::pong(h, host::Pong { ms: Some(18.04), present: true, known: true });
        }
        testing::answer("GET", "bytes=0", 200, "");
    }

    fn down() {
        for h in HOSTS {
            testing::pong(h, host::Pong::default());
        }
        testing::answer("GET", "bytes=0", 503, "");
    }

    fn read(i: &Internet) -> HashMap<String, State> {
        testing::check(i, MANIFEST)
    }

    fn measures() -> usize {
        testing::requests().iter().filter(|r| r.starts_with("DOWNLOAD")).count()
    }

    #[test]
    fn one_silent_reading_is_not_a_cut() {
        testing::reset();
        up();
        let i: Internet = testing::open(json!({}), None);
        let s = read(&i);
        assert_eq!(s[ONLINE]["code"], "yes");
        assert_eq!(s[RESPONSE]["value"], 18.0);
        assert!(s[DOWNLOAD]["value"].is_null(), "never measured");
        down();
        let s = read(&i);
        assert_eq!(s[ONLINE]["code"], "yes");
        assert!(s[RESPONSE]["value"].is_null());
        assert_eq!(read(&i)[ONLINE]["code"], "no");
        up();
        assert_eq!(read(&i)[ONLINE]["code"], "yes", "back at once");
    }

    #[test]
    fn a_line_that_drops_pings_is_not_down() {
        testing::reset();
        down();
        testing::answer("GET", "bytes=0", 200, "");
        let i: Internet = testing::open(json!({}), None);
        assert_eq!(read(&i)[ONLINE]["code"], "yes");
        testing::refuse_ping(Some("ping: not allowed on this server"));
        assert_eq!(read(&i)[ONLINE]["code"], "yes");
    }

    #[test]
    fn the_speed_is_measured_when_asked_and_kept_across_a_restart() {
        testing::reset();
        up();
        testing::speed("__down", 512_340_000);
        testing::speed("__up", 48_900_000);
        let i: Internet = testing::open(json!({}), None);
        read(&i);
        assert_eq!(measures(), 0, "on demand only");
        i.act(MEASURE, "generic.button", "press", &Map::new()).unwrap();
        read(&i);
        assert_eq!(measures(), 0, "the reading that answers the button does not measure");
        let s = read(&i);
        assert_eq!((&s[DOWNLOAD]["value"], &s[UPLOAD]["value"]), (&json!(512.3), &json!(48.9)));
        read(&i);
        assert_eq!(measures(), 1, "once");
        let again: Internet = testing::open(json!({}), None);
        assert_eq!(read(&again)[DOWNLOAD]["value"], 512.3);
        assert!(i.act(ONLINE, "generic.button", "press", &Map::new()).is_err());
    }

    #[test]
    fn the_speed_is_measured_every_few_hours_never_while_down() {
        testing::reset();
        testing::set_now(100_000);
        down();
        testing::speed("__down", 100_000_000);
        let i: Internet = testing::open(json!({"speed_every": 6}), None);
        read(&i);
        assert_eq!(measures(), 0);
        up();
        read(&i);
        assert_eq!(measures(), 0, "adding the source does not wait for a measure");
        let s = read(&i);
        assert_eq!(s[DOWNLOAD]["value"], 100.0);
        assert!(s[UPLOAD]["value"].is_null(), "one way that fails says nothing");
        testing::set_now(100_000 + 6 * 3600 - 1);
        read(&i);
        assert_eq!(measures(), 1);
        testing::set_now(100_000 + 6 * 3600);
        read(&i);
        assert_eq!(measures(), 2);
    }

    #[test]
    fn its_hours_are_checked() {
        testing::reset();
        assert!(Internet::open(json!({"speed_every": -1}), None).is_err());
        assert!(Internet::open(json!({"speed_every": 500}), None).is_err());
        assert!(Internet::open(json!({"speed_every": 0}), None).is_ok_and(|i| i.every.is_none()));
    }
}
