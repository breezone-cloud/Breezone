//! Lamps on a DMX line, through an Art-Net node (stage lights, LED drivers, dimmers).
//!
//! DMX tells nothing back: a lamp is its first channel and what its channels are. Breezone keeps
//! what it asked, and writes the whole line again at each read, as a DMX line wants it.

use breezone_module_sdk::{device, host, module, Described, Driver, Error, Found, Result, State, Value};
use lights::{Lamp, Wanted};
use std::cell::Cell;
use std::collections::BTreeMap;

const PORT: u16 = 6454;
const CHANNELS: usize = 512;
const WHITES: (i64, i64) = (2700, 6500);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Switch,
    Dimmer,
    /// A warm white, a cold white.
    Whites,
    Rgb,
    Rgbw,
}

impl Kind {
    fn of(text: &str) -> Option<Kind> {
        Some(match text.to_lowercase().as_str() {
            "relais" | "relay" | "relé" | "switch" => Kind::Switch,
            "" | "variateur" | "dimmer" | "regulador" => Kind::Dimmer,
            "blancs" | "whites" | "blancos" | "cct" => Kind::Whites,
            "rgb" | "rvb" => Kind::Rgb,
            "rgbw" | "rvbb" => Kind::Rgbw,
            _ => return None,
        })
    }

    fn width(self) -> usize {
        match self {
            Kind::Switch | Kind::Dimmer => 1,
            Kind::Whites => 2,
            Kind::Rgb => 3,
            Kind::Rgbw => 4,
        }
    }

    /// What such a lamp can do, before anything was asked.
    fn like(self) -> Lamp {
        let base = Lamp { brightness: Some(100), ..Lamp::default() };
        match self {
            Kind::Switch => Lamp::default(),
            Kind::Dimmer => base,
            Kind::Whites => Lamp { whites: Some(WHITES), kelvin: Some(4000), ..base },
            Kind::Rgb | Kind::Rgbw => Lamp { colors: true, ..base },
        }
    }

    fn channels(self, l: &Lamp) -> Vec<u8> {
        if !l.on {
            return vec![0; self.width()];
        }
        let percent = l.brightness.unwrap_or(100).max(1);
        let level = lights::share(percent, 255.0) as u8;
        match (self, l.color) {
            (Kind::Switch, _) => vec![255],
            (Kind::Dimmer, _) => vec![level],
            (Kind::Whites, _) => {
                let cold = (l.kelvin.unwrap_or(4000) - WHITES.0) as f64 / (WHITES.1 - WHITES.0) as f64;
                [1.0 - cold, cold].map(|part| (part.clamp(0.0, 1.0) * f64::from(level)).round() as u8).to_vec()
            }
            (Kind::Rgbw, None | Some([255, 255, 255])) => vec![0, 0, 0, level],
            (kind, c) => {
                let mut out = lights::at(c.unwrap_or([255; 3]), percent).to_vec();
                out.resize(kind.width(), 0);
                out
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Fixture {
    name: String,
    universe: u16,
    /// From 1.
    first: usize,
    kind: Kind,
}

impl Fixture {
    /// Where it is on the line: it keeps its place in Breezone when its name changes.
    fn reference(&self) -> String {
        format!("light:{}:{}", self.universe, self.first)
    }
}

/// « Name ; channel ; kind ; universe », one on each line.
fn fixtures(text: &str) -> Result<Vec<Fixture>> {
    let mut out: Vec<Fixture> = vec![];
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let wrong = |why: &str| Error::Invalid(format!("« {line} »: {why}"));
        let f: Vec<&str> = line.split(';').map(str::trim).collect();
        let first: usize = f.get(1).and_then(|c| c.parse().ok()).ok_or_else(|| wrong("a name, then the first channel, are expected (« Salon ; 1 ; rgb »)"))?;
        let kind = Kind::of(f.get(2).copied().unwrap_or_default()).ok_or_else(|| wrong("the kind is relay, dimmer, whites, rgb or rgbw"))?;
        let universe = match f.get(3).filter(|u| !u.is_empty()) {
            Some(u) => u.parse().ok().filter(|u| *u < 1 << 15).ok_or_else(|| wrong("the universe is a number from 0 to 32767"))?,
            None => 0,
        };
        if first == 0 || first + kind.width() - 1 > CHANNELS {
            return Err(wrong("the channels go from 1 to 512"));
        }
        let new = Fixture { name: f[0].to_string(), universe, first, kind };
        if let Some(o) = out.iter().find(|o| o.universe == universe && o.first < first + kind.width() && first < o.first + o.kind.width()) {
            return Err(wrong(&format!("its channels are those of « {} »", o.name)));
        }
        out.push(new);
    }
    if out.is_empty() {
        return Err(Error::Invalid("a lamp at least is expected".into()));
    }
    Ok(out)
}

/// The frame that writes a line: its channels up to the last one that is used.
fn frame(universe: u16, sequence: u8, channels: &[u8]) -> Vec<u8> {
    let mut out = b"Art-Net\0".to_vec();
    let [low, high] = universe.to_le_bytes();
    // ArtDmx, version 14.
    out.extend([0x00, 0x50, 0, 14, sequence, 0, low, high]);
    let len = channels.len().next_multiple_of(2).max(2);
    out.extend((len as u16).to_be_bytes());
    out.extend(channels);
    out.resize(18 + len, 0);
    out
}

pub struct ArtNet {
    host: String,
    fixtures: Vec<Fixture>,
    socket: Cell<Option<u32>>,
    sequence: Cell<u8>,
}

impl ArtNet {
    fn lamp(f: &Fixture) -> Lamp {
        lights::remembered(&f.reference(), &f.kind.like())
    }

    fn write(&self) -> Result<()> {
        let mut lines: BTreeMap<u16, Vec<u8>> = BTreeMap::new();
        for f in &self.fixtures {
            let line = lines.entry(f.universe).or_default();
            let end = f.first - 1 + f.kind.width();
            line.resize(line.len().max(end), 0);
            line[f.first - 1..end].copy_from_slice(&f.kind.channels(&Self::lamp(f)));
        }
        let socket = match self.socket.get() {
            Some(s) => s,
            None => host::udp(&format!("udp://{}:{PORT}", self.host))?,
        };
        self.socket.set(Some(socket));
        for (universe, channels) in lines {
            // 0 would say the frames are not counted.
            let n = self.sequence.get() % 255 + 1;
            self.sequence.set(n);
            host::send(socket, &frame(universe, n, &channels)).inspect_err(|_| self.socket.set(None))?;
        }
        Ok(())
    }
}

impl Driver for ArtNet {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(ArtNet { host: lights::host_of(&config)?, fixtures: fixtures(config["lamps"].as_str().unwrap_or_default())?, socket: Cell::default(), sequence: Cell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let devices = self.fixtures.iter().map(|f| device(f.reference(), "light", &["light@1"], f.name.clone())).collect();
        Ok(Described { model: "Art-Net".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.write()?;
        Ok(self.fixtures.iter().map(|f| (f.reference(), Self::lamp(f).state())).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let fixture = self.fixtures.iter().find(|f| f.reference() == reference);
        let (Some(f), "light", "set") = (fixture, trait_name, action) else {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        };
        lights::remember(reference, &Self::lamp(f).after(&Wanted::of(params)?));
        self.write()?;
        host::changed();
        Ok(())
    }

    fn identify(_host: &str, _announced: Option<&Value>) -> Option<Found> {
        None
    }
}

module!(ArtNet);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::{json, testing};

    const MANIFEST: &str = include_str!("../manifest.json");

    #[test]
    fn a_line() {
        testing::reset();
        let me: ArtNet = testing::open(json!({"host": "192.168.1.67", "lamps": "Scène ; 1 ; rgbw\nSalle ; 5 ; variateur\n\n# réserve\nBar ; 1 ; blancs ; 1"}), None);
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["light:0:1"]["on"], &s["light:1:1"]["color_temp"], testing::sent().len()), (&json!(false), &json!(4000), 2));
        let set = |r: &str, v: Value| {
            me.act(r, "light", "set", v.as_object().unwrap()).unwrap();
            let sent = testing::sent();
            let line = |u: u8| sent.iter().rev().find(|(_, d)| d[14] == u).map(|(_, d)| d[18..].to_vec()).unwrap();
            (line(0), line(1))
        };
        assert_eq!(set("light:0:1", json!({"color": "#ff0000", "brightness": 50})).0, [128, 0, 0, 0, 0, 0], "an even count of channels");
        assert_eq!(set("light:0:5", json!({"on": true})).0, [128, 0, 0, 0, 255, 0]);
        assert_eq!(set("light:0:1", json!({"color": "#ffffff", "brightness": 100})).0, [0, 0, 0, 255, 255, 0]);
        assert_eq!(set("light:1:1", json!({"color_temp": 2700, "brightness": 100})).1, [255, 0]);
        assert_eq!(set("light:0:1", json!({"on": false})).0, [0, 0, 0, 0, 255, 0]);
        assert_eq!(testing::subscribed(), ["udp://192.168.1.67:6454"]);
    }

    #[test]
    fn frames() {
        assert_eq!(frame(258, 3, &[1, 2, 3]), [&b"Art-Net\0"[..], &[0, 0x50, 0, 14, 3, 0, 2, 1, 0, 4, 1, 2, 3, 0]].concat());
    }

    #[test]
    fn what_was_typed() {
        for wrong in ["", "Salon", "Salon ; 0", "Salon ; 510 ; rgbw", "Salon ; 1 ; laser", "A ; 1 ; rgb\nB ; 3"] {
            assert!(matches!(fixtures(wrong), Err(Error::Invalid(_))), "{wrong}");
        }
        assert_eq!(fixtures("A;1;RGB\nB;4;relay").unwrap()[1].kind, Kind::Switch);
    }
}
