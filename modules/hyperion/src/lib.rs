//! Hyperion and HyperHDR ambient lights, on the local network: their JSON interface over HTTP
//! (`POST /json-rpc`, port 8090).
//!
//! `serverinfo` gives the parts that are on, the brightness, the effects and the sources by
//! priority: the visible one is what the LEDs show. Breezone writes at its own priority, over the
//! picture of the screen, which comes back when it is cleared.

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Result, State, Value};
use lights::{Lamp, Wanted};

const PORT: u16 = 8090;
const TIMEOUT_MS: u32 = 6000;
/// Over the captures (240 and more), under the applications that take the LEDs for a moment.
const PRIORITY: i64 = 50;
const ORIGIN: &str = "Breezone";
const NO_EFFECT: &str = "Aucun";

pub struct Hyperion {
    host: String,
    port: u16,
    token: Option<String>,
}

fn ask(host_: &str, port: u16, token: Option<&str>, body: &Value, timeout_ms: u32) -> Result<Value> {
    let auth = token.map(|t| format!("token {t}"));
    let mut headers = vec![("Content-Type", "application/json")];
    if let Some(a) = &auth {
        headers.push(("Authorization", a));
    }
    let a = host::request("POST", &format!("http://{host_}:{port}/json-rpc"), &headers, Some(body.to_string().as_bytes()), timeout_ms)?;
    let v = match a.status {
        200 => a.json()?,
        401 | 403 => json!({"success": false, "error": "No Authorization"}),
        s => return Err(Error::Unreachable(format!("Hyperion: HTTP {s}"))),
    };
    if v["success"] == true {
        return Ok(v["info"].clone());
    }
    let error = v["error"].as_str().unwrap_or("no reason given");
    Err(Error::Invalid(if error.contains("Authorization") {
        "Hyperion wants a token: create one in its settings (Network Services, API authentication)".into()
    } else {
        format!("Hyperion: {error}")
    }))
}

fn part(info: &Value, name: &str) -> bool {
    info["components"].as_array().into_iter().flatten().find(|c| c["name"] == name).is_none_or(|c| c["enabled"] != false)
}

fn visible(info: &Value) -> Option<&Value> {
    info["priorities"].as_array()?.iter().find(|p| p["visible"] == true)
}

fn lamp(info: &Value) -> Lamp {
    let color = visible(info).filter(|p| p["componentId"] == "COLOR").map(|p| [0, 1, 2].map(|i| p["value"]["RGB"][i].as_u64().unwrap_or(0).min(255) as u8));
    Lamp {
        on: part(info, "ALL") && part(info, "LEDDEVICE"),
        brightness: Some(info["adjustment"][0]["brightness"].as_i64().unwrap_or(100)),
        colors: true,
        // White has no hue: the lamp is in white then.
        color: color.filter(|c| lights::hsv_of(*c).1 > 0.0),
        ..Lamp::default()
    }
}

fn effects(info: &Value) -> Vec<String> {
    let mut out = vec![NO_EFFECT.to_string()];
    out.extend(info["effects"].as_array().into_iter().flatten().filter_map(|e| e["name"].as_str()).map(str::to_string));
    out
}

impl Hyperion {
    fn ask(&self, body: &Value) -> Result<Value> {
        ask(&self.host, self.port, self.token.as_deref(), body, TIMEOUT_MS)
    }

    fn info(&self) -> Result<Value> {
        self.ask(&json!({"command": "serverinfo"}))
    }

    fn turn(&self, name: &str, on: bool) -> Result<()> {
        self.ask(&json!({"command": "componentstate", "componentstate": {"component": name, "state": on}})).map(|_| ())
    }

    /// Turns on what is off of it.
    fn wake(&self, info: &Value) -> Result<()> {
        for name in ["ALL", "LEDDEVICE"] {
            if !part(info, name) {
                self.turn(name, true)?;
            }
        }
        Ok(())
    }
}

impl Driver for Hyperion {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let port = match config["port"].as_str().map(str::trim).filter(|p| !p.is_empty()) {
            Some(p) => p.parse().map_err(|_| Error::Invalid(format!("{p}: not a port")))?,
            None => PORT,
        };
        Ok(Hyperion { host: lights::host_of(&config)?, port, token: lights::secret_of(secret.as_ref(), "token") })
    }

    fn describe(&self) -> Result<Described> {
        let info = self.info()?;
        // Its version and its number are told apart; without them, it works as well.
        let system = self.ask(&json!({"command": "sysinfo"})).unwrap_or_default();
        let name = info["instance"][0]["friendly_name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Hyperion").to_string();
        Ok(Described {
            model: "Hyperion".into(),
            firmware: system["hyperion"]["version"].as_str().map(str::to_string),
            identity: system["hyperion"]["id"].as_str().map(|i| format!("hyperion-{i}")),
            devices: vec![device("light", "light", &["light@1"], name.clone()), device("effect", "generic.select", &["generic.select@1"], format!("{name} effet"))],
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let info = self.info()?;
        let options = effects(&info);
        let playing = visible(&info).filter(|p| p["componentId"] == "EFFECT").and_then(|p| p["owner"].as_str()).filter(|n| options.iter().any(|o| o == n));
        let mut effect = State::new();
        effect.insert("value".into(), json!(playing.unwrap_or(NO_EFFECT)));
        effect.insert("options".into(), json!(options));
        Ok(vec![("light".into(), lamp(&info).state()), ("effect".into(), effect)])
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        match (reference, trait_name, action) {
            ("light", "light", "set") => {
                let w = Wanted::of(params)?;
                if w.on {
                    let info = self.info()?;
                    self.wake(&info)?;
                    if let Some(b) = w.brightness {
                        self.ask(&json!({"command": "adjustment", "adjustment": {"brightness": b}}))?;
                    }
                    // Nothing to show: the LEDs would stay dark.
                    if let Some(c) = w.color.or_else(|| visible(&info).is_none().then_some([255; 3])) {
                        self.ask(&json!({"command": "color", "priority": PRIORITY, "origin": ORIGIN, "color": c}))?;
                    }
                } else {
                    self.turn("LEDDEVICE", false)?;
                }
            }
            ("effect", "generic.select", "set") => {
                let name = params.get("value").and_then(Value::as_str).unwrap_or_default();
                if name == NO_EFFECT {
                    self.ask(&json!({"command": "clear", "priority": PRIORITY}))?;
                } else {
                    let info = self.info()?;
                    if !effects(&info).iter().any(|e| e == name) {
                        return Err(Error::Invalid(format!("no effect named {name}")));
                    }
                    self.wake(&info)?;
                    self.ask(&json!({"command": "effect", "priority": PRIORITY, "origin": ORIGIN, "effect": {"name": name}}))?;
                }
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        }
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, _announced: Option<&Value>) -> Option<Found> {
        match ask(host_, PORT, None, &json!({"command": "serverinfo"}), 2500) {
            Ok(info) => info["components"].is_array().then(|| Found { model: "Hyperion".into(), ..Found::default() }),
            // It is one, that wants a token.
            Err(Error::Invalid(m)) if m.contains("token") => Some(Found { model: "Hyperion".into(), ..Found::default() }),
            Err(_) => None,
        }
    }
}

module!(Hyperion);

#[cfg(test)]
mod tests {
    use super::*;
    use breezone_module_sdk::testing;

    const MANIFEST: &str = include_str!("../manifest.json");
    const URL: &str = "http://192.168.1.63:8090/json-rpc";

    /// A server with this state; what is asked of it is kept in the store.
    fn start(info: Value) -> Hyperion {
        testing::reset();
        testing::respond("POST", URL, move |_, body| {
            let v = host::Answer { status: 200, headers: vec![], body: body.to_vec() }.json().unwrap();
            let answer = match v["command"].as_str().unwrap() {
                "serverinfo" => json!({"command": "serverinfo", "success": true, "info": info}),
                "sysinfo" => json!({"success": true, "info": {"hyperion": {"version": "2.0.16", "id": "ab-12"}}}),
                _ => {
                    let mut all = host::store_get("orders").unwrap_or_default();
                    all.extend(body);
                    all.push(b'\n');
                    host::store_set("orders", Some(&all));
                    json!({"success": true})
                }
            };
            host::Answer { status: 200, headers: vec![], body: answer.to_string().into_bytes() }
        });
        testing::open(json!({"host": "192.168.1.63"}), None)
    }

    fn orders() -> Vec<Value> {
        let all = String::from_utf8(host::store_get("orders").unwrap_or_default()).unwrap();
        host::store_set("orders", None);
        all.lines().map(|l| host::Answer { status: 200, headers: vec![], body: l.as_bytes().to_vec() }.json().unwrap()).collect()
    }

    fn set(me: &Hyperion, reference: &str, trait_name: &str, v: Value) -> Vec<Value> {
        me.act(reference, trait_name, "set", v.as_object().unwrap()).unwrap();
        orders()
    }

    #[test]
    fn a_colour_is_shown() {
        let me = start(json!({
            "components": [{"name": "ALL", "enabled": true}, {"name": "LEDDEVICE", "enabled": true}],
            "adjustment": [{"id": "default", "brightness": 80}], "effects": [{"name": "Rainbow swirl"}], "instance": [{"instance": 0, "friendly_name": "Télé"}],
            "priorities": [{"priority": 50, "componentId": "COLOR", "visible": true, "value": {"RGB": [0, 0, 255]}}, {"priority": 240, "componentId": "GRABBER", "visible": false}]
        }));
        let s = testing::check(&me, MANIFEST);
        assert_eq!((&s["light"]["color"], &s["light"]["brightness"], &s["effect"]["value"]), (&json!("#0000ff"), &json!(80), &json!("Aucun")));
        assert_eq!(set(&me, "light", "light", json!({"brightness": 40})), [json!({"command": "adjustment", "adjustment": {"brightness": 40}})]);
        assert_eq!(set(&me, "light", "light", json!({"on": false})), [json!({"command": "componentstate", "componentstate": {"component": "LEDDEVICE", "state": false}})]);
        assert_eq!(set(&me, "effect", "generic.select", json!({"value": "Aucun"})), [json!({"command": "clear", "priority": 50})]);
        assert!(me.act("effect", "generic.select", "set", json!({"value": "?"}).as_object().unwrap()).is_err());
    }

    #[test]
    fn it_wakes_with_something_to_show() {
        let me = start(json!({"components": [{"name": "ALL", "enabled": true}, {"name": "LEDDEVICE", "enabled": false}], "priorities": [], "effects": [{"name": "Candle"}]}));
        assert_eq!(testing::check(&me, MANIFEST)["light"]["on"], json!(false));
        let sent = set(&me, "light", "light", json!({"on": true}));
        assert_eq!((sent.len(), &sent[1]["color"]), (2, &json!([255, 255, 255])));
        assert_eq!(set(&me, "effect", "generic.select", json!({"value": "Candle"})).len(), 2);
    }

    #[test]
    fn a_token_is_asked() {
        testing::reset();
        testing::answer_json("POST", URL, &json!({"command": "serverinfo", "error": "No Authorization", "success": false}));
        assert!(Hyperion::identify("192.168.1.63", None).is_some());
        let me: Hyperion = testing::open(json!({"host": "192.168.1.63"}), None);
        assert!(matches!(me.read(), Err(Error::Invalid(m)) if m.contains("token")));
    }
}
