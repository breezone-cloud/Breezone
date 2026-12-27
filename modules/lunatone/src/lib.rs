//! Lunatone DALI-2 IoT gateways (and DALI-2 Display), on the local network: the DALI lamps of a
//! building and the zones set in the gateway.
//!
//! `GET /info`, `/devices` and `/zones`; `POST /device/{id}/control` and `/zone/{id}/control`. What
//! a lamp can do is in `features`: `switchable`, `dimmable` (%), `colorKelvin`, `colorRGB` (0 to 1).

use breezone_module_sdk::{device, host, json, module, Described, DeviceInfo, Driver, Error, Found, Result, State, Value};
use lights::{Lamp, Wanted};

const TIMEOUT_MS: u32 = 8000;
/// The gateway takes any temperature, and brings it within what the lamp can do.
const WHITES: (i64, i64) = (2700, 6500);

pub struct Lunatone {
    host: String,
}

fn get(host_: &str, path: &str, timeout_ms: u32) -> Result<Value> {
    let a = host::request("GET", &format!("http://{host_}{path}"), &[], None, timeout_ms)?;
    match a.status {
        200 => a.json(),
        s => Err(Error::Unreachable(format!("Lunatone: HTTP {s}"))),
    }
}

fn info(host_: &str, timeout_ms: u32) -> Result<Value> {
    let v = get(host_, "/info", timeout_ms)?;
    if v["descriptor"].is_object() && v["version"].is_string() {
        Ok(v)
    } else {
        Err(Error::Unsupported("not a Lunatone DALI gateway".into()))
    }
}

fn lamp(features: &Value) -> Option<Lamp> {
    let status = |k: &str| features.get(k).map(|f| &f["status"]);
    let level = status("dimmable").map(|v| v.as_f64().unwrap_or(0.0));
    if level.is_none() && features.get("switchable").is_none() {
        return None;
    }
    let mut lamp = Lamp {
        on: status("switchable").and_then(Value::as_bool).unwrap_or_else(|| level.is_some_and(|l| l > 0.0)),
        brightness: level.map(|l| lights::percent(l, 100.0)),
        ..Lamp::default()
    };
    if let Some(k) = status("colorKelvin") {
        lamp.whites = Some(WHITES);
        lamp.kelvin = k.as_f64().map(|k| k.round() as i64).filter(|k| *k > 0);
    }
    if let Some(c) = status("colorRGB") {
        lamp.colors = true;
        let c = ["r", "g", "b"].map(|k| (c[k].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) * 255.0).round() as u8);
        // Grey is white: such a lamp makes it with its whites.
        lamp.color = (lights::hsv_of(c).1 > 0.0).then(|| lights::split(c).0);
    }
    Some(lamp)
}

fn order(w: &Wanted) -> Value {
    if !w.on {
        return json!({"switchable": false});
    }
    let fade = w.fade_ms.map(|ms| ms as f64 / 1000.0);
    let mut out = State::new();
    let mut put = |name: &str, inner: &str, value: Value| match fade {
        Some(s) => out.insert(format!("{name}WithFade"), json!({ inner: value, "fadeTime": s })),
        None => out.insert(name.into(), value),
    };
    if let Some(b) = w.brightness {
        put("dimmable", "dimValue", json!(b));
    }
    if let Some(k) = w.kelvin {
        put("colorKelvin", "color", json!(k));
    }
    if let Some([r, g, b]) = w.color {
        let part = |v: u8| (f64::from(v) / 255.0 * 1000.0).round() / 1000.0;
        put("colorRGB", "color", json!({"r": part(r), "g": part(g), "b": part(b)}));
    }
    // A level turns the lamp on by itself, and would be lost to the last one.
    if w.brightness.is_none() {
        out.insert("switchable".into(), json!(true));
    }
    Value::Object(out)
}

impl Lunatone {
    fn all(&self) -> Result<Vec<(DeviceInfo, State)>> {
        let mut out = vec![];
        for (path, list, prefix, other) in [("/devices", "devices", "device", "DALI"), ("/zones", "zones", "zone", "Zone DALI")] {
            for d in get(&self.host, path, TIMEOUT_MS)?[list].as_array().into_iter().flatten() {
                let (Some(id), Some(lamp)) = (d["id"].as_i64(), lamp(&d["features"])) else { continue };
                let name = d["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map_or_else(|| format!("{other} {id}"), str::to_string);
                out.push((device(format!("{prefix}:{id}"), "light", &["light@1"], name), lamp.state()));
            }
        }
        Ok(out)
    }
}

impl Driver for Lunatone {
    fn open(config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Lunatone { host: lights::host_of(&config)? })
    }

    fn describe(&self) -> Result<Described> {
        let v = info(&self.host, TIMEOUT_MS)?;
        Ok(Described {
            model: format!("Lunatone {}", v["name"].as_str().unwrap_or("DALI-2 IoT")),
            firmware: v["version"].as_str().map(str::to_string),
            identity: v["device"]["serial"].as_i64().filter(|s| *s > 0).map(|s| format!("lunatone-{s}")),
            devices: self.all()?.into_iter().map(|(d, _)| d).collect(),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(self.all()?.into_iter().map(|(d, s)| (d.reference, s)).collect())
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let target = reference.split_once(':').filter(|(k, _)| matches!(*k, "device" | "zone")).and_then(|(k, id)| Some((k, id.parse::<u32>().ok()?)));
        let (Some((kind, id)), "light", "set") = (target, trait_name, action) else {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        };
        let body = order(&Wanted::of(params)?).to_string();
        let a = host::request("POST", &format!("http://{}/{kind}/{id}/control", self.host), &[("Content-Type", "application/json")], Some(body.as_bytes()), TIMEOUT_MS)?;
        if !(200..300).contains(&a.status) {
            return Err(Error::Invalid(format!("the gateway refused it (HTTP {})", a.status)));
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        let v = info(host_, 2500).ok()?;
        Some(Found {
            model: "Lunatone DALI-2".into(),
            firmware: v["version"].as_str().map(str::to_string),
            device_id: v["device"]["serial"].as_i64().filter(|s| *s > 0).map(|s| s.to_string()),
            ..Found::default()
        })
    }
}

module!(Lunatone);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    const MANIFEST: &str = include_str!("../manifest.json");

    fn start() -> Lunatone {
        testing::reset();
        testing::answer_json(
            "GET",
            "192.168.1.62/info",
            &json!({"name": "dali-iot", "version": "v1.14.1/1.4.3", "tier": "basic", "descriptor": {"lines": 1}, "device": {"serial": 1234}}),
        );
        testing::answer_json(
            "GET",
            "192.168.1.62/devices",
            &json!({"devices": [
                {"id": 1, "name": "Couloir", "type": "default", "features": {"switchable": {"status": true}, "dimmable": {"status": 42.3}, "colorKelvin": {"status": 3000.0}}},
                {"id": 2, "name": "", "features": {"switchable": {"status": false}, "dimmable": {"status": 0}, "colorRGB": {"status": {"r": 1.0, "g": 0.5, "b": 0.0}}}},
                {"id": 3, "name": "Bouton", "features": {}}
            ]}),
        );
        testing::answer_json("GET", "192.168.1.62/zones", &json!({"zones": [{"id": 1, "name": "Étage", "features": {"switchable": {}, "dimmable": {}}}]}));
        testing::open(json!({"host": "192.168.1.62"}), None)
    }

    #[test]
    fn lamps_and_zones() {
        let me = start();
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["device:1"]["brightness"], &s["device:1"]["color_temp"], &s["device:1"]["on"]), (&json!(42), &json!(3000), &json!(true)));
        assert_eq!((&s["device:2"]["color"], &s["device:2"]["mode"]), (&json!("#ff8000"), &json!("color")));
        assert_eq!((s.len(), &s["zone:1"]["on"]), (3, &json!(false)));
        testing::answer("POST", "192.168.1.62/zone/1/control", 204, "");
        me.act("zone:1", "light", "set", json!({"on": true}).as_object().unwrap()).unwrap();
        assert!(me.act("zone:x", "light", "set", json!({"on": true}).as_object().unwrap()).is_err());
    }

    #[test]
    fn orders() {
        let asks = |v: Value| order(&Wanted::of(v.as_object().unwrap()).unwrap());
        assert_eq!(asks(json!({"on": false, "brightness": 20})), json!({"switchable": false}));
        assert_eq!(asks(json!({"brightness": 20})), json!({"dimmable": 20}));
        assert_eq!(asks(json!({"brightness": 20, "transition_ms": 1500})), json!({"dimmableWithFade": {"dimValue": 20, "fadeTime": 1.5}}));
        assert_eq!(asks(json!({"color": "#ff0000"})), json!({"colorRGB": {"r": 1.0, "g": 0.0, "b": 0.0}, "switchable": true}));
    }
}
