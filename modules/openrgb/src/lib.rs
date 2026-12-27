//! OpenRGB (the lights of a computer: motherboard, memory, graphics card, fans, keyboard, mouse),
//! through its server (« SDK Server », port 6742).
//!
//! Frames on TCP: `ORGB`, the device, the packet, the length, then the data, numbers with their low
//! byte first. A client that does not say its version gets the first format, which is enough here.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use lights::{Lamp, Rgb, Wanted};

const PORT: u16 = 6742;
const TIMEOUT_MS: u32 = 6000;
const MAX_FRAME: usize = 1 << 22;

const COUNT: u32 = 0;
const DATA: u32 = 1;
const NAME: u32 = 50;
const UPDATE_LEDS: u32 = 1050;
const CUSTOM_MODE: u32 = 1100;
const UPDATE_MODE: u32 = 1101;

pub struct OpenRgb {
    host: String,
    port: u16,
}

/// A mode of a device: its name, and all of it as the server wrote it.
#[derive(Debug, Clone, PartialEq)]
struct Mode {
    name: String,
    raw: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
struct Device {
    name: String,
    modes: Vec<Mode>,
    active: usize,
    colors: Vec<Rgb>,
}

/// What is left to read of a frame.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn u16(&mut self) -> Option<usize> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?).into())
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn text(&mut self) -> Option<String> {
        let n = self.u16()?;
        Some(String::from_utf8_lossy(self.take(n)?).trim_end_matches('\0').trim().to_string())
    }
}

fn parse(data: &[u8]) -> Option<Device> {
    let mut r = Reader(data);
    r.take(8)?;
    let name = r.text()?;
    // Description, version, serial number, place.
    for _ in 0..4 {
        r.text()?;
    }
    let count = r.u16()?;
    let active = r.u32()? as usize;
    let mut modes = vec![];
    for _ in 0..count {
        let from = r.0;
        let name = r.text()?;
        // Value, flags, speeds, colours, speed, direction, how it is coloured.
        r.take(4 * 9)?;
        let colors = r.u16()?;
        r.take(4 * colors)?;
        modes.push(Mode { name, raw: from[..from.len() - r.0.len()].to_vec() });
    }
    for _ in 0..r.u16()? {
        r.text()?;
        r.take(4 * 4)?;
        let matrix = r.u16()?;
        r.take(matrix)?;
    }
    for _ in 0..r.u16()? {
        r.text()?;
        r.take(4)?;
    }
    let count = r.u16()?;
    let colors = r.take(4 * count)?.chunks(4).map(|c| [c[0], c[1], c[2]]).collect();
    Some(Device { name, modes, active, colors })
}

fn frame(device: u32, packet: u32, data: &[u8]) -> Vec<u8> {
    let mut out = b"ORGB".to_vec();
    for n in [device, packet, data.len() as u32] {
        out.extend(n.to_le_bytes());
    }
    out.extend(data);
    out
}

/// A link for the time of a call.
struct Link(u32);

impl Drop for Link {
    fn drop(&mut self) {
        host::unsubscribe(self.0);
    }
}

impl Link {
    fn open(host_: &str, port: u16) -> Result<Link> {
        let link = Link(host::subscribe(&format!("tcp://{host_}:{port}"))?);
        link.send(0, NAME, b"Breezone\0")?;
        Ok(link)
    }

    fn send(&self, device: u32, packet: u32, data: &[u8]) -> Result<()> {
        host::send(self.0, &frame(device, packet, data))
    }

    fn ask(&self, device: u32, packet: u32, timeout_ms: u32) -> Result<Vec<u8>> {
        self.send(device, packet, &[])?;
        let mut data = vec![];
        loop {
            while data.len() >= 16 {
                let n = |i: usize| u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
                let (from, kind, len) = (n(4), n(8), n(12) as usize);
                if !data.starts_with(b"ORGB") || len > MAX_FRAME {
                    return Err(Error::Unsupported("not an OpenRGB server".into()));
                }
                if data.len() < 16 + len {
                    break;
                }
                let body = data.drain(..16 + len).skip(16).collect();
                // The server also says when its list changes.
                if (from, kind) == (device, packet) {
                    return Ok(body);
                }
            }
            data.extend(host::receive(self.0, timeout_ms)?);
        }
    }

    fn count(&self, timeout_ms: u32) -> Result<u32> {
        let n = self.ask(0, COUNT, timeout_ms)?;
        Reader(&n).u32().ok_or_else(|| Error::Unsupported("not an OpenRGB server".into()))
    }

    fn devices(&self) -> Result<Vec<(u32, String, Device)>> {
        let mut out: Vec<(u32, String, Device)> = vec![];
        for n in 0..self.count(TIMEOUT_MS)? {
            let Some(d) = parse(&self.ask(n, DATA, TIMEOUT_MS)?).filter(|d| !d.colors.is_empty()) else { continue };
            // Their order changes from one start to the next, not their names.
            let slug: String = d.name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<&str>>().join("-");
            let same = out.iter().filter(|(_, k, _)| *k == slug || k.starts_with(&format!("{slug}~"))).count();
            let key = if same == 0 { slug } else { format!("{slug}~{}", same + 1) };
            out.push((n, key, d));
        }
        Ok(out)
    }

    /// The same colour on the whole device.
    fn paint(&self, n: u32, leds: usize, c: Rgb) -> Result<()> {
        self.send(n, CUSTOM_MODE, &[])?;
        let mut data = ((6 + 4 * leds) as u32).to_le_bytes().to_vec();
        data.extend((leds as u16).to_le_bytes());
        for _ in 0..leds {
            data.extend([c[0], c[1], c[2], 0]);
        }
        self.send(n, UPDATE_LEDS, &data)
    }
}

fn lamp(d: &Device) -> Lamp {
    let mode = d.modes.get(d.active).map(|m| m.name.to_lowercase()).unwrap_or_default();
    // An effect of the device: its colours are not told.
    let painted = matches!(mode.as_str(), "" | "direct" | "custom" | "static");
    let (color, level) = d.colors.iter().find(|c| **c != [0; 3]).map_or(([255; 3], 0), |c| lights::split(*c));
    Lamp {
        on: mode != "off" && (!painted || level > 0),
        brightness: Some(if painted { level } else { 100 }),
        colors: true,
        color: (painted && level > 0 && lights::hsv_of(color).1 > 0.0).then_some(color),
        ..Lamp::default()
    }
}

impl Driver for OpenRgb {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        let port = match config["port"].as_str().map(str::trim).filter(|p| !p.is_empty()) {
            Some(p) => p.parse().map_err(|_| Error::Invalid(format!("{p}: not a port")))?,
            None => PORT,
        };
        Ok(OpenRgb { host: lights::host_of(&config)?, port })
    }

    fn describe(&self) -> Result<Described> {
        let mut devices = vec![];
        for (_, key, d) in Link::open(&self.host, self.port)?.devices()? {
            devices.push(device(format!("light:{key}"), "light", &["light@1"], d.name.clone()));
            devices.push(device(format!("mode:{key}"), "generic.select", &["generic.select@1"], format!("{} effet", d.name)));
        }
        Ok(Described { model: "OpenRGB".into(), firmware: None, identity: None, devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let mut out = vec![];
        for (_, key, d) in Link::open(&self.host, self.port)?.devices()? {
            out.push((format!("light:{key}"), lamp(&d).state()));
            let mut s = State::new();
            s.insert("value".into(), json!(d.modes.get(d.active).map(|m| m.name.as_str()).unwrap_or_default()));
            s.insert("options".into(), d.modes.iter().map(|m| json!(m.name)).collect());
            out.push((format!("mode:{key}"), s));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let (kind, key) = reference.split_once(':').unwrap_or_default();
        if !matches!((kind, trait_name, action), ("light", "light", "set") | ("mode", "generic.select", "set")) {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let link = Link::open(&self.host, self.port)?;
        let (n, _, d) = link.devices()?.into_iter().find(|(_, k, _)| k == key).ok_or_else(|| Error::Unreachable("this device is not there any more".into()))?;
        if kind == "mode" {
            let wanted = params.get("value").and_then(Value::as_str).unwrap_or_default();
            let (i, mode) = d.modes.iter().enumerate().find(|(_, m)| m.name == wanted).ok_or_else(|| Error::Invalid(format!("no effect named {wanted}")))?;
            let mut data = ((8 + mode.raw.len()) as u32).to_le_bytes().to_vec();
            data.extend((i as u32).to_le_bytes());
            data.extend(&mode.raw);
            link.send(n, UPDATE_MODE, &data)?;
        } else {
            let w = Wanted::of(params)?;
            let now = lamp(&d);
            // Already on, it goes on with its effect: a colour would stop it.
            if now.on && w.on && w.brightness.is_none() && w.color.is_none() && w.kelvin.is_none() {
                return Ok(());
            }
            // Off, a device does not remember its colour: Breezone does.
            let from = if now.on { now } else { lights::remembered(key, &Lamp { brightness: Some(100), ..now }) };
            let after = from.after(&w);
            if after.on {
                lights::remember(key, &after);
            } else if from.on {
                lights::remember(key, &from);
            }
            let c = if after.on { lights::at(after.color.unwrap_or([255; 3]), after.brightness.unwrap_or(100)) } else { [0; 3] };
            link.paint(n, d.colors.len(), c)?;
        }
        // What was sent leaves before the link is closed.
        link.count(TIMEOUT_MS)?;
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let n = Link::open(host_, PORT).ok()?.count(2500).ok()?;
        Some(Found { model: "OpenRGB".into(), note: Some(format!("{n} appareils")), ..Found::default() })
    }
}

module!(OpenRgb);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    const MANIFEST: &str = include_str!("../manifest.json");

    fn text(s: &str) -> Vec<u8> {
        let mut out = (s.len() as u16 + 1).to_le_bytes().to_vec();
        out.extend(s.as_bytes());
        out.push(0);
        out
    }

    fn mode(name: &str, colors: u16) -> Vec<u8> {
        let mut out = text(name);
        out.extend([7; 36]);
        out.extend(colors.to_le_bytes());
        out.extend(vec![9; 4 * usize::from(colors)]);
        out
    }

    fn controller(name: &str, active: u32, colors: &[Rgb]) -> Vec<u8> {
        let mut out = vec![0; 8];
        [name, "carte", "1.0", "", "HID"].iter().for_each(|t| out.extend(text(t)));
        out.extend(3u16.to_le_bytes());
        out.extend(active.to_le_bytes());
        out.extend([mode("Direct", 0), mode("Rainbow", 0), mode("Breathing", 1)].concat());
        // A zone in a matrix, and its LEDs.
        out.extend(1u16.to_le_bytes());
        out.extend(text("Zone"));
        out.extend([0; 16]);
        out.extend(16u16.to_le_bytes());
        out.extend([0; 16]);
        out.extend((colors.len() as u16).to_le_bytes());
        colors.iter().for_each(|_| out.extend([text("LED"), vec![0; 4]].concat()));
        out.extend((colors.len() as u16).to_le_bytes());
        colors.iter().for_each(|c| out.extend([c[0], c[1], c[2], 0]));
        out
    }

    fn start(first: Rgb) -> OpenRgb {
        testing::reset();
        testing::answer_sent(move |_, q| {
            let n = |i: usize| u32::from_le_bytes(q[i..i + 4].try_into().unwrap());
            let body = match (n(8), n(4)) {
                (COUNT, _) => 2u32.to_le_bytes().to_vec(),
                (DATA, 0) => controller("ASUS Aura", 0, &[[0; 3], first]),
                (DATA, _) => controller("ASUS Aura", 1, &[[1, 2, 3]]),
                _ => return vec![],
            };
            let whole = frame(n(4), n(8), &body);
            // Another message first, and the answer in two pieces.
            vec![frame(0, 100, &[]), whole[..10].to_vec(), whole[10..].to_vec()]
        });
        testing::open(json!({"host": "192.168.1.66"}), None)
    }

    fn last(packet: u32) -> Vec<u8> {
        testing::sent().into_iter().rev().find(|(_, d)| d[8..12] == packet.to_le_bytes()).map(|(_, d)| d).unwrap()
    }

    #[test]
    fn the_lights_of_a_computer() {
        let me = start([0, 128, 0]);
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["light:asus-aura"]["color"], &s["light:asus-aura"]["brightness"]), (&json!("#00ff00"), &json!(50)));
        assert_eq!((&s["mode:asus-aura~2"]["value"], &s["light:asus-aura~2"]["mode"], &s["light:asus-aura~2"]["on"]), (&json!("Rainbow"), &json!("white"), &json!(true)));
        assert!(OpenRgb::identify("192.168.1.66", None).is_some());
    }

    #[test]
    fn orders() {
        let me = start([0, 128, 0]);
        let set = |r: &str, t: &str, v: Value| me.act(r, t, "set", v.as_object().unwrap()).unwrap();
        set("light:asus-aura", "light", json!({"color": "#ff0000", "brightness": 100}));
        assert_eq!(last(UPDATE_LEDS), frame(0, UPDATE_LEDS, &[14, 0, 0, 0, 2, 0, 255, 0, 0, 0, 255, 0, 0, 0]));
        let painted = || testing::sent().iter().filter(|(_, d)| d[8..12] == UPDATE_LEDS.to_le_bytes()).count();
        let before = painted();
        set("light:asus-aura~2", "light", json!({"on": true}));
        assert_eq!(painted(), before, "its effect goes on");
        set("mode:asus-aura~2", "generic.select", json!({"value": "Breathing"}));
        let sent = last(UPDATE_MODE);
        assert_eq!((sent[4], &sent[20..24], &sent[24..]), (1, &[2, 0, 0, 0][..], &mode("Breathing", 1)[..]));
        set("light:asus-aura", "light", json!({"on": false}));
        assert_eq!(last(UPDATE_LEDS)[22..], [0; 8]);
    }

    #[test]
    fn a_colour_comes_back() {
        let me = start([0; 3]);
        lights::remember("asus-aura", &Lamp { on: true, brightness: Some(100), color: Some([0, 0, 255]), ..Lamp::default() });
        me.act("light:asus-aura", "light", "set", json!({"on": true}).as_object().unwrap()).unwrap();
        assert_eq!(last(UPDATE_LEDS)[22..26], [0, 0, 255, 0]);
        assert_eq!(parse(&[1, 2, 3]), None);
    }
}
