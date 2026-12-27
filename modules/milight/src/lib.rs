//! Mi-Light, MiBoxer and LimitlessLED lamps through their Wi-Fi bridge (iBox 1 and 2, protocol 6),
//! on the local network.
//!
//! Datagrams to port 5987: a session is opened, then each order names a kind of remote and one of
//! its four zones, and is acknowledged by the bridge. The lamps never say how they are.

use breezone_module_sdk::{device, host, module, Described, Driver, Error, Found, Result, State, Value};
use lights::{Lamp, Wanted};
use std::cell::Cell;

const PORT: u16 = 5987;
const TIMEOUT_MS: u32 = 1500;
const TRIES: usize = 3;
/// The bridge closes a session that says nothing.
const SESSION_S: i64 = 20;
/// Between two orders, for the radio.
const PAUSE_MS: u32 = 60;
const WHITES: (i64, i64) = (2700, 6500);
const ZONES: u8 = 4;

const OPEN: [u8; 27] = [0x20, 0, 0, 0, 0x16, 0x02, 0x62, 0x3a, 0xd5, 0xed, 0xa3, 0x01, 0xae, 0x08, 0x2d, 0x46, 0x61, 0x41, 0xa7, 0xf6, 0xdc, 0xaf, 0xfe, 0xf7, 0, 0, 0x1e];

/// The remote a zone belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Colours and every white.
    Rgbcct,
    /// Colours and one white.
    Rgbw,
    /// Whites, by steps only.
    White,
    Dimmer,
}

impl Kind {
    fn of(text: &str) -> Option<Kind> {
        Some(match text {
            "rgbcct" => Kind::Rgbcct,
            "rgbw" => Kind::Rgbw,
            "white" => Kind::White,
            "dimmer" => Kind::Dimmer,
            _ => return None,
        })
    }

    fn remote(self) -> u8 {
        match self {
            Kind::Rgbcct => 0x08,
            Kind::Rgbw => 0x07,
            Kind::White => 0x01,
            Kind::Dimmer => 0x03,
        }
    }

    fn like(self) -> Lamp {
        let base = Lamp { brightness: Some(100), ..Lamp::default() };
        match self {
            Kind::Rgbcct => Lamp { colors: true, whites: Some(WHITES), kelvin: Some(4000), ..base },
            Kind::Rgbw => Lamp { colors: true, ..base },
            Kind::White => Lamp::default(),
            Kind::Dimmer => base,
        }
    }

    /// The orders that make what is asked: a lamp takes the others only once it is on.
    fn orders(self, w: &Wanted) -> Vec<[u8; 2]> {
        let (on, off) = match self {
            Kind::Rgbcct => ([4, 1], [4, 2]),
            Kind::Rgbw => ([3, 1], [3, 2]),
            Kind::White => ([1, 7], [1, 8]),
            Kind::Dimmer => ([4, 3], [4, 4]),
        };
        if !w.on {
            return vec![off];
        }
        let mut out = vec![on];
        let color = w.color.map(lights::hsv_of);
        match (self, color) {
            (Kind::Rgbcct, Some((h, s, _))) if s > 0.0 => out.extend([[1, wheel(h, 10)], [2, ((1.0 - s) * 100.0).round() as u8]]),
            // White is a colour without a hue.
            (Kind::Rgbcct, _) => {
                if let Some(k) = w.kelvin.or(color.map(|_| 5000)) {
                    let cold = (k - WHITES.0) as f64 / (WHITES.1 - WHITES.0) as f64;
                    out.push([5, (cold.clamp(0.0, 1.0) * 100.0).round() as u8]);
                }
            }
            (Kind::Rgbw, Some((h, s, _))) => out.push(if s > 0.0 { [1, wheel(h, 24)] } else { [3, 5] }),
            _ => {}
        }
        if let Some(b) = w.brightness {
            let place = match self {
                Kind::Rgbcct => Some(3),
                Kind::Rgbw => Some(2),
                Kind::Dimmer => Some(1),
                Kind::White => None,
            };
            out.extend(place.map(|p| [p, b as u8]));
        }
        out
    }
}

/// A hue on the wheel of the remote, which does not start at red.
fn wheel(hue: f64, shift: i64) -> u8 {
    (((hue / 360.0 * 255.0).ceil() as i64 + shift) % 256) as u8
}

pub struct MiLight {
    host: String,
    zones: Vec<(u8, Kind)>,
    socket: Cell<Option<u32>>,
    /// Its two numbers, and when it was last used.
    session: Cell<Option<(u8, u8, i64)>>,
    sequence: Cell<u8>,
}

fn reference(zone: u8) -> String {
    format!("zone:{zone}")
}

impl MiLight {
    fn exchange(&self, socket: u32, data: &[u8], wanted: impl Fn(&[u8]) -> bool) -> Result<Vec<u8>> {
        let mut last = Error::Unreachable("the bridge does not answer".into());
        for _ in 0..TRIES {
            host::send(socket, data)?;
            loop {
                match host::receive(socket, TIMEOUT_MS) {
                    Ok(a) if wanted(&a) => return Ok(a),
                    // The late answer to another order.
                    Ok(_) => {}
                    Err(e) => {
                        last = e;
                        break;
                    }
                }
            }
        }
        Err(last)
    }

    fn session(&self) -> Result<(u32, u8, u8)> {
        let now = host::now();
        if let (Some(s), Some((a, b, at))) = (self.socket.get(), self.session.get()) {
            if now - at < SESSION_S {
                return Ok((s, a, b));
            }
        }
        if let Some(s) = self.socket.take() {
            host::unsubscribe(s);
        }
        let s = host::udp(&format!("udp://{}:{PORT}", self.host))?;
        self.socket.set(Some(s));
        let a = self.exchange(s, &OPEN, |a| a.len() > 20 && a[0] == 0x28)?;
        self.session.set(Some((a[19], a[20], now)));
        Ok((s, a[19], a[20]))
    }

    fn order(&self, kind: Kind, zone: u8, [what, value]: [u8; 2]) -> Result<()> {
        let (socket, a, b) = self.session()?;
        let n = self.sequence.get().wrapping_add(1);
        self.sequence.set(n);
        let command = [0x31, 0, 0, kind.remote(), what, value, 0, 0, 0, zone, 0];
        let mut data = vec![0x80, 0, 0, 0, 0x11, a, b, 0, n, 0];
        data.extend(command);
        data.push(command.iter().fold(0u8, |sum, v| sum.wrapping_add(*v)));
        let said = self.exchange(socket, &data, |a| a.len() > 6 && a[0] == 0x88 && a[6] == n);
        match said {
            Ok(_) => {
                self.session.set(Some((a, b, host::now())));
                host::wait(PAUSE_MS);
                Ok(())
            }
            Err(e) => {
                self.session.set(None);
                Err(e)
            }
        }
    }
}

impl Driver for MiLight {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let zones: Vec<(u8, Kind)> = (1..=ZONES).filter_map(|n| Some((n, Kind::of(config[format!("zone{n}")].as_str()?)?))).collect();
        if zones.is_empty() {
            return Err(Error::Invalid("the lamps of a zone at least are expected".into()));
        }
        Ok(MiLight { host: lights::host_of(&config)?, zones, socket: Cell::default(), session: Cell::default(), sequence: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.session()?;
        let devices = self.zones.iter().map(|(n, _)| device(reference(*n), "light", &["light@1"], format!("Mi-Light zone {n}"))).collect();
        Ok(Described { model: "Mi-Light iBox".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        // Only to know the bridge is there.
        self.session()?;
        Ok(self.zones.iter().map(|(n, k)| (reference(*n), lights::remembered(&reference(*n), &k.like()).state())).collect())
    }

    fn act(&self, wanted: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let zone = self.zones.iter().find(|(n, _)| reference(*n) == wanted);
        let (Some((n, kind)), "light", "set") = (zone, trait_name, action) else {
            return Err(Error::Unsupported(format!("{wanted}: {trait_name}.{action}")));
        };
        let w = Wanted::of(params)?;
        for order in kind.orders(&w) {
            self.order(*kind, *n, order)?;
        }
        lights::remember(wanted, &lights::remembered(wanted, &kind.like()).after(&w));
        host::changed();
        Ok(())
    }

    fn identify(_host: &str, _announced: Option<&Value>) -> Option<Found> {
        None
    }
}

module!(MiLight);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::{json, testing};

    const MANIFEST: &str = include_str!("../manifest.json");

    fn bridge(q: &[u8]) -> Vec<Vec<u8>> {
        if q[0] == 0x20 {
            let mut a = vec![0x28, 0, 0, 0, 0x11];
            a.resize(22, 0);
            (a[19], a[20]) = (0x0a, 0x0b);
            return vec![a];
        }
        // The answer to an older order first.
        vec![vec![0x88, 0, 0, 0, 3, 0, q[8].wrapping_sub(1), 0], vec![0x88, 0, 0, 0, 3, 0, q[8], 0]]
    }

    fn start() -> MiLight {
        testing::reset();
        testing::set_now(1_798_000_000);
        testing::answer_sent(|_, q| bridge(q));
        testing::open(json!({"host": "192.168.1.68", "zone1": "rgbcct", "zone2": "", "zone3": "rgbw", "zone4": "white"}), None)
    }

    /// The orders sent: remote, what, value, zone.
    fn orders(me: &MiLight, reference: &str, v: Value) -> Vec<[u8; 4]> {
        let before = testing::sent().len();
        me.act(reference, "light", "set", v.as_object().unwrap()).unwrap();
        testing::sent()[before..].iter().filter(|(_, d)| d[0] == 0x80).map(|(_, d)| [d[13], d[14], d[15], d[19]]).collect()
    }

    #[test]
    fn zones() {
        let me = start();
        assert_eq!(testing::check(&me, MANIFEST).len(), 3);
        assert_eq!(orders(&me, "zone:1", json!({"color": "#ff0000", "brightness": 40})), [[8, 4, 1, 1], [8, 1, 10, 1], [8, 2, 0, 1], [8, 3, 40, 1]]);
        assert_eq!(orders(&me, "zone:1", json!({"color_temp": 6500})), [[8, 4, 1, 1], [8, 5, 100, 1]]);
        assert_eq!(orders(&me, "zone:3", json!({"color": "#ffffff"})), [[7, 3, 1, 3], [7, 3, 5, 3]]);
        assert_eq!(orders(&me, "zone:4", json!({"on": false})), [[1, 1, 8, 4]]);
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["zone:1"]["mode"], &s["zone:1"]["brightness"], &s["zone:1"]["color_temp"], &s["zone:4"]["on"]), (&json!("white"), &json!(40), &json!(6500), &json!(false)));
        let (_, last) = testing::sent().pop().unwrap();
        assert_eq!((last.len(), &last[..7], last[21]), (22, &[0x80, 0, 0, 0, 0x11, 0x0a, 0x0b][..], 0x31 + 1 + 1 + 8 + 4));
    }

    #[test]
    fn a_session_ends() {
        let me = start();
        me.read().unwrap();
        me.read().unwrap();
        assert_eq!(testing::sent().len(), 1);
        testing::set_now(1_798_000_000 + SESSION_S);
        me.read().unwrap();
        assert_eq!(testing::sent().len(), 2);
        testing::set_now(1_798_000_000 + 2 * SESSION_S);
        testing::answer_sent(|_, _| vec![]);
        assert!(me.read().is_err());
        assert!(MiLight::open(json!({"host": "192.168.1.68"}), None).is_err());
    }
}
