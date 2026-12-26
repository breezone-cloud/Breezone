//! What the Cozytouch bridge has: radiators, towel dryers, water heaters, heat pumps and
//! ventilation, as Overkiz tells them. An address `io://<bridge>/<id>#<part>` is an appliance, its
//! parts its zones and its probes.

use breezone_module_sdk::{json, Error, Result, State, Value};
use cloud_account::{asked, choice, measure, number, number_of, round, select, shown, switch, text, wants, Shown};

const LEVELS: [(&str, &str); 6] = [("comfort", "comfort"), ("comfort-1", "comfort_1"), ("comfort-2", "comfort_2"), ("eco", "eco"), ("frostprotection", "frost"), ("off", "off")];
const WATER_MODES: [(&str, &str); 3] = [("autoMode", "Auto"), ("manualEcoInactive", "Manuel"), ("manualEcoActive", "Éco")];
const HEAT_PUMP: [(&str, &str); 5] = [("stop", "Arrêt"), ("heating", "Chauffage"), ("cooling", "Rafraîchissement"), ("drying", "Déshumidification"), ("auto", "Auto")];
const AIR: [(&str, &str); 4] = [("auto", "Auto"), ("away", "Absence"), ("boost", "Boost"), ("high", "Cuisine")];
const HEAT_PUMP_MODE: &str = "io:PassAPCOperatingModeState";
const AUTO_SWITCH: &str = "core:HeatingCoolingAutoSwitchState";
const DEROGATION: &str = "core:DerogationOnOffState";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// The pilot-wire modes, without a setpoint.
    Levels,
    Radiator,
    Towels,
    Zone,
    HeatPump,
    /// The water of a heat pump or of a boiler.
    Water,
    /// A water heater of its own.
    Heater,
    Ventilation,
}

struct Device {
    url: String,
    name: String,
    class: String,
    widget: String,
    commands: Vec<String>,
    states: Vec<(String, Value)>,
    available: bool,
}

#[derive(Default)]
pub struct Setup(Vec<Device>);

/// What an order sends: the device, its commands, what it leads to.
pub type Order = (String, Vec<Value>, Vec<(String, Value)>);

fn address(url: &str) -> &str {
    url.split('#').next().unwrap_or(url)
}

fn part(url: &str) -> i64 {
    url.split_once('#').and_then(|(_, n)| n.parse().ok()).unwrap_or(0)
}

/// `io://1234-5678/9012#3` → `io-9012-3`.
fn reference(url: &str) -> String {
    let scheme = url.split("://").next().unwrap_or_default();
    let id = url.rsplit('/').next().unwrap_or_default().replace('#', "-");
    format!("{scheme}-{id}")
}

fn command(name: &str, value: impl Into<Value>) -> Value {
    let parameters = vec![value.into()];
    json!({"name": name, "parameters": parameters})
}

fn hp_side(mode: &str) -> Option<&'static str> {
    match mode {
        "heating" => Some("Heating"),
        "cooling" | "drying" => Some("Cooling"),
        _ => None,
    }
}

impl Device {
    fn of(d: &Value) -> Option<Device> {
        let either = |k: &str| text(d, k).or_else(|| text(&d["definition"], k)).unwrap_or_default();
        let commands = d["definition"]["commands"].as_array().into_iter().flatten().filter_map(|c| text(c, "commandName")).collect();
        let states = d["states"].as_array().into_iter().flatten().filter_map(|s| Some((text(s, "name")?, s["value"].clone()))).collect();
        Some(Device {
            url: text(d, "deviceURL")?,
            name: text(d, "label").unwrap_or_else(|| "Cozytouch".into()),
            class: either("uiClass"),
            widget: format!("{} {}", either("widget"), either("controllableName")),
            commands,
            states,
            available: d["available"].as_bool().unwrap_or(true),
        })
    }

    fn at(&self, name: &str) -> &Value {
        self.states.iter().find(|(n, _)| n == name).map_or(&Value::Null, |(_, v)| v)
    }

    fn word(&self, name: &str) -> &str {
        self.at(name).as_str().unwrap_or_default()
    }

    fn n(&self, name: &str) -> Option<f64> {
        number(self.at(name)).map(|v| round(v, 1))
    }

    fn takes(&self, name: &str) -> bool {
        self.commands.iter().any(|c| c == name)
    }

    /// The first of these states it has.
    fn first<'a>(&self, names: &[&'a str]) -> Option<&'a str> {
        names.iter().copied().find(|n| !self.at(n).is_null())
    }

    fn kind(&self) -> Option<Kind> {
        let main = part(&self.url) <= 1;
        Some(match self.class.as_str() {
            "WaterHeatingSystem" if self.water_mode().is_some() => Kind::Heater,
            "WaterHeatingSystem" if !self.at("core:DHWOnOffState").is_null() => Kind::Water,
            "HeatingSystem" if self.widget.contains("Zone") && !main => Kind::Zone,
            "HeatingSystem" if !self.at(HEAT_PUMP_MODE).is_null() => Kind::HeatPump,
            "HeatingSystem" if self.takes("setTowelDryerOperatingMode") => Kind::Towels,
            "HeatingSystem" if self.takes("setOperatingMode") && self.takes("setTargetTemperature") => Kind::Radiator,
            "HeatingSystem" if self.takes("setHeatingLevel") => Kind::Levels,
            "VentilationSystem" if self.takes("setAirDemandMode") => Kind::Ventilation,
            _ => return None,
        })
    }

    fn zone_control(&self) -> bool {
        self.widget.contains("ZoneControl")
    }

    fn water_mode(&self) -> Option<&'static str> {
        self.first(&["io:DHWModeState", "modbuslink:DHWModeState"])
    }

    fn water_target(&self) -> Option<&'static str> {
        let own = self.first(&["core:WaterTargetTemperatureState", "core:TargetTemperatureState"]);
        own.or_else(|| self.first(&["core:TargetDHWTemperatureState", "core:ComfortTargetDHWTemperatureState"]))
    }

    /// Whether its water is boosted; None when it has no boost.
    fn boosted(&self) -> Option<bool> {
        if self.takes("setBoostMode") {
            let s = self.first(&["io:DHWBoostModeState", "modbuslink:DHWBoostModeState"])?;
            return Some(matches!(self.word(s), "on" | "prog"));
        }
        if self.takes("setBoostOnOffState") {
            return Some(self.word("core:BoostOnOffState") == "on");
        }
        let flags = self.at("core:OperatingModeState");
        (self.takes("setCurrentOperatingMode") && flags.is_object()).then(|| flags["relaunch"].as_str() == Some("on"))
    }

    /// The mode of a radiator or a towel dryer.
    fn heats(&self) -> &'static str {
        let mode = self.word("core:OperatingModeState");
        match if mode.is_empty() { self.word("core:OnOffState") } else { mode } {
            "standby" | "off" | "" => "stop",
            "auto" | "internal" | "prog" => "auto",
            // « external » : the hand of the user on a towel dryer, a program elsewhere on others.
            "external" if self.kind() != Some(Kind::Towels) => "auto",
            _ => "heating",
        }
    }
}

impl Setup {
    pub fn take(&mut self, v: &Value) {
        self.0 = v.as_array().into_iter().flatten().filter_map(Device::of).collect();
    }

    pub fn expect(&mut self, url: &str, states: Vec<(String, Value)>) {
        if let Some(d) = self.0.iter_mut().find(|d| d.url == url) {
            for (name, value) in states {
                match d.states.iter_mut().find(|(n, _)| *n == name) {
                    Some(s) => s.1 = value,
                    None => d.states.push((name, value)),
                }
            }
        }
    }

    pub fn names(&self) -> Vec<String> {
        self.0.iter().filter(|d| d.kind().is_some()).map(|d| d.name.clone()).collect()
    }

    pub fn diagnostic(&self) -> Value {
        let one = |d: &Device| json!({"url": d.url, "class": d.class, "widget": d.widget, "commands": d.commands, "states": d.states.iter().map(|(n, v)| json!([n, v])).collect::<Vec<_>>()});
        self.0.iter().map(one).collect::<Vec<_>>().into()
    }

    fn main(&self, d: &Device) -> Option<&Device> {
        self.0.iter().find(|m| address(&m.url) == address(&d.url) && part(&m.url) == 1)
    }

    /// The temperature its probe reads: the part after a zone, any part of an appliance.
    fn probe(&self, d: &Device) -> Option<f64> {
        let own = self.0.iter().filter(|p| address(&p.url) == address(&d.url) && p.url != d.url && p.class == "TemperatureSensor");
        let zone = d.kind() == Some(Kind::Zone);
        own.filter(|p| !zone || part(&p.url) == part(&d.url) + 1).find_map(|p| p.n("core:TemperatureState"))
    }

    /// What a heat pump does: its zones follow it.
    fn side(&self, d: &Device) -> Option<&'static str> {
        hp_side(self.main(d)?.word(HEAT_PUMP_MODE))
    }

    fn zone_shown(&self, d: &Device, mode: &str, setpoint: Option<f64>, demand: bool) -> Shown {
        let state = json!({"on": mode != "stop", "mode": mode, "demand": demand && mode != "stop", "room_temp": self.probe(d), "setpoint": setpoint.filter(|_| mode != "stop")});
        shown(reference(&d.url), "climate.zone", "climate.zone@1", d.name.clone(), state)
    }

    pub fn shown(&self) -> Vec<Shown> {
        self.0.iter().filter(|d| d.available).filter_map(|d| Some((d, d.kind()?))).flat_map(|(d, k)| self.one(d, k)).collect()
    }

    fn one(&self, d: &Device, kind: Kind) -> Vec<Shown> {
        let r = reference(&d.url);
        let name = |label: &str| format!("{} – {label}", d.name);
        let mut out = vec![];
        match kind {
            Kind::Levels => {
                let level = d.word("io:TargetHeatingLevelState");
                if let Some((_, mode)) = LEVELS.iter().find(|(k, _)| *k == level) {
                    let modes: Vec<&str> = LEVELS.iter().map(|(_, m)| *m).collect();
                    out.push(shown(r, "climate.heater", "climate.heater@1", d.name.clone(), json!({"mode": mode, "modes": modes, "room_temp": self.probe(d)})));
                }
            }
            Kind::Radiator | Kind::Towels => {
                let mode = d.heats();
                // In auto, « target » stays the comfort.
                let effective = d.n("io:EffectiveTemperatureSetpointState").filter(|_| mode == "auto");
                let demand = d.n("io:CurrentWorkingRateState").map_or(d.word("core:RegulationModeState") == "increase", |w| w > 0.0);
                out.push(self.zone_shown(d, mode, effective.or(d.n("core:TargetTemperatureState")), demand));
                if d.takes("setTowelDryerTemporaryState") {
                    out.push(switch(format!("{r}/boost"), name("boost"), d.word("io:TowelDryerTemporaryStateState") == "boost"));
                }
            }
            Kind::Zone => {
                let side = self.side(d).or_else(|| ["Heating", "Cooling"].into_iter().find(|s| d.word(&format!("core:{s}OnOffState")) == "on"));
                let on = side.is_some_and(|s| d.word(&format!("core:{s}OnOffState")) == "on");
                let mode = match side.filter(|_| on) {
                    Some("Cooling") => "cooling",
                    Some(_) => "heating",
                    None => "stop",
                };
                out.push(self.zone_shown(d, mode, d.n("core:TargetTemperatureState"), on));
                if let Some(side) = self.side(d).filter(|_| on) {
                    out.push(switch(format!("{r}/program"), name("programme"), d.word(&format!("io:PassAPC{side}ModeState")) == "internalScheduling"));
                }
            }
            Kind::HeatPump => {
                let modes = self.pump_modes(d);
                let now = if d.word(AUTO_SWITCH) == "on" && d.word(HEAT_PUMP_MODE) != "stop" { "auto" } else { d.word(HEAT_PUMP_MODE) };
                if let Some((_, w)) = modes.iter().find(|(k, _)| *k == now) {
                    out.push(select(format!("{r}/mode"), name("mode"), w, &modes.iter().map(|(_, w)| *w).collect::<Vec<_>>()));
                }
            }
            Kind::Water | Kind::Heater => {
                if kind == Kind::Water {
                    out.push(switch(r.clone(), d.name.clone(), d.word("core:DHWOnOffState") == "on"));
                }
                if let Some(now) = d.water_mode().map(|s| d.word(s)) {
                    if let Some((_, w)) = WATER_MODES.iter().find(|(k, _)| *k == now) {
                        out.push(select(format!("{r}/mode"), name("mode"), w, &WATER_MODES.map(|(_, w)| w)));
                    }
                }
                if let Some(t) = d.water_target().and_then(|s| d.n(s)) {
                    out.push(number_of(format!("{r}/target"), name("température voulue"), t, self.water_range(d, kind), "°C"));
                }
                if let Some(b) = d.boosted() {
                    out.push(switch(format!("{r}/boost"), name("boost"), b));
                }
                if let Some(t) = d.first(&["io:MiddleWaterTemperatureState", "modbuslink:MiddleWaterTemperatureState", "core:TemperatureState"]).and_then(|s| d.n(s)) {
                    out.push(shown(format!("{r}/water"), "sensor", "environment.sensor@1", name("eau"), json!({"temperature": t})));
                }
                if let Some(v) = d.n("core:NumberOfShowerRemainingState") {
                    out.push(measure(format!("{r}/showers"), name("douches disponibles"), v, ""));
                }
            }
            Kind::Ventilation => {
                let now = d.word("io:AirDemandModeState");
                if let Some((_, w)) = AIR.iter().find(|(k, _)| *k == now) {
                    out.push(select(format!("{r}/air"), name("débit"), w, &AIR.map(|(_, w)| w)));
                }
            }
        }
        // Its counter is a part of its own, in Wh.
        let counter = self.0.iter().find(|p| address(&p.url) == address(&d.url) && !p.at("core:ElectricEnergyConsumptionState").is_null());
        let alone = !matches!(kind, Kind::Zone | Kind::Water);
        if let Some(wh) = counter.filter(|_| alone).and_then(|c| number(c.at("core:ElectricEnergyConsumptionState"))).filter(|v| *v > 0.0) {
            out.push(shown(format!("{}/energy", reference(&d.url)), "energy.meter", "energy.meter@1", name("consommation"), json!({"energy_in": round(wh / 1000.0, 2)})));
        }
        out
    }

    fn water_range(&self, d: &Device, kind: Kind) -> (f64, f64, f64) {
        let own = d.n("core:MinimalTemperatureManualModeState").zip(d.n("core:MaximalTemperatureManualModeState")).filter(|(a, b)| a < b);
        let (min, max) = own.unwrap_or(if kind == Kind::Water { (30.0, 65.0) } else { (50.0, 62.0) });
        (min, max, 1.0)
    }

    /// Drying and auto: only where each room is cooled apart.
    fn pump_modes(&self, d: &Device) -> Vec<(&'static str, &'static str)> {
        let auto = d.takes("setHeatingCoolingAutoSwitch") && !d.at(AUTO_SWITCH).is_null();
        HEAT_PUMP.into_iter().filter(|(k, _)| !matches!(*k, "drying" | "auto") || d.zone_control() && (*k != "auto" || auto)).collect()
    }

    pub fn order(&self, wanted: &str, trait_name: &str, params: &State) -> Result<Option<Order>> {
        let (r, what) = wanted.split_once('/').unwrap_or((wanted, ""));
        let Some((d, kind)) = self.0.iter().filter_map(|d| Some((d, d.kind()?))).find(|(d, _)| reference(&d.url) == r) else { return Ok(None) };
        let words = |on: bool| if on { "on" } else { "off" };
        let mut commands = vec![];
        let mut then: Vec<(String, Value)> = vec![];
        let mut tell = |state: &str, v: Value| then.push((state.to_string(), v));
        match (kind, what) {
            (Kind::Levels, "") => {
                let mode = params.get("mode").and_then(Value::as_str).unwrap_or_default();
                let Some((level, _)) = LEVELS.iter().find(|(_, m)| *m == mode) else { return Ok(None) };
                commands.push(command("setHeatingLevel", *level));
                tell("io:TargetHeatingLevelState", json!(level));
            }
            (Kind::Radiator | Kind::Towels, "") if trait_name == "climate.zone" => {
                let mut mode = d.heats();
                if let Some(m) = mode_of(params).filter(|m| *m != "on" || mode == "stop") {
                    let hand = if kind == Kind::Towels { "external" } else { "basic" };
                    let (sent, is) = match m {
                        "stop" => ("standby", "stop"),
                        "auto" => ("internal", "auto"),
                        "heating" | "on" => (hand, "heating"),
                        _ => return Ok(None),
                    };
                    commands.push(command(if kind == Kind::Towels { "setTowelDryerOperatingMode" } else { "setOperatingMode" }, sent));
                    tell("core:OperatingModeState", json!(sent));
                    mode = is;
                }
                if params.contains_key("setpoint") {
                    let t = asked(params, "setpoint", 7.0, 28.0, 0.5)?;
                    let derogates = mode == "auto" && d.takes("setDerogatedTargetTemperature");
                    commands.push(command(if derogates { "setDerogatedTargetTemperature" } else { "setTargetTemperature" }, t));
                    tell(if derogates { "io:EffectiveTemperatureSetpointState" } else { "core:TargetTemperatureState" }, json!(t));
                }
            }
            (Kind::Towels, "boost") => {
                let on = wants(params)?;
                let v = if on { "boost" } else { "permanentHeating" };
                commands.push(command("setTowelDryerTemporaryState", v));
                tell("io:TowelDryerTemporaryStateState", json!(v));
            }
            (Kind::Zone, "" | "program") => {
                let side = self.side(d).ok_or_else(|| Error::Invalid("Cozytouch: the heat pump is stopped, choose its mode first".into()))?;
                self.zone_order(d, side, what, params, &mut commands, &mut tell)?;
            }
            (Kind::HeatPump, "mode") => {
                let modes = self.pump_modes(d);
                let mode = modes[choice(params, &modes.iter().map(|(_, w)| *w).collect::<Vec<_>>())?].0;
                if modes.iter().any(|(k, _)| *k == "auto") {
                    commands.push(command("setHeatingCoolingAutoSwitch", words(mode == "auto")));
                    tell(AUTO_SWITCH, json!(words(mode == "auto")));
                }
                if mode != "auto" {
                    commands.push(command("setPassAPCOperatingMode", mode));
                    tell(HEAT_PUMP_MODE, json!(mode));
                }
            }
            (Kind::Water, "") => {
                let v = words(wants(params)?);
                commands.push(command("setDHWOnOffState", v));
                tell("core:DHWOnOffState", json!(v));
            }
            (Kind::Heater, "mode") => {
                let v = WATER_MODES[choice(params, &WATER_MODES.map(|(_, w)| w))?].0;
                commands.push(command("setDHWMode", v));
                tell(d.water_mode().unwrap_or_default(), json!(v));
            }
            (Kind::Water | Kind::Heater, "target") => {
                let Some(state) = d.water_target() else { return Ok(None) };
                let (min, max, step) = self.water_range(d, kind);
                if d.water_mode().is_some_and(|s| d.word(s) == "autoMode") {
                    return Err(Error::Invalid("Cozytouch: in its automatic mode, the water heater chooses its temperature itself".into()));
                }
                let t = asked(params, "value", min, max, step)?;
                let known = ["setTargetTemperature", "setTargetDHWTemperature", "setComfortTargetDHWTemperature"];
                let Some(name) = known.into_iter().find(|c| d.takes(c)) else { return Ok(None) };
                commands.push(command(name, t as i64));
                tell(state, json!(t));
            }
            (Kind::Water | Kind::Heater, "boost") => {
                let on = wants(params)?;
                if d.takes("setBoostMode") {
                    commands.push(command("setBoostMode", words(on)));
                    tell(d.first(&["io:DHWBoostModeState", "modbuslink:DHWBoostModeState"]).unwrap_or_default(), json!(words(on)));
                } else if d.takes("setBoostOnOffState") {
                    commands.push(command("setBoostOnOffState", words(on)));
                    tell("core:BoostOnOffState", json!(words(on)));
                } else if d.boosted().is_some() {
                    // It counts in days: one.
                    if on && d.takes("setBoostModeDuration") {
                        commands.push(command("setBoostModeDuration", 1));
                    }
                    let absence = d.at("core:OperatingModeState")["absence"].as_str().unwrap_or("off");
                    let flags = json!({"relaunch": words(on), "absence": absence});
                    commands.push(command("setCurrentOperatingMode", flags.clone()));
                    tell("core:OperatingModeState", flags);
                } else {
                    return Ok(None);
                }
            }
            (Kind::Ventilation, "air") => {
                let v = AIR[choice(params, &AIR.map(|(_, w)| w))?].0;
                commands.push(command("setAirDemandMode", v));
                tell("io:AirDemandModeState", json!(v));
            }
            _ => return Ok(None),
        }
        Ok((!commands.is_empty()).then(|| (d.url.clone(), commands, then)))
    }

    /// A zone of a heat pump: it goes on or off for what the pump does, with a setpoint that holds
    /// for a while under its program.
    fn zone_order(&self, d: &Device, side: &str, what: &str, params: &State, commands: &mut Vec<Value>, tell: &mut impl FnMut(&str, Value)) -> Result<()> {
        let (on_off, mode_state) = (format!("core:{side}OnOffState"), format!("io:PassAPC{side}ModeState"));
        let by_hand = if self.main(d).is_some_and(Device::zone_control) { "manu" } else { "comfort" };
        if what == "program" {
            let v = if wants(params)? { "internalScheduling" } else { by_hand };
            if d.word(DEROGATION) == "on" {
                commands.push(command("setDerogationOnOffState", "off"));
                tell(DEROGATION, json!("off"));
            }
            commands.push(command(&format!("setPassAPC{side}Mode"), v));
            tell(&mode_state, json!(v));
            return Ok(());
        }
        if let Some(m) = mode_of(params) {
            let on = match (m, side) {
                ("stop", _) => "off",
                ("on", _) | ("heating", "Heating") | ("cooling", "Cooling") => "on",
                _ => return Err(Error::Invalid("Cozytouch: a zone follows its heat pump, change the mode of the heat pump".into())),
            };
            commands.push(command(&format!("set{side}OnOffState"), on));
            tell(&on_off, json!(on));
        }
        if params.contains_key("setpoint") {
            let t = asked(params, "setpoint", 7.0, 30.0, 0.5)?;
            let plain = format!("set{side}TargetTemperature");
            match d.word(&mode_state) {
                _ if d.word(DEROGATION) == "on" => commands.push(command("setDerogatedTargetTemperature", t)),
                "internalScheduling" => {
                    commands.push(command("setDerogatedTargetTemperature", t));
                    commands.push(command("setDerogationOnOffState", "on"));
                    tell(DEROGATION, json!("on"));
                }
                "eco" => commands.push(command(&format!("setEco{side}TargetTemperature"), t)),
                "manu" if d.takes(&plain) => commands.push(command(&plain, t)),
                _ => commands.push(command(&format!("setComfort{side}TargetTemperature"), t)),
            }
            tell("core:TargetTemperatureState", json!(t));
        }
        Ok(())
    }
}

/// The mode asked, or « on »; none when only a setpoint is.
fn mode_of(params: &State) -> Option<&str> {
    params.get("mode").and_then(Value::as_str).or_else(|| params.get("on").and_then(Value::as_bool).map(|on| if on { "on" } else { "stop" }))
}
