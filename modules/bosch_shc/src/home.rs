//! What the devices of a Bosch Smart Home Controller become: each service of a device (its
//! `ShutterContact`, its `PowerSwitch`…) has a state, and most become a device here.

use breezone_module_sdk::{json, Error, Result, State, Value};
use std::collections::BTreeMap;

/// The states of a device, by service.
pub type Services = BTreeMap<String, Value>;

#[derive(Debug, Clone, Default)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub model: String,
    pub room: Option<String>,
    pub services: Services,
}

/// A part of a device, as shown.
pub struct Part {
    pub part: &'static str,
    pub kind: &'static str,
    pub of: &'static str,
    pub label: &'static str,
    pub state: State,
}

/// Without `isOccupied`, a motion lasts this long.
const MOTION_S: i64 = 180;

const LIGHTS: [&str; 6] = ["BSM", "MICROMODULE_LIGHT_ATTACHED", "MICROMODULE_LIGHT_CONTROL", "MICROMODULE_DIMMER", "LEDVANCE_LIGHT", "HUE_LIGHT"];

fn state(v: Value) -> State {
    let filled = v.as_object().cloned().unwrap_or_default().into_iter().filter(|(_, v)| !v.is_null());
    filled.collect()
}

fn yes_no(v: bool) -> State {
    state(json!({"code": if v { "yes" } else { "no" }, "text": if v { "Oui" } else { "Non" }}))
}

fn round(v: &Value, by: f64) -> Option<f64> {
    v.as_f64().map(|v| (v * by).round() / by)
}

/// The seconds of `2020-03-23T16:08:51.123Z`.
pub fn time(text: &str) -> Option<i64> {
    let n = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    // Days since 1970 (Howard Hinnant's algorithm).
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * m + 2) / 5 + d - 1 - 719_468;
    Some(days * 86_400 + n(11, 13)? * 3600 + n(14, 16)? * 60 + n(17, 19)?)
}

/// The buttons of a remote: the key its events name, its number.
fn button(key: &str) -> Option<u32> {
    ["UPPER_LEFT_BUTTON", "UPPER_RIGHT_BUTTON", "LOWER_LEFT_BUTTON", "LOWER_RIGHT_BUTTON"].iter().position(|k| *k == key).map(|p| p as u32 + 1).or(match key {
        "UPPER_BUTTON" => Some(1),
        "LOWER_BUTTON" => Some(2),
        _ => None,
    })
}

/// A press told by a `Keypad`: button, kind, time.
pub fn pressed(keypad: &Value) -> Option<(u32, &'static str, i64)> {
    let how = match keypad["eventType"].as_str()? {
        "PRESS_SHORT" => "single",
        "PRESS_LONG" => "long",
        _ => return None,
    };
    Some((button(keypad["keyName"].as_str()?)?, how, keypad["eventTimestamp"].as_i64()?))
}

impl Device {
    fn at(&self, service: &str) -> &Value {
        self.services.get(service).unwrap_or(&Value::Null)
    }

    fn is_light(&self) -> bool {
        LIGHTS.contains(&self.model.as_str())
    }

    pub fn parts(&self, now: i64) -> Vec<Part> {
        let mut out: Vec<Part> = vec![];
        let mut add = |part, kind, of, label, s: Value| out.push(Part { part, kind, of, label, state: state(s) });
        let word = |service: &str, field: &str| self.at(service)[field].as_str();

        let climate = self.at("RoomClimateControl");
        let circuit = self.at("HeatingCircuit");
        let air = self.at("AirQualityLevel");
        let temperature = [self.at("TemperatureLevel"), air].iter().find_map(|v| round(&v["temperature"], 10.0));
        let humidity = [self.at("HumidityLevel"), air].iter().find_map(|v| round(&v["humidity"], 1.0));
        if climate.is_object() {
            let cooling = climate["roomControlMode"] == "COOLING";
            let on = climate["summerMode"] != true && climate["roomControlMode"] != "OFF";
            add(
                "",
                "climate",
                "climate.zone@1",
                "",
                json!({
                    "on": on,
                    "setpoint": round(&climate["setpointTemperature"], 10.0),
                    "room_temp": temperature,
                    "humidity": humidity.map(|h| h as i64),
                    "mode": if !on { "stop" } else if cooling { "cooling" } else { "heating" },
                    "demand": climate["hasDemand"] == true,
                }),
            );
            if climate["supportsBoostMode"] == true {
                add("boost", "switch", "generic.switch@1", "boost", json!({"on": climate["boostMode"] == true}));
            }
            if climate["operationMode"].is_string() {
                add("schedule", "switch", "generic.switch@1", "programme", json!({"on": climate["operationMode"] == "AUTOMATIC"}));
            }
        } else if circuit.is_object() {
            let on = circuit["on"] == true;
            add(
                "",
                "climate",
                "climate.zone@1",
                "",
                json!({"on": true, "setpoint": round(&circuit["setpointTemperature"], 10.0), "room_temp": temperature, "mode": "heating", "demand": on}),
            );
            add("schedule", "switch", "generic.switch@1", "programme", json!({"on": circuit["operationMode"] == "AUTOMATIC"}));
        } else {
            let lux = self.at("MultiLevelSensor")["illuminance"].as_f64();
            if temperature.is_some() || humidity.is_some() || lux.is_some() {
                let label = if air.is_object() || lux.is_none() { "" } else { "luminosité" };
                add(
                    if label.is_empty() { "" } else { "air" },
                    "sensor",
                    "environment.sensor@1",
                    label,
                    json!({"temperature": temperature, "humidity": humidity, "illuminance": lux}),
                );
            }
        }
        if let Some(purity) = air["purity"].as_f64() {
            let said = match air["combinedRating"].as_str() {
                Some("GOOD") => Some("Bon"),
                Some("MEDIUM") => Some("Moyen"),
                Some("BAD") => Some("Mauvais"),
                _ => None,
            };
            add("purity", "sensor", "generic.sensor@1", "qualité de l'air", json!({"value": purity, "unit": "ppm", "text": said}));
        }
        if let Some(v) = self.at("ValveTappet")["position"].as_f64() {
            add("valve", "sensor", "generic.sensor@1", "ouverture de la vanne", json!({"value": v, "unit": "%"}));
        }
        if let Some(v) = word("ShutterContact", "value") {
            add("", "contact", "sensor.contact@1", "", json!({"open": v == "OPEN"}));
        }
        if let Some(v) = word("VibrationSensor", "value").filter(|_| self.at("VibrationSensor")["enabled"] != false) {
            add("vibration", "sensor", "sensor.vibration@1", "vibration", json!({"vibration": v == "VIBRATION_DETECTED"}));
        }
        if let Some(v) = word("WaterLeakageSensor", "state") {
            add("", "leak", "sensor.leak@1", "", json!({"leak": v == "LEAKAGE_DETECTED"}));
        }
        if let Some(v) = word("Alarm", "value") {
            add("smoke", "smoke", "sensor.smoke@1", if self.model == "TWINGUARD" { "fumée" } else { "" }, json!({"smoke": matches!(v, "PRIMARY_ALARM" | "SECONDARY_ALARM")}));
        }
        if let Some(v) = self.at("OccupancyDetection")["isOccupied"].as_bool() {
            add("", "motion", "sensor.motion@1", "", json!({"motion": v}));
        } else if self.at("LatestMotion").is_object() {
            let at = word("LatestMotion", "latestMotionDetected").and_then(time);
            add("", "motion", "sensor.motion@1", "", json!({"motion": at.is_some_and(|t| now - t < MOTION_S)}));
        }
        let (power, binary, level) = (word("PowerSwitch", "switchState"), self.at("BinarySwitch")["on"].as_bool(), self.at("MultiLevelSwitch")["level"].as_f64());
        if let Some(on) = power.map(|p| p == "ON").or(binary) {
            if self.is_light() {
                let white = self.at("HueColorTemperature");
                let color = self.at("HSBColorActuator");
                let kelvin = |v: &Value| v.as_f64().filter(|m| *m > 0.0).map(|m| (1_000_000.0 / m).round() as i64);
                add(
                    "",
                    "light",
                    "light@1",
                    "",
                    json!({
                        "on": on,
                        "brightness": level.map(|l| (l as i64).clamp(0, 100)),
                        "color_temp": kelvin(&white["colorTemperature"]),
                        "color_temp_min": kelvin(&white["colorTemperatureRange"]["maxCt"]),
                        "color_temp_max": kelvin(&white["colorTemperatureRange"]["minCt"]),
                        "color": color["rgb"].as_i64().map(|c| format!("#{:06x}", c & 0x00ff_ffff)),
                    }),
                );
            } else {
                add("", "switch.relay", "switch.relay@1", "", json!({"on": on}));
            }
        }
        let meter = self.at("PowerMeter");
        if let Some(p) = meter["powerConsumption"].as_f64() {
            add("power", "energy", "energy.power@1", "puissance", json!({"power": p}));
        }
        if let Some(e) = meter["energyConsumption"].as_f64() {
            add("energy", "energy.meter", "energy.meter@1", "énergie", json!({"energy_in": e / 1000.0, "energy_out": meter["energyYield"].as_f64().map(|y| y / 1000.0)}));
        }
        let shutter = self.at("ShutterControl");
        if let Some(l) = shutter["level"].as_f64() {
            let moving = match shutter["operationState"].as_str() {
                Some("OPENING") => Some("opening"),
                Some("CLOSING") => Some("closing"),
                Some("STOPPED") => Some("stopped"),
                _ => None,
            };
            add("", "shutter", "cover.position@1", "", json!({"position": (l * 100.0).round() as i64, "moving": moving, "stoppable": true}));
        }
        if let Some(a) = self.at("BlindsControl")["currentAngle"].as_f64() {
            add("tilt", "number", "generic.number@1", "inclinaison des lames", json!({"value": (a * 100.0).round(), "min": 0, "max": 100, "step": 5, "unit": "%"}));
        }
        if self.at("Keypad").is_object() || matches!(self.model.as_str(), "WRC2" | "SWITCH2") {
            let last = pressed(self.at("Keypad"));
            add(
                "",
                "button",
                "button@1",
                "",
                json!({"buttons": if self.model == "WRC2" { 2 } else { 4 }, "last_button": last.map(|l| l.0), "last_press": last.map(|l| l.1), "last_at": last.map(|l| l.2 / 1000)}),
            );
        }
        for (service, part, label) in
            [("CameraLight", "light", "éclairage"), ("CameraFrontLight", "front_light", "éclairage avant"), ("CameraAmbientLight", "ambient_light", "éclairage d'ambiance")]
        {
            if let Some(v) = word(service, "value").filter(|v| *v != "NONE") {
                add(part, "switch", "generic.switch@1", label, json!({"on": v == "ON"}));
            }
        }
        if let Some(v) = word("PrivacyMode", "value") {
            add("privacy", "switch", "generic.switch@1", "mode privé", json!({"on": v == "ENABLED"}));
        }
        if let Some(low) = self.at("BatteryLevel")["low"].as_bool() {
            out.push(Part { part: "battery", kind: "sensor", of: "generic.sensor@1", label: "piles à changer", state: yes_no(low) });
        }
        out
    }

    /// The states to write for a command: service, state.
    pub fn command(&self, part: &str, action: &str, params: &State) -> Result<Vec<(&'static str, Value)>> {
        let on = params.get("on").and_then(Value::as_bool);
        let wanted = || on.ok_or_else(|| Error::Invalid("`on` is required".into()));
        let number = |k: &str| params.get(k).and_then(Value::as_f64);
        let heating = if self.services.contains_key("RoomClimateControl") { "RoomClimateControl" } else { "HeatingCircuit" };
        let word = |yes: bool| if yes { "ON" } else { "OFF" };
        let out = match (part, action) {
            ("", "set") if self.services.contains_key(heating) => {
                let mut s = json!({});
                match (params.get("mode").and_then(Value::as_str), heating) {
                    (None, _) | (_, "HeatingCircuit") => {}
                    (Some("stop"), _) => s["summerMode"] = json!(true),
                    (Some(m @ ("heating" | "cooling")), _) => {
                        s["summerMode"] = json!(false);
                        if self.at(heating)["supportsCooling"] == true || m == "cooling" || self.at(heating)["roomControlMode"] == "COOLING" {
                            s["roomControlMode"] = json!(m.to_uppercase());
                        }
                    }
                    (Some(m), _) => return Err(Error::Invalid(format!("{m}: no such mode"))),
                }
                if let Some(on) = on.filter(|_| heating == "RoomClimateControl") {
                    s["summerMode"] = json!(!on);
                }
                if let Some(t) = number("setpoint") {
                    // By half degrees, between 5 and 30 °C.
                    s["setpointTemperature"] = json!((t.clamp(5.0, 30.0) * 2.0).round() / 2.0);
                }
                vec![(heating, s)]
            }
            ("boost", "set") => vec![(heating, json!({"boostMode": wanted()?}))],
            ("schedule", "set") => vec![(heating, json!({"operationMode": if wanted()? { "AUTOMATIC" } else { "MANUAL" }}))],
            ("", "set") if self.services.contains_key("ShutterControl") => {
                let to = number("position").ok_or_else(|| Error::Invalid("`position` is required".into()))?;
                vec![("ShutterControl", json!({"level": to.clamp(0.0, 100.0) / 100.0}))]
            }
            ("", "stop") => vec![("ShutterControl", json!({"operationState": "STOPPED"}))],
            ("tilt", "set") => {
                let to = number("value").ok_or_else(|| Error::Invalid("`value` is required".into()))?;
                vec![("BlindsControl", json!({"targetAngle": to.clamp(0.0, 100.0) / 100.0}))]
            }
            ("", "set") if self.services.contains_key("PowerSwitch") || self.services.contains_key("BinarySwitch") => {
                let mut all = vec![];
                if let Some(on) = on.or_else(|| (number("brightness").is_some()).then_some(true)) {
                    all.push(if self.services.contains_key("PowerSwitch") { ("PowerSwitch", json!({"switchState": word(on)})) } else { ("BinarySwitch", json!({"on": on})) });
                }
                if let Some(b) = number("brightness") {
                    all.push(("MultiLevelSwitch", json!({"level": b.clamp(1.0, 100.0).round() as i64})));
                }
                if let Some(k) = number("color_temp").filter(|k| *k > 0.0) {
                    let range = &self.at("HueColorTemperature")["colorTemperatureRange"];
                    let (low, high) = (range["minCt"].as_f64().unwrap_or(153.0), range["maxCt"].as_f64().unwrap_or(500.0));
                    all.push(("HueColorTemperature", json!({"colorTemperature": (1_000_000.0 / k).max(low).min(high).round() as i64})));
                }
                if let Some(c) = params.get("color").and_then(Value::as_str) {
                    let rgb =
                        u32::from_str_radix(c.trim_start_matches('#'), 16).ok().filter(|c| *c <= 0x00ff_ffff).ok_or_else(|| Error::Invalid(format!("{c}: no such colour")))?;
                    all.push(("HSBColorActuator", json!({"rgb": (0xff00_0000 | rgb).cast_signed()})));
                }
                if all.iter().any(|(s, _)| !self.services.contains_key(*s)) {
                    return Err(Error::Unsupported("this light does not take this setting".into()));
                }
                all
            }
            ("light", "set") => vec![("CameraLight", json!({"value": word(wanted()?)}))],
            ("front_light", "set") => vec![("CameraFrontLight", json!({"value": word(wanted()?)}))],
            ("ambient_light", "set") => vec![("CameraAmbientLight", json!({"value": word(wanted()?)}))],
            ("privacy", "set") => vec![("PrivacyMode", json!({"value": if wanted()? { "ENABLED" } else { "DISABLED" }}))],
            _ => vec![],
        };
        if out.is_empty() || out.iter().any(|(_, s)| s.as_object().is_none_or(serde_empty)) {
            return Err(Error::Unsupported(format!("{}/{part}: {action}", self.id)));
        }
        Ok(out)
    }
}

fn serde_empty(o: &breezone_module_sdk::serde_json::Map<String, Value>) -> bool {
    o.is_empty()
}
