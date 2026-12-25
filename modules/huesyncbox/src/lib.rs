//! Philips Hue Play HDMI Sync Box, on the local network: its HTTPS API (`/api/v1`, certificate of
//! its own), as `aiohuesyncbox` (Home Assistant) uses it. The access is given by its button.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{device, host, json, module, Described, Driver, Error, Found, Paired, PairedSource, Result, State, Value};
use std::cell::RefCell;

const TIMEOUT_MS: u32 = 5_000;
const MODES: [&str; 3] = ["video", "music", "game"];
const INTENSITIES: [&str; 4] = ["subtle", "moderate", "high", "intense"];
/// The box waits for its button (`POST /registrations`).
const INVALID_STATE: i64 = 16;

pub struct SyncBox {
    host: String,
    token: String,
    id: Option<String>,
    last: RefCell<Option<Value>>,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().map(str::trim).unwrap_or_default()
}

fn valid_host(h: &str) -> bool {
    !h.is_empty() && h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

fn model(v: &Value) -> String {
    match text(&v["device"], "deviceType") {
        "HSB2" => "Hue Play HDMI Sync Box 8K",
        "HSB3" => "Hue Play HDMI Sync Box 4K",
        _ => "Hue Play HDMI Sync Box",
    }
    .into()
}

/// The inputs: id ("input1"), name shown (two of the same name keep their number).
fn inputs(v: &Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for n in 1..=4 {
        let id = format!("input{n}");
        let Some(input) = v["hdmi"].get(&id).filter(|i| i.is_object()) else { continue };
        let given = Some(text(input, "name")).filter(|s| !s.is_empty()).map_or_else(|| format!("HDMI {n}"), str::to_string);
        let name = if out.iter().any(|(_, o)| *o == given) { format!("{given} ({n})") } else { given };
        out.push((id, name));
    }
    out
}

/// The sync mode in use, or the one it would take up again.
fn mode(execution: &Value) -> &str {
    let now = text(execution, "mode");
    let last = text(execution, "lastSyncMode");
    [now, last].into_iter().find(|m| MODES.contains(m)).unwrap_or("video")
}

impl SyncBox {
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let auth = format!("Bearer {}", self.token);
        let mut headers = vec![("Content-Type", "application/json")];
        if !self.token.is_empty() {
            headers.push(("Authorization", auth.as_str()));
        }
        let body = body.map(Value::to_string);
        let a = host::request_insecure(method, &format!("https://{}/api/v1{path}", self.host), &headers, body.as_ref().map(|b| b.as_bytes()), TIMEOUT_MS)?;
        let v = a.json().unwrap_or(Value::Null);
        match a.status {
            200 => Ok(v),
            401 | 403 => Err(Error::Invalid("Hue Sync Box: access refused, pair it again".into())),
            s => {
                let said = text(&v, "message");
                Err(if v["code"].is_i64() {
                    Error::Invalid(format!("Hue Sync Box: {said} ({})", v["code"]))
                } else {
                    Error::Unreachable(format!("Hue Sync Box {}: HTTP {s}", self.host))
                })
            }
        }
    }

    fn all(&self) -> Result<Value> {
        let v = self.call("GET", "", None)?;
        let id = text(&v["device"], "uniqueId").to_lowercase();
        if id.is_empty() || !v["execution"].is_object() {
            return Err(Error::Invalid(format!("{}: not a Hue Sync Box", self.host)));
        }
        if let Some(expected) = self.id.as_ref().filter(|e| **e != id) {
            return Err(Error::Unreachable(format!("{} is now another box ({id}, not {expected}): give its new address", self.host)));
        }
        *self.last.borrow_mut() = Some(v.clone());
        Ok(v)
    }
}

impl Driver for SyncBox {
    fn open(config: Value, secret: Option<Value>) -> Result<Self> {
        let host_ = config["host"].as_str().map(str::trim).filter(|h| valid_host(h)).ok_or_else(|| Error::Invalid("invalid Hue Sync Box address".into()))?;
        let token = secret.as_ref().and_then(Value::as_str).unwrap_or_default().to_string();
        if token.is_empty() {
            return Err(Error::Invalid("Hue Sync Box: not paired".into()));
        }
        Ok(SyncBox { host: host_.to_string(), token, id: config["device_id"].as_str().map(str::to_lowercase).filter(|s| !s.is_empty()), last: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        let v = self.all()?;
        let name = Some(text(&v["device"], "name")).filter(|n| !n.is_empty()).unwrap_or("Hue Sync Box").to_string();
        let mut devices = vec![
            device("sync", "generic.switch", &["generic.switch@1"], name.clone()),
            device("mode", "select", &["generic.select@1"], format!("{name} · Mode")),
            device("intensity", "select", &["generic.select@1"], format!("{name} · Intensity")),
            device("brightness", "other", &["generic.number@1"], format!("{name} · Brightness")),
        ];
        if !inputs(&v).is_empty() {
            devices.push(device("input", "select", &["generic.select@1"], format!("{name} · HDMI")));
        }
        Ok(Described {
            model: model(&v),
            firmware: v["device"]["firmwareVersion"].as_str().map(str::to_string),
            identity: Some(text(&v["device"], "uniqueId").to_lowercase()),
            devices,
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        let v = self.all()?;
        let e = &v["execution"];
        let state = |v: Value| v.as_object().cloned().unwrap_or_default();
        let on = e["syncActive"].as_bool().unwrap_or_else(|| MODES.contains(&text(e, "mode")));
        let m = mode(e);
        let intensity = Some(text(&e[m], "intensity")).filter(|i| !i.is_empty()).unwrap_or("moderate");
        let mut out = vec![
            ("sync".to_string(), state(json!({"on": on}))),
            ("mode".into(), state(json!({"value": m, "options": MODES}))),
            ("intensity".into(), state(json!({"value": intensity, "options": INTENSITIES}))),
            // 0 to 200 in the box, 100 being the brightness of the picture.
            (
                "brightness".into(),
                state(json!({"value": (e["brightness"].as_f64().unwrap_or(100.0) / 2.0).round().clamp(0.0, 100.0), "min": 0, "max": 100, "step": 1, "unit": "%"})),
            ),
        ];
        let all = inputs(&v);
        if !all.is_empty() {
            let now = text(e, "hdmiSource");
            let name = all.iter().find(|(id, _)| id == now).map_or(now, |(_, n)| n);
            out.push(("input".into(), state(json!({"value": name, "options": all.iter().map(|(_, n)| n).collect::<Vec<_>>()}))));
        }
        Ok(out)
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if action != "set" {
            return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}")));
        }
        let known = self.last.borrow().clone();
        let v = known.map_or_else(|| self.all(), Ok)?;
        let said = params.get("value").and_then(Value::as_str).unwrap_or_default();
        let one_of = |list: &[&str]| if list.contains(&said) { Ok(()) } else { Err(Error::Invalid(format!("{said}: no such choice"))) };
        let change = match reference {
            "sync" => json!({"syncActive": params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("nothing to change".into()))?}),
            "mode" => {
                one_of(&MODES)?;
                json!({"mode": said})
            }
            "intensity" => {
                one_of(&INTENSITIES)?;
                json!({mode(&v["execution"]): {"intensity": said}})
            }
            "brightness" => {
                let percent = params.get("value").and_then(Value::as_f64).ok_or_else(|| Error::Invalid("nothing to change".into()))?;
                json!({"brightness": (percent.clamp(0.0, 100.0) * 2.0).round() as i64})
            }
            "input" => {
                let all = inputs(&v);
                let (id, _) = all.iter().find(|(_, n)| n == said).ok_or_else(|| Error::Invalid(format!("{said}: no such input")))?;
                json!({"hdmiSource": id})
            }
            _ => return Err(Error::Unsupported(format!("{reference}: {trait_name}.{action}"))),
        };
        self.call("PUT", "/execution", Some(&change))?;
        host::changed();
        Ok(())
    }

    fn identify(host_: &str, announced: Option<&Value>) -> Option<Found> {
        // Only what announced itself: a web page is asked of no other host.
        announced?;
        let me = SyncBox { host: host_.to_string(), token: String::new(), id: None, last: RefCell::default() };
        // The box tells who it is without an access.
        let d = me.call("GET", "/device", None).ok()?;
        let id = Some(text(&d, "uniqueId").to_lowercase()).filter(|i| !i.is_empty())?;
        Some(Found {
            model: format!("{} · {}", model(&json!({"device": d})), text(&d, "name")),
            device_id: Some(id),
            firmware: d["firmwareVersion"].as_str().map(str::to_string),
            ..Found::default()
        })
    }

    fn pair(step: &str, input: Value) -> Result<Paired> {
        if step != "link" {
            return Err(Error::Unsupported(format!("unknown step {step}")));
        }
        let host_ = input["host"].as_str().map(str::trim).filter(|h| valid_host(h)).ok_or_else(|| Error::Invalid("invalid address".into()))?;
        let body = json!({"appName": "Breezone", "instanceName": "Breezone"}).to_string();
        let a = host::request_insecure("POST", &format!("https://{host_}/api/v1/registrations"), &[("Content-Type", "application/json")], Some(body.as_bytes()), TIMEOUT_MS)?;
        let v = a.json().unwrap_or(Value::Null);
        if let Some(token) = v["accessToken"].as_str().filter(|t| a.status == 200 && !t.is_empty()) {
            let me = SyncBox { host: host_.to_string(), token: token.to_string(), id: None, last: RefCell::default() };
            let all = me.all()?;
            let name = Some(text(&all["device"], "name")).filter(|n| !n.is_empty()).unwrap_or("Hue Sync Box").to_string();
            let config = json!({"host": host_, "device_id": text(&all["device"], "uniqueId").to_lowercase()});
            return Ok(Paired::Done(PairedSource { config: config.to_string(), secret: token.to_string(), name }));
        }
        if v["code"].as_i64() != Some(INVALID_STATE) {
            return Err(Error::Unreachable(format!("Hue Sync Box {host_}: HTTP {}", a.status)));
        }
        Ok(Paired::Waiting(
            match input["lang"].as_str() {
                Some("en") => "Hold the button of the Sync Box for about 3 seconds, until its light blinks green, then click « Add ».",
                Some("es") => "Mantenga pulsado el botón de la Sync Box unos 3 segundos, hasta que su luz parpadee en verde, y haga clic en «Añadir».",
                _ => "Maintenez le bouton de la Sync Box environ 3 secondes, jusqu'à ce que son voyant clignote en vert, puis cliquez sur « Ajouter ».",
            }
            .into(),
        ))
    }
}

module!(SyncBox);
