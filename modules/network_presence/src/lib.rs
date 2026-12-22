//! Presence by the network: whether a device of the local network (a phone, a computer, a NAS)
//! answers. Breezone asks it by ping, and by its address when it is asleep (`host::ping`).
//!
//! It is there as soon as it answers; it is away once it has been silent for a while, for a phone
//! asleep misses questions. Its last presence is kept across a restart of Breezone, so that a
//! restart is never an arrival nor a departure.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Map, Result, State, Value};
use std::cell::Cell;
use std::net::IpAddr;

pub const PRESENCE: &str = "presence";
pub const RESPONSE: &str = "response";
/// How long one question lasts (ms), its second try included.
const TIMEOUT_MS: u32 = 2_000;
/// Minutes of silence before it is away, unless told.
const AWAY_AFTER: i64 = 5;
/// The store: whether it was there.
const THERE: &str = "there";

pub struct Ping {
    /// What the user calls the device; its address otherwise.
    name: String,
    host: String,
    /// Seconds of silence before it is away.
    away_after: i64,
    response_time: bool,
    /// When it last answered (the start, for one that was there before a restart).
    seen: Cell<Option<i64>>,
    there: Cell<bool>,
    last: Cell<host::Pong>,
}

/// Whether an address belongs to a local network.
fn local(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(v4) if v4.is_private() || v4.is_link_local())
}

impl Ping {
    fn ask(&self) -> Result<host::Pong> {
        let pong = host::ping(&[&self.host], TIMEOUT_MS)?.first().copied().unwrap_or_default();
        self.last.set(pong);
        Ok(pong)
    }

    /// Whether it is there after this answer, at `now`.
    fn presence(&self, answered: bool, now: i64) -> bool {
        if answered {
            self.seen.set(Some(now));
        }
        // A clock set back does not keep it there for ever.
        let there = self.seen.get().is_some_and(|at| (now - at).abs() < self.away_after);
        if there != self.there.replace(there) {
            host::store_set(THERE, Some(if there { b"1" } else { b"0" }));
        }
        there
    }
}

impl Driver for Ping {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).filter(|h| !h.is_empty()).ok_or_else(|| Error::Invalid("the address of the device is required".into()))?;
        match host_.parse::<IpAddr>() {
            Ok(ip) if !local(ip) => return Err(Error::Invalid("an IPv4 address of the local network is expected (192.168.…, 10.…)".into())),
            Err(_) if !host_.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) => {
                return Err(Error::Invalid("an IP address or a network name is expected, without a port".into()));
            }
            _ => {}
        }
        let minutes = config["away_after"].as_i64().unwrap_or(AWAY_AFTER);
        if !(1..=240).contains(&minutes) {
            return Err(Error::Invalid("away after: from 1 to 240 minutes".into()));
        }
        let there = host::store_get(THERE).is_some_and(|v| v == b"1");
        Ok(Ping {
            name: config["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(host_).to_string(),
            host: host_.to_string(),
            away_after: minutes * 60,
            response_time: config["response_time"].as_bool().unwrap_or(false),
            seen: Cell::new(there.then(host::now)),
            there: Cell::new(there),
            last: Cell::default(),
        })
    }

    /// Says nothing of a silent device (a phone may be out while it is added), but a name nobody
    /// knows is told when the source is new.
    fn describe(&self) -> Result<Described> {
        if host::store_get(THERE).is_none() {
            if !self.ask()?.known {
                return Err(Error::Unreachable(format!("{}: no device of this name on the network; give its IP address", self.host)));
            }
            host::store_set(THERE, Some(b"0"));
        }
        let mut devices = vec![device(PRESENCE, "sensor", &["sensor.presence@1"], self.name.clone())];
        if self.response_time {
            devices.push(device(RESPONSE, "sensor", &["generic.sensor@1"], format!("{} – temps de réponse", self.name)));
        }
        Ok(Described { model: "Appareil du réseau".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let pong = self.ask()?;
        let mut state = Map::new();
        state.insert("presence".into(), json!(self.presence(pong.present, host::now())));
        let mut out = vec![(PRESENCE.to_string(), state)];
        if self.response_time {
            let mut state = Map::new();
            state.insert("value".into(), pong.ms.map_or(Value::Null, |ms| json!((f64::from(ms) * 10.0).round() / 10.0)));
            state.insert("unit".into(), json!("ms"));
            out.push((RESPONSE.into(), state));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")))
    }

    fn diagnostic(&self) -> Result<Value> {
        let pong = self.last.get();
        Ok(json!({
            "there": self.there.get(),
            "silent_for_s": self.seen.get().map(|at| host::now() - at),
            "last": {"echo_ms": pong.ms, "present": pong.present, "name_known": pong.known},
        }))
    }
}

module!(Ping);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    const MANIFEST: &str = include_str!("../manifest.json");
    const PHONE: &str = "192.168.1.20";

    fn echo(ms: f32) -> host::Pong {
        host::Pong { ms: Some(ms), present: true, known: true }
    }

    fn silent() -> host::Pong {
        host::Pong { ms: None, present: false, known: true }
    }

    fn there(p: &Ping) -> bool {
        testing::check(p, MANIFEST)[PRESENCE]["presence"] == true
    }

    #[test]
    fn a_phone_is_away_only_after_a_while_of_silence() {
        testing::reset();
        testing::set_now(10_000);
        testing::pong(PHONE, echo(4.26));
        let p: Ping = testing::open(json!({"host": PHONE, "away_after": 3}), None);
        assert!(there(&p));
        testing::pong(PHONE, silent());
        testing::set_now(10_179);
        assert!(there(&p), "asleep: still there");
        testing::set_now(10_180);
        assert!(!there(&p));
        // Its Wi-Fi answers for it, without an echo.
        testing::pong(PHONE, host::Pong { ms: None, present: true, known: true });
        assert!(there(&p), "back at once");
    }

    #[test]
    fn a_restart_is_neither_an_arrival_nor_a_departure() {
        testing::reset();
        testing::set_now(10_000);
        testing::pong(PHONE, echo(3.0));
        let config = json!({"host": PHONE});
        assert!(there(&testing::open::<Ping>(config.clone(), None)));
        testing::pong(PHONE, silent());
        testing::set_now(50_000);
        let p: Ping = testing::open(config.clone(), None);
        assert!(there(&p), "it was there: its silence starts now");
        testing::set_now(50_300);
        assert!(!there(&p));
        assert!(!there(&testing::open::<Ping>(config, None)), "it was away: it stays so");
    }

    #[test]
    fn a_phone_out_of_the_home_can_be_added_but_not_an_unknown_name() {
        testing::reset();
        assert!(!there(&testing::open::<Ping>(json!({"host": PHONE}), None)));
        testing::reset();
        testing::pong("telefon", host::Pong::default());
        let p: Ping = testing::open(json!({"host": "telefon"}), None);
        assert!(matches!(p.describe(), Err(Error::Unreachable(_))));
        testing::pong("telefon", echo(2.0));
        assert!(there(&p));
        // Once added, its name disappears with it: away, not in error.
        testing::pong("telefon", host::Pong::default());
        assert!(p.describe().is_ok() && p.read().is_ok());
    }

    #[test]
    fn its_response_time_is_followed_when_asked() {
        testing::reset();
        testing::pong(PHONE, echo(4.26));
        let p: Ping = testing::open(json!({"host": PHONE, "response_time": true}), None);
        let names = |p: &Ping| p.describe().unwrap().devices.into_iter().map(|d| d.name).collect::<Vec<_>>();
        assert_eq!(names(&p), [PHONE, "192.168.1.20 – temps de réponse"]);
        assert_eq!(names(&testing::open(json!({"host": PHONE, "name": " NAS "}), None)), ["NAS"]);
        let s = testing::check(&p, MANIFEST);
        assert_eq!(s[RESPONSE]["value"], 4.3);
        assert_eq!(s[RESPONSE]["unit"], "ms");
        testing::pong(PHONE, silent());
        assert!(testing::check(&p, MANIFEST)[RESPONSE]["value"].is_null());
    }

    #[test]
    fn a_server_that_may_not_ping_is_an_error_not_an_absence() {
        testing::reset();
        let p: Ping = testing::open(json!({"host": PHONE}), None);
        testing::refuse_ping(Some("ping: not allowed on this server"));
        assert!(matches!(p.read(), Err(Error::Unreachable(_))));
    }

    #[test]
    fn only_a_device_of_the_local_network() {
        testing::reset();
        for bad in ["", "8.8.8.8", "192.168.1.20:80", "http://192.168.1.20", "fe80::1", "a b"] {
            assert!(Ping::open(json!({"host": bad}), None).is_err(), "{bad}");
        }
        assert!(Ping::open(json!({"host": PHONE, "away_after": 0}), None).is_err());
        assert!(Ping::open(json!({"host": "nas.home"}), None).is_ok());
    }
}
