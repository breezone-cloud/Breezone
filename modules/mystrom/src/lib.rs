//! myStrom devices (Switzerland) on the local network: WiFi Switch plugs, WiFi Bulb and LED Strip
//! lamps, and motion sensors.
//!
//! `GET /api/v1/info` (`/info.json` on the first ones) names the device. A plug: `GET /report` and
//! `/relay?state=`; a lamp: `GET` and `POST /api/v1/device/<mac>`, its colour written by its mode:
//! `hue;saturation;value`, `white;brightness`, or `WWRRGGBB`; a sensor: `GET /api/v1/sensors`.

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use lights::{Lamp, Wanted};
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5000;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Plug,
    Lamp,
    Motion,
}

#[derive(Debug, Clone)]
struct Info {
    mac: String,
    name: String,
    model: &'static str,
    kind: Kind,
    firmware: Option<String>,
}

pub struct MyStrom {
    host: String,
    token: Option<String>,
    info: RefCell<Option<Info>>,
}

/// The type is a number or, on the latest firmwares, three letters.
fn model(kind: &Value) -> Option<(&'static str, Kind)> {
    Some(match (kind.as_i64(), kind.as_str().unwrap_or_default()) {
        (Some(101), _) | (_, "WSW") => ("WiFi Switch CH v1", Kind::Plug),
        (Some(106), _) | (_, "WS2") => ("WiFi Switch CH v2", Kind::Plug),
        (Some(107), _) | (_, "WSE") => ("WiFi Switch EU", Kind::Plug),
        (Some(120), _) | (_, "LCS") => ("WiFi Switch Zero", Kind::Plug),
        (Some(102), _) | (_, "WRB") => ("WiFi Bulb", Kind::Lamp),
        (Some(105), _) | (_, "WRS") => ("WiFi LED Strip", Kind::Lamp),
        (Some(110), _) | (_, "WMS") => ("WiFi Motion Sensor", Kind::Motion),
        _ => return None,
    })
}

fn call(host_: &str, token: Option<&str>, method: &str, path: &str, form: Option<&str>, timeout_ms: u32) -> Result<host::Answer> {
    let mut headers = vec![];
    if let Some(t) = token {
        headers.push(("Token", t));
    }
    if form.is_some() {
        headers.push(("Content-Type", "application/x-www-form-urlencoded"));
    }
    let a = host::request(method, &format!("http://{host_}{path}"), &headers, form.map(str::as_bytes), timeout_ms)?;
    match a.status {
        200..=299 => Ok(a),
        401 | 403 => Err(Error::Invalid("the myStrom device refuses the token: check it in the myStrom app".into())),
        s => Err(Error::Unreachable(format!("myStrom: HTTP {s}"))),
    }
}

fn info(host_: &str, token: Option<&str>, timeout_ms: u32) -> Result<Info> {
    let found = call(host_, token, "GET", "/api/v1/info", None, timeout_ms).and_then(|a| a.json()).ok().filter(|v| v["mac"].is_string());
    let v = match found {
        Some(v) => v,
        None => call(host_, token, "GET", "/info.json", None, timeout_ms)?.json()?,
    };
    let mac = v["mac"].as_str().unwrap_or_default().to_ascii_uppercase();
    if mac.len() != 12 || !mac.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Unsupported("not a myStrom device".into()));
    }
    let (model, kind) = model(&v["type"]).ok_or_else(|| Error::Unsupported(format!("myStrom {}: not a plug, a lamp or a motion sensor", v["type"])))?;
    let name = v["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| format!("myStrom {model}"), str::to_string);
    Ok(Info { mac, name, model, kind, firmware: v["version"].as_str().map(str::to_string) })
}

/// The lamp of an answer, and its white when it is in white mode (`1` to `18`).
fn lamp_of(d: &Value) -> (Lamp, Option<i64>) {
    let text = d["color"].as_str().unwrap_or_default();
    let n: Vec<f64> = text.split(';').filter_map(|v| v.trim().parse().ok()).collect();
    let mut lamp = Lamp { on: d["on"].as_bool().unwrap_or(false), brightness: Some(100), colors: true, ..Lamp::default() };
    let mut white = None;
    match (d["mode"].as_str().unwrap_or_default(), n.as_slice()) {
        ("mono", [w, b]) => {
            white = Some(*w as i64);
            lamp.brightness = Some(*b as i64);
        }
        ("hsv", [h, s, v]) => {
            lamp.brightness = Some(*v as i64);
            lamp.color = (*s > 0.0).then(|| lights::rgb_from_hsv(*h, s / 100.0, 1.0));
        }
        _ if text.len() == 8 => {
            let (color, level) = lights::rgb_of(&text[2..]).map_or(([0; 3], 0), lights::split);
            let w = u8::from_str_radix(&text[..2], 16).unwrap_or(0);
            lamp.color = (level > 0).then_some(color);
            lamp.brightness = Some(level.max(lights::percent(f64::from(w), 255.0)));
        }
        _ => {}
    }
    (lamp, white)
}

/// What makes the lamp so, as a form.
fn order(now: &Lamp, white: Option<i64>, w: &Wanted) -> String {
    let ramp = w.fade_ms.map(|ms| format!("&ramp={ms}")).unwrap_or_default();
    if !w.on {
        return format!("action=off{ramp}");
    }
    if w.brightness.is_none() && w.color.is_none() {
        return format!("action=on{ramp}");
    }
    let l = now.after(w);
    let level = l.brightness.unwrap_or(100);
    match (l.color, white) {
        (None, Some(t)) => format!("action=on&mode=mono&color={t};{level}{ramp}"),
        (c, _) => {
            let (h, s, _) = lights::hsv_of(c.unwrap_or([255; 3]));
            format!("action=on&mode=hsv&color={};{};{level}{ramp}", h.round() as i64 % 360, (s * 100.0).round())
        }
    }
}

impl MyStrom {
    fn call(&self, method: &str, path: &str, form: Option<&str>) -> Result<host::Answer> {
        call(&self.host, self.token.as_deref(), method, path, form, TIMEOUT_MS)
    }

    fn info(&self) -> Result<Info> {
        if let Some(i) = self.info.borrow().as_ref() {
            return Ok(i.clone());
        }
        let i = info(&self.host, self.token.as_deref(), TIMEOUT_MS)?;
        *self.info.borrow_mut() = Some(i.clone());
        Ok(i)
    }

    fn lamp(&self, mac: &str) -> Result<(Lamp, Option<i64>)> {
        let v = self.call("GET", &format!("/api/v1/device/{mac}"), None)?.json()?;
        // Under its own address, whatever the case.
        let d = v.as_object().and_then(|o| o.values().next()).cloned().unwrap_or_default();
        Ok(lamp_of(&d))
    }

    fn all(&self) -> Result<Vec<(DeviceInfo, State)>> {
        let i = self.info()?;
        let mut s = State::new();
        Ok(match i.kind {
            Kind::Plug => {
                let v = self.call("GET", "/report", None)?.json()?;
                s.insert("on".into(), json!(v["relay"].as_bool().unwrap_or(false)));
                let mut traits = vec!["switch.relay@1"];
                // The Zero does not measure.
                if let Some(w) = v["power"].as_f64() {
                    traits.push("energy.power@1");
                    s.insert("power".into(), json!((w * 10.0).round() / 10.0));
                    if let Some(ws) = v["energy_since_boot"].as_f64() {
                        traits.push("energy.meter@1");
                        s.insert("energy_in".into(), json!((ws / 3600.0).round() / 1000.0));
                    }
                }
                vec![(device("relay", "switch.relay", &traits, i.name), s)]
            }
            Kind::Lamp => vec![(device("light", "light", &["light@1"], i.name), self.lamp(&i.mac)?.0.state())],
            Kind::Motion => {
                let v = self.call("GET", "/api/v1/sensors", None)?.json()?;
                s.insert("motion".into(), json!(v["motion"].as_bool().unwrap_or(false)));
                let mut e = State::new();
                for (from, to) in [("temperature", "temperature"), ("light", "illuminance")] {
                    if let Some(n) = v[from].as_f64() {
                        e.insert(to.into(), json!((n * 10.0).round() / 10.0));
                    }
                }
                vec![
                    (device("motion", "sensor.motion", &["sensor.motion@1"], i.name.clone()), s),
                    (device("climate", "environment.sensor", &["environment.sensor@1"], format!("{} température", i.name)), e),
                ]
            }
        })
    }
}

impl Driver for MyStrom {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        Ok(MyStrom { host: lights::host_of(&config)?, token: lights::secret_of(secret.as_ref(), "token"), info: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.info.take();
        let devices = self.all()?.into_iter().map(|(d, _)| d).collect();
        let i = self.info()?;
        Ok(Described { model: format!("myStrom {}", i.model), firmware: i.firmware, identity: Some(format!("mystrom-{}", i.mac.to_lowercase())), devices })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.all()?.into_iter().map(|(d, s)| (d.reference, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference, trait_name, action) {
            ("relay", "switch.relay", "set") => {
                let on = params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("on is needed".into()))?;
                self.call("GET", &format!("/relay?state={}", u8::from(on)), None)?;
            }
            ("light", "light", "set") => {
                let w = Wanted::of(params)?;
                let mac = self.info()?.mac;
                let (now, white) = self.lamp(&mac)?;
                self.call("POST", &format!("/api/v1/device/{mac}"), Some(&order(&now, white, &w)))?;
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let i = info(host_, None, 2500).ok()?;
        Some(Found { model: format!("myStrom {}", i.model), mac: Some(i.mac.clone()), device_id: Some(i.mac), firmware: i.firmware, ..Found::default() })
    }
}

module!(MyStrom);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    const MANIFEST: &str = include_str!("../manifest.json");

    fn start(kind: Value) -> MyStrom {
        testing::reset();
        testing::answer_json("GET", "192.168.1.61/api/v1/info", &json!({"version": "4.0.10", "mac": "A4CF12FA3802", "type": kind}));
        testing::open(json!({"host": "192.168.1.61"}), None)
    }

    #[test]
    fn plugs() {
        let me = start(json!(107));
        testing::answer_json("GET", "192.168.1.61/report", &json!({"power": 41.27, "Ws": 40.0, "relay": true, "temperature": 24.1, "energy_since_boot": 7_200_000.0}));
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["relay"]["on"], &s["relay"]["power"], &s["relay"]["energy_in"]), (&json!(true), &json!(41.3), &json!(2.0)));
        testing::answer("GET", "192.168.1.61/relay?state=0", 200, "");
        me.act("relay", "switch.relay", "set", json!({"on": false}).as_object().unwrap()).unwrap();

        let me = start(json!("LCS"));
        testing::answer_json("GET", "192.168.1.61/report", &json!({"relay": false}));
        assert!(!testing::check(&me, MANIFEST)["relay"].contains_key("power"));
    }

    #[test]
    fn a_bulb() {
        let me = start(json!(102));
        testing::answer_json("GET", "/api/v1/device/A4CF12FA3802", &json!({"A4CF12FA3802": {"on": true, "color": "240;100;60", "mode": "hsv", "ramp": 100, "power": 3.2}}));
        testing::respond("POST", "/api/v1/device/A4CF12FA3802", |_, body| {
            host::store_set("sent", Some(body));
            host::Answer { status: 200, headers: vec![], body: b"{}".to_vec() }
        });
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["light"]["color"], &s["light"]["brightness"], &s["light"]["mode"]), (&json!("#0000ff"), &json!(60), &json!("color")));
        me.act("light", "light", "set", json!({"brightness": 20, "transition_ms": 500}).as_object().unwrap()).unwrap();
        assert_eq!(host::store_get("sent").unwrap(), b"action=on&mode=hsv&color=240;100;20&ramp=500");

        let (white, level) = lamp_of(&json!({"on": true, "color": "3;80", "mode": "mono"}));
        assert_eq!((white.brightness, white.color, level), (Some(80), None, Some(3)));
        let asks = |v: Value| Wanted::of(v.as_object().unwrap()).unwrap();
        assert_eq!(order(&white, level, &asks(json!({"brightness": 10}))), "action=on&mode=mono&color=3;10");
        assert_eq!(order(&white, level, &asks(json!({"color": "#ff0000"}))), "action=on&mode=hsv&color=0;100;80");
        assert_eq!(order(&white, level, &asks(json!({"on": false}))), "action=off");
        let (rgbw, _) = lamp_of(&json!({"on": true, "color": "0000FF00", "mode": "rgb"}));
        assert_eq!((rgbw.color, rgbw.brightness), (Some([0, 255, 0]), Some(100)));
    }

    #[test]
    fn a_motion_sensor_and_others() {
        let me = start(json!(110));
        testing::answer_json("GET", "192.168.1.61/api/v1/sensors", &json!({"motion": true, "light": 12, "temperature": 21.44}));
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["motion"]["motion"], &s["climate"]["temperature"], &s["climate"]["illuminance"]), (&json!(true), &json!(21.4), &json!(12.0)));

        start(json!(104));
        assert!(MyStrom::identify("192.168.1.61", None).is_none(), "a button says nothing when asked");
        testing::answer("GET", "192.168.1.61/", 401, "");
        assert!(matches!(call("192.168.1.61", None, "GET", "/report", None, 100), Err(Error::Invalid(_))));
    }
}
