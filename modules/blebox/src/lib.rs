//! BleBox devices on the local network: dimmerBox, wLightBox and wLightBoxS lamps, switchBox
//! relays and shutterBox shutters.
//!
//! `GET /api/device/state` (`/info` on the latest) names the device; each family has its own
//! addresses. A wLightBox gives its channels in one text (`rgbw.desiredColor`, two hexadecimal
//! digits each), read by `rgbw.colorMode`; `--` leaves a channel as it is.

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use lights::{Lamp, Rgb, Wanted};
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5000;
/// The whites of its two-channel strips, K: from all warm to all cold.
const WHITES: (i64, i64) = (2700, 6500);

/// How the channels of a wLightBox are wired.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Wiring {
    /// Red, green, blue, and a white when `white`.
    Color { white: bool },
    /// Red, green, blue, warm white, cold white.
    ColorAndWhites,
    /// A strip of one colour on each channel.
    Single,
    /// A strip of two whites on each pair of channels.
    Whites,
}

struct Info {
    id: String,
    name: String,
    kind: String,
    product: String,
    firmware: Option<String>,
}

pub struct BleBox {
    host: String,
    info: RefCell<Option<Info>>,
}

fn channels(text: &str) -> Vec<u8> {
    (0..text.len() / 2).filter_map(|i| u8::from_str_radix(text.get(2 * i..2 * i + 2)?, 16).ok()).collect()
}

fn text_of(channels: &[Option<u8>]) -> String {
    channels.iter().map(|c| c.map_or("--".to_string(), |v| format!("{v:02x}"))).collect()
}

/// The two whites (warm, cold) that make a temperature, at full brightness.
fn mixed(kelvin: i64) -> (f64, f64) {
    let (warmest, coldest) = (lights::mireds(WHITES.0) as f64, lights::mireds(WHITES.1) as f64);
    let warm = ((lights::mireds(kelvin) as f64 - coldest) / (warmest - coldest)).clamp(0.0, 1.0);
    ((2.0 * warm).min(1.0), (2.0 * (1.0 - warm)).min(1.0))
}

fn kelvin_of(warm: u8, cold: u8) -> i64 {
    let (w, c) = (f64::from(warm), f64::from(cold));
    let part = if w + c == 0.0 {
        0.5
    } else if w >= c {
        1.0 - c / w / 2.0
    } else {
        w / c / 2.0
    };
    let (warmest, coldest) = (lights::mireds(WHITES.0) as f64, lights::mireds(WHITES.1) as f64);
    lights::mireds((coldest + part * (warmest - coldest)).round() as i64)
}

impl Wiring {
    fn of(state: &Value, count: usize) -> Wiring {
        match state["colorMode"].as_u64() {
            Some(1 | 4) => Wiring::Color { white: true },
            Some(2) => Wiring::Color { white: false },
            Some(3) => Wiring::Single,
            Some(5 | 6) => Wiring::Whites,
            Some(7) => Wiring::ColorAndWhites,
            // The first ones do not say.
            _ if count <= 1 => Wiring::Single,
            _ => Wiring::Color { white: count >= 4 },
        }
    }

    /// The lamps on these channels: where each starts, and how many it takes.
    fn lamps(self, count: usize, mode: Option<u64>) -> Vec<(usize, usize)> {
        match self {
            Wiring::Color { white } => vec![(0, if white { 4 } else { 3 })],
            Wiring::ColorAndWhites => vec![(0, 5)],
            Wiring::Single => (0..count).map(|i| (i, 1)).collect(),
            Wiring::Whites => (0..if mode == Some(6) { 2 } else { 1 }).map(|i| (2 * i, 2)).collect(),
        }
    }

    fn lamp(self, c: &[u8]) -> Lamp {
        let at = |i: usize| c.get(i).copied().unwrap_or(0);
        let brightest = f64::from(c.iter().copied().max().unwrap_or(0));
        let color: Rgb = [at(0), at(1), at(2)];
        let base = Lamp { on: brightest > 0.0, brightness: Some(lights::percent(brightest, 255.0)), ..Lamp::default() };
        let shown = (color != [0; 3]).then(|| lights::split(color).0);
        match self {
            Wiring::Single => base,
            Wiring::Whites => Lamp { whites: Some(WHITES), kelvin: Some(kelvin_of(at(0), at(1))), ..base },
            Wiring::Color { .. } => Lamp { colors: true, color: shown, ..base },
            Wiring::ColorAndWhites => Lamp { colors: true, color: shown, whites: Some(WHITES), kelvin: Some(kelvin_of(at(3), at(4))), ..base },
        }
    }

    /// The channels that show this lamp.
    fn shown(self, lamp: &Lamp) -> Vec<u8> {
        if !lamp.on {
            return vec![0; if self == Wiring::Single { 1 } else { self.width() }];
        }
        let percent = lamp.brightness.unwrap_or(100).max(1);
        let level = lights::share(percent, 255.0) as u8;
        let pair = |k: Option<i64>| {
            let (warm, cold) = mixed(k.unwrap_or(4000));
            [warm, cold].map(|v| (v * f64::from(level)).round() as u8)
        };
        match (self, lamp.color) {
            (Wiring::Single, _) => vec![level],
            (Wiring::Whites, _) => pair(lamp.kelvin).to_vec(),
            // White is better on the channel made for it.
            (Wiring::Color { white: true }, None | Some([255, 255, 255])) => vec![0, 0, 0, level],
            (Wiring::Color { white }, c) => {
                let mut out = lights::at(c.unwrap_or([255; 3]), percent).to_vec();
                out.extend(white.then_some(0));
                out
            }
            (Wiring::ColorAndWhites, None) => [&[0; 3][..], &pair(lamp.kelvin)].concat(),
            (Wiring::ColorAndWhites, Some(c)) => [&lights::at(c, percent)[..], &[0, 0]].concat(),
        }
    }

    fn width(self) -> usize {
        match self {
            Wiring::Single => 1,
            Wiring::Whites => 2,
            Wiring::Color { white: false } => 3,
            Wiring::Color { white: true } => 4,
            Wiring::ColorAndWhites => 5,
        }
    }
}

fn get(host_: &str, path: &str, timeout_ms: u32) -> Result<Option<Value>> {
    let a = host::request("GET", &format!("http://{host_}{path}"), &[], None, timeout_ms)?;
    match a.status {
        200..=299 => a.json().map(Some),
        404 | 405 => Ok(None),
        s => Err(Error::Unreachable(format!("BleBox: HTTP {s}"))),
    }
}

fn info(host_: &str, timeout_ms: u32) -> Result<Info> {
    let v = match get(host_, "/api/device/state", timeout_ms)? {
        Some(v) => Some(v),
        None => get(host_, "/info", timeout_ms)?,
    };
    let v = v.unwrap_or_default();
    let d = if v["device"].is_object() { &v["device"] } else { &v };
    let text = |k: &str| d[k].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
    let (Some(id), Some(kind)) = (text("id"), text("type")) else {
        return Err(Error::Unsupported("not a BleBox device".into()));
    };
    let product = text("product").unwrap_or_else(|| kind.clone());
    Ok(Info { id, name: text("deviceName").unwrap_or_else(|| product.clone()), kind, product, firmware: text("fv") })
}

impl BleBox {
    /// The first of these addresses this version of the device has.
    fn state(&self, paths: &[&str]) -> Result<Value> {
        for path in paths {
            if let Some(v) = get(&self.host, path, TIMEOUT_MS)? {
                return Ok(v);
            }
        }
        Err(Error::Unsupported("this BleBox does not give its state".into()))
    }

    /// The state of a strip, and the name it goes by in its address.
    fn strip(&self) -> Result<(&'static str, Value)> {
        let v = self.state(&["/api/rgbw/extended/state", "/api/rgbw/state", "/api/light/state", "/api/device/state"])?;
        let key = if v["rgbw"].is_object() { "rgbw" } else { "light" };
        Ok((key, v[key].clone()))
    }

    fn relays(&self) -> Result<Vec<(i64, Option<String>, bool)>> {
        let v = self.state(&["/state/extended", "/api/relay/extended/state", "/api/relay/state"])?;
        let list = v["relays"].as_array().or_else(|| v.as_array()).cloned().unwrap_or_default();
        Ok(list
            .iter()
            .filter_map(|r| Some((r["relay"].as_i64()?, r["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string), r["state"].as_i64()? == 1)))
            .collect())
    }

    fn all(&self) -> Result<(Info, Vec<(DeviceInfo, State)>)> {
        let i = info(&self.host, TIMEOUT_MS)?;
        let mut out = vec![];
        match i.kind.as_str() {
            "dimmerBox" => {
                let v = self.state(&["/api/dimmer/state"])?;
                let level = v["dimmer"]["desiredBrightness"].as_f64().unwrap_or(0.0);
                let lamp = Lamp { on: level > 0.0, brightness: Some(lights::percent(level, 255.0)), ..Lamp::default() };
                out.push((device("light", "light", &["light@1"], i.name.clone()), lamp.state()));
            }
            "wLightBox" | "wLightBoxS" => {
                let (_, s) = self.strip()?;
                let c = channels(s["desiredColor"].as_str().unwrap_or_default());
                let wiring = Wiring::of(&s, if i.product == "wLightBoxS" { 1 } else { c.len() });
                let lamps = wiring.lamps(c.len(), s["colorMode"].as_u64());
                for (n, (from, width)) in lamps.iter().enumerate() {
                    let name = if lamps.len() > 1 { format!("{} {}", i.name, n + 1) } else { i.name.clone() };
                    let mut lamp = wiring.lamp(c.get(*from..from + width).unwrap_or_default());
                    // An effect plays though its channels are at zero.
                    lamp.on |= s["effectID"].as_i64().is_some_and(|e| e > 0);
                    out.push((device(format!("light:{n}"), "light", &["light@1"], name), lamp.state()));
                }
                if let Some(names) = s["effectsNames"].as_object().filter(|n| !n.is_empty()) {
                    let current = names.get(&s["effectID"].as_i64().unwrap_or(0).to_string()).cloned().unwrap_or(json!(""));
                    let mut e = State::new();
                    e.insert("value".into(), current);
                    e.insert("options".into(), names.values().cloned().collect());
                    out.push((device("effect", "generic.select", &["generic.select@1"], format!("{} effet", i.name)), e));
                }
            }
            kind if kind.starts_with("switchBox") => {
                let relays = self.relays()?;
                for (n, name, on) in &relays {
                    let name = name.clone().unwrap_or_else(|| if relays.len() > 1 { format!("{} {}", i.name, n + 1) } else { i.name.clone() });
                    let mut s = State::new();
                    s.insert("on".into(), json!(on));
                    out.push((device(format!("relay:{n}"), "switch.relay", &["switch.relay@1"], name), s));
                }
            }
            "shutterBox" => {
                let v = self.state(&["/api/shutter/extended/state", "/api/shutter/state"])?;
                let s = &v["shutter"];
                // 0 is open there; below zero, the shutter does not know where it is.
                let open = |k: &str| s[k]["position"].as_i64().or_else(|| s[k].as_i64()).filter(|p| (0..=100).contains(p)).map(|p| 100 - p);
                let target = open("desiredPos");
                let mut st = State::new();
                st.insert("position".into(), json!(open("currentPos").or(target).unwrap_or(0)));
                if let Some(t) = target {
                    st.insert("target".into(), json!(t));
                }
                let moving = match s["state"].as_i64() {
                    Some(0) => "closing",
                    Some(1) => "opening",
                    _ => "stopped",
                };
                st.insert("moving".into(), json!(moving));
                st.insert("stoppable".into(), json!(true));
                out.push((device("shutter", "cover.position", &["cover.position@1"], i.name.clone()), st));
            }
            other => return Err(Error::Unsupported(format!("BleBox {other}: not a lamp, a relay or a shutter"))),
        }
        Ok((i, out))
    }

    fn post(&self, path: &str, body: &Value) -> Result<()> {
        let a = host::request("POST", &format!("http://{}{path}", self.host), &[("Content-Type", "application/json")], Some(body.to_string().as_bytes()), TIMEOUT_MS)?;
        if (200..300).contains(&a.status) {
            Ok(())
        } else {
            Err(Error::Invalid(format!("BleBox: HTTP {}", a.status)))
        }
    }

    fn go(&self, path: &str) -> Result<()> {
        self.state(&[path]).map(|_| ())
    }

    fn set_strip(&self, n: usize, w: &Wanted) -> Result<()> {
        let (key, s) = self.strip()?;
        let single = self.info.borrow().as_ref().is_some_and(|i| i.product == "wLightBoxS");
        let now = channels(s["desiredColor"].as_str().unwrap_or_default());
        let wiring = Wiring::of(&s, if single { 1 } else { now.len() });
        let (from, width) = *wiring.lamps(now.len(), s["colorMode"].as_u64()).get(n).ok_or_else(|| Error::Invalid("no such lamp".into()))?;
        let mut lamp = wiring.lamp(now.get(from..from + width).unwrap_or_default());
        if !lamp.on {
            // Its last colour, when it says it.
            let last = channels(s["lastOnColor"].as_str().unwrap_or_default());
            if let Some(c) = last.get(from..from + width).filter(|c| c.iter().any(|v| *v > 0)) {
                lamp = wiring.lamp(c);
            }
        }
        let shown = wiring.shown(&lamp.after(w));
        let mut all = vec![None; now.len().max(from + width)];
        for (i, v) in shown.into_iter().enumerate() {
            all[from + i] = Some(v);
        }
        self.post(&format!("/api/{key}/set"), &json!({ key: {"desiredColor": text_of(&all)} }))
    }
}

impl Driver for BleBox {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(BleBox { host: lights::host_of(&config)?, info: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let (i, all) = self.all()?;
        let described = Described {
            model: format!("BleBox {}", i.product),
            firmware: i.firmware.clone(),
            identity: Some(format!("blebox-{}", i.id.to_lowercase())),
            devices: all.into_iter().map(|(d, _)| d).collect(),
        };
        *self.info.borrow_mut() = Some(i);
        Ok(described)
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let (i, all) = self.all()?;
        *self.info.borrow_mut() = Some(i);
        Ok(all.into_iter().map(|(d, s)| (d.reference, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference.split_once(':').unwrap_or((reference, "0")), trait_name, action) {
            (("light", n), "light", "set") => {
                let w = Wanted::of(params)?;
                if self.info.borrow().is_none() {
                    *self.info.borrow_mut() = Some(info(&self.host, TIMEOUT_MS)?);
                }
                if self.info.borrow().as_ref().is_some_and(|i| i.kind == "dimmerBox") {
                    let level = match (w.on, w.brightness) {
                        (false, _) => 0,
                        (true, Some(b)) => lights::share(b, 255.0),
                        (true, None) => {
                            let now = self.state(&["/api/dimmer/state"])?["dimmer"]["desiredBrightness"].as_i64().unwrap_or(0);
                            if now > 0 {
                                now
                            } else {
                                255
                            }
                        }
                    };
                    self.post("/api/dimmer/set", &json!({"dimmer": {"desiredBrightness": level}}))?;
                } else {
                    self.set_strip(n.parse().unwrap_or(0), &w)?;
                }
            }
            (("effect", _), "generic.select", "set") => {
                let wanted = params.get("value").and_then(Value::as_str).unwrap_or_default();
                let (_, s) = self.strip()?;
                let id = s["effectsNames"].as_object().and_then(|n| n.iter().find(|(_, v)| *v == wanted)).map(|(id, _)| id.clone());
                let id = id.filter(|i| i.parse::<u32>().is_ok()).ok_or_else(|| Error::Invalid(format!("no effect named {wanted}")))?;
                self.go(&format!("/s/x/{id}"))?;
            }
            (("relay", n), "switch.relay", "set") => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is needed".into()))?;
                let n: u8 = n.parse().map_err(|_| Error::Invalid("no such relay".into()))?;
                // The boxes with one relay do not number it.
                if self.relays()?.len() > 1 {
                    self.go(&format!("/s/{n}/{}", u8::from(on)))?;
                } else {
                    self.go(&format!("/s/{}", u8::from(on)))?;
                }
            }
            (("shutter", _), "cover.position", "stop") => self.go("/s/s")?,
            (("shutter", _), "cover.position", "set") => {
                let open = params.get("position").and_then(Value::as_i64).ok_or_else(|| Error::Invalid("position is needed".into()))?;
                match open.clamp(0, 100) {
                    // The ends work even before the shutter was calibrated.
                    0 => self.go("/s/d")?,
                    100 => self.go("/s/u")?,
                    p => self.go(&format!("/s/p/{}", 100 - p))?,
                }
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let i = info(host_, 2500).ok()?;
        matches!(i.kind.as_str(), "dimmerBox" | "wLightBox" | "wLightBoxS" | "switchBox" | "switchBoxD" | "shutterBox").then(|| Found {
            model: format!("BleBox {}", i.product),
            note: Some(format!("« {} »", i.name)),
            device_id: Some(i.id.clone()),
            firmware: i.firmware,
            ..Found::default()
        })
    }
}

module!(BleBox);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;
    use std::collections::HashMap;

    const MANIFEST: &str = include_str!("../manifest.json");

    fn url(path: &str) -> String {
        format!("http://192.168.1.60{path}")
    }

    fn start(kind: &str, product: &str) -> BleBox {
        testing::reset();
        testing::answer("GET", "http://192.168.1.60/", 404, "");
        testing::answer_json(
            "GET",
            &url("/api/device/state"),
            &json!({"device": {"deviceName": "Cuisine", "type": kind, "product": product, "id": "1AFE34DB9437", "fv": "0.993", "apiLevel": "20200229"}}),
        );
        testing::open(json!({"host": "192.168.1.60"}), None)
    }

    fn set(me: &BleBox, reference: &str, trait_name: &str, v: Value) -> String {
        testing::respond("POST", "/set", |_, body| host::Answer {
            status: 200,
            headers: vec![],
            body: {
                host::store_set("sent", Some(body));
                b"{}".to_vec()
            },
        });
        me.act(reference, trait_name, "set", v.as_object().unwrap()).unwrap();
        String::from_utf8(host::store_get("sent").unwrap_or_default()).unwrap()
    }

    fn missing(paths: &[&str]) {
        paths.iter().for_each(|p| testing::answer("GET", &url(p), 404, ""));
    }

    #[test]
    fn a_dimmer() {
        let me = start("dimmerBox", "dimmerBox");
        testing::answer_json("GET", &url("/api/dimmer/state"), &json!({"dimmer": {"loadType": 7, "currentBrightness": 65, "desiredBrightness": 128}}));
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["light"]["on"], &s["light"]["brightness"]), (&json!(true), &json!(50)));
        assert_eq!(set(&me, "light", "light", json!({"brightness": 20})), r#"{"dimmer":{"desiredBrightness":51}}"#);
        assert_eq!(set(&me, "light", "light", json!({"on": false})), r#"{"dimmer":{"desiredBrightness":0}}"#);
    }

    #[test]
    fn a_strip_with_a_white_channel() {
        let me = start("wLightBox", "wLightBox");
        let s = json!({"rgbw": {"desiredColor": "00000000", "lastOnColor": "ff800000", "colorMode": 1, "effectID": 0, "effectsNames": {"0": "NONE", "1": "FADE"}}});
        testing::answer_json("GET", &url("/api/rgbw/extended/state"), &s);
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["light:0"]["on"], &s["light:0"]["color"], &s["effect"]["value"]), (&json!(false), &json!("#ffffff"), &json!("NONE")));
        assert_eq!(set(&me, "light:0", "light", json!({"on": true})), r#"{"rgbw":{"desiredColor":"ff800000"}}"#, "its last colour");
        assert_eq!(set(&me, "light:0", "light", json!({"color": "#ffffff", "brightness": 50})), r#"{"rgbw":{"desiredColor":"00000080"}}"#);
        assert_eq!(set(&me, "light:0", "light", json!({"color": "#0000ff", "brightness": 100})), r#"{"rgbw":{"desiredColor":"0000ff00"}}"#);
        testing::answer_json("GET", &url("/s/x/1"), &json!({}));
        me.act("effect", "generic.select", "set", json!({"value": "FADE"}).as_object().unwrap()).unwrap();
    }

    #[test]
    fn strips_of_whites_and_of_one_colour() {
        let me = start("wLightBox", "wLightBox");
        testing::answer_json("GET", &url("/api/rgbw/extended/state"), &json!({"rgbw": {"desiredColor": "ff00ffff", "colorMode": 6}}));
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["light:0"]["color_temp"], &s["light:1"]["mode"]), (&json!(2703), &json!("white")));
        assert_eq!(set(&me, "light:1", "light", json!({"color_temp": 6500, "brightness": 100})), r#"{"rgbw":{"desiredColor":"----00ff"}}"#);

        let me = start("wLightBox", "wLightBoxS");
        missing(&["/api/rgbw/extended/state", "/api/rgbw/state"]);
        testing::answer_json("GET", &url("/api/light/state"), &json!({"light": {"desiredColor": "33"}}));
        assert_eq!(testing::check(&me, MANIFEST)["light:0"]["brightness"], json!(20));
        assert_eq!(set(&me, "light:0", "light", json!({"brightness": 100})), r#"{"light":{"desiredColor":"ff"}}"#);
    }

    #[test]
    fn colour_and_two_whites() {
        let w = Wiring::ColorAndWhites;
        let lamp = w.lamp(&[0, 0, 0, 255, 0]);
        assert_eq!((lamp.color, lamp.kelvin), (None, Some(2703)));
        assert_eq!(w.shown(&Lamp { color: Some([255, 0, 0]), ..lamp }), [255, 0, 0, 0, 0]);
        assert_eq!(w.shown(&lamp), [0, 0, 0, 255, 0]);
        assert_eq!(w.shown(&Lamp { on: false, ..lamp }), [0; 5]);
        assert_eq!(kelvin_of(255, 255), kelvin_of(10, 10));
    }

    #[test]
    fn relays_and_a_shutter() {
        let me = start("switchBoxD", "switchBoxD");
        missing(&["/state/extended"]);
        testing::answer_json("GET", &url("/api/relay/extended/state"), &json!({"relays": [{"relay": 0, "state": 1, "name": "Hotte"}, {"relay": 1, "state": 0, "name": ""}]}));
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["relay:0"]["on"], &s["relay:1"]["on"]), (&json!(true), &json!(false)));
        testing::answer_json("GET", &url("/s/1/1"), &json!({}));
        me.act("relay:1", "switch.relay", "set", json!({"on": true}).as_object().unwrap()).unwrap();

        let me = start("shutterBox", "shutterBox");
        missing(&["/api/shutter/extended/state"]);
        testing::answer_json("GET", &url("/api/shutter/state"), &json!({"shutter": {"state": 0, "currentPos": {"position": 30}, "desiredPos": {"position": 80}}}));
        let s: HashMap<String, State> = testing::check(&me, MANIFEST);
        assert_eq!((&s["shutter"]["position"], &s["shutter"]["target"], &s["shutter"]["moving"]), (&json!(70), &json!(20), &json!("closing")));
        testing::answer_json("GET", &url("/s/p/75"), &json!({}));
        testing::answer_json("GET", &url("/s/s"), &json!({}));
        me.act("shutter", "cover.position", "set", json!({"position": 25}).as_object().unwrap()).unwrap();
        me.act("shutter", "cover.position", "stop", &State::new()).unwrap();
        assert!(BleBox::identify("192.168.1.60", None).is_some());
    }
}
