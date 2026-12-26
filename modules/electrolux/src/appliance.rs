//! What an appliance tells, by what it says it can do, and what may be asked of it. Nothing that
//! heats is ever started from Breezone.

use breezone_module_sdk::{json, Error, Result, State, Value};
use cloud_account::{asked, choice, flag, measure, number, number_of, round, select, shown, switch, text, wants, Shown};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Family {
    /// Washing machines, washer-dryers and dryers: a program that ends.
    Laundry,
    Dishwasher,
    Oven,
    Hob,
    Hood,
    Fridge,
    Air,
    Purifier,
    Dehumidifier,
    Robot,
    Other,
}

use Family::*;

/// The modes of an air conditioner: Electrolux's word, Breezone's.
const AIR_MODES: [(&str, &str); 6] = [("AUTO", "auto"), ("COOL", "cooling"), ("HEAT", "heating"), ("DRY", "dry"), ("FANONLY", "fan"), ("FAN", "fan")];

const WORDS: &[(&str, &str)] = &[
    ("AUTO", "Auto"),
    ("SMART", "Auto"),
    ("MANUAL", "Manuel"),
    ("QUIET", "Silencieux"),
    ("LOW", "Lente"),
    ("MIDDLE", "Moyenne"),
    ("MEDIUM", "Moyenne"),
    ("HIGH", "Rapide"),
    ("TURBO", "Turbo"),
    ("PREWASH", "Prélavage"),
    ("WASH", "Lavage"),
    ("MAINWASH", "Lavage principal"),
    ("RINSE", "Rinçage"),
    ("HOTRINSE", "Rinçage chaud"),
    ("COLDRINSE", "Rinçage froid"),
    ("EXTRARINSE", "Rinçage supplémentaire"),
    ("SPIN", "Essorage"),
    ("DRAIN", "Vidange"),
    ("STEAM", "Vapeur"),
    ("DRY", "Séchage"),
    ("DRYING", "Séchage"),
    ("ADO_DRYING", "Séchage, porte ouverte"),
    ("COOL", "Refroidissement"),
    ("ANTICREASE", "Anti-froissage"),
    ("GOOD", "Bon"),
    ("CLEAN", "À nettoyer"),
    ("CHANGE", "À changer"),
    ("BUY", "À commander"),
];

/// A word of Electrolux, as told: `COTTON_PR_ECO40-60` → « Eco40-60 ».
fn word(code: &str) -> String {
    let upper = code.trim().to_uppercase();
    if let Some((_, fr)) = WORDS.iter().find(|(k, _)| *k == upper) {
        return (*fr).into();
    }
    let tail = upper.split_once("_PR_").map_or(upper.as_str(), |(_, t)| t).replace('_', " ").to_lowercase();
    let mut c = tail.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

pub struct Appliance {
    pub id: String,
    pub name: String,
    kind: String,
    family: Family,
    /// What it can do, by path (`fridge/targetTemperatureC`).
    able: BTreeMap<String, Value>,
    said: Value,
    connected: bool,
    pub until: i64,
}

fn family(kind: &str, device: &str) -> Family {
    match kind {
        "WM" | "WD" | "TD" => return Laundry,
        "DW" => return Dishwasher,
        "OV" | "SO" => return Oven,
        "HB" => return Hob,
        "HD" => return Hood,
        "CR" => return Fridge,
        "AC" | "CA" | "AZUL" | "BOGONG" | "PANTHER" | "TELICA" | "DAM_AC" => return Air,
        "FUJI" | "MUJU" | "PUREA9" | "VERBIER" | "WELLA5" | "WELLA7" => return Purifier,
        "DH" | "HUSKY" => return Dehumidifier,
        "700SERIES" | "PUREI9" | "GORDIAS" | "CYBELE" => return Robot,
        _ => {}
    }
    let has = |words: &[&str]| words.iter().any(|w| device.contains(w));
    match () {
        // « DISH_WASHER » is one of them too.
        () if has(&["DISH"]) => Dishwasher,
        () if has(&["WASH", "DRYER"]) => Laundry,
        () if has(&["OVEN"]) => Oven,
        () if has(&["HOB"]) => Hob,
        () if has(&["HOOD"]) => Hood,
        () if has(&["FRIDGE", "FREEZER", "REFRIGERATOR", "MULTIDOOR"]) => Fridge,
        () if has(&["AIR_CONDITIONER"]) => Air,
        () if has(&["PURIFIER"]) => Purifier,
        () if has(&["DEHUMIDIFIER"]) => Dehumidifier,
        () if has(&["VACUUM"]) => Robot,
        () => Other,
    }
}

fn family_name(f: Family, kind: &str) -> &'static str {
    match f {
        Laundry if kind == "TD" => "Sèche-linge",
        Laundry => "Lave-linge",
        Dishwasher => "Lave-vaisselle",
        Oven => "Four",
        Hob => "Table de cuisson",
        Hood => "Hotte",
        Fridge => "Réfrigérateur",
        Air => "Climatiseur",
        Purifier => "Purificateur",
        Dehumidifier => "Déshumidificateur",
        Robot => "Aspirateur",
        Other => "Appareil Electrolux",
    }
}

fn flatten(node: &Value, prefix: &str, out: &mut BTreeMap<String, Value>) {
    for (k, v) in node.as_object().into_iter().flatten() {
        let path = if prefix.is_empty() { k.clone() } else { format!("{prefix}/{k}") };
        if v["access"].is_string() || v["type"].as_str().is_some_and(|t| t != "object") {
            out.insert(path, v.clone());
        } else if v["type"].as_str() == Some("object") {
            flatten(&v["properties"], &path, out);
        } else if v.is_object() {
            flatten(v, &path, out);
        }
    }
}

fn status_word(state: &str) -> &'static str {
    match state {
        "OFF" => "Éteint",
        "IDLE" => "Inactif",
        "READY_TO_START" => "Prêt",
        "DELAYED_START" => "Départ différé",
        "RUNNING" => "En marche",
        "PAUSED" => "En pause",
        "END_OF_CYCLE" => "Terminé",
        "ALARM" | "ALERT" => "En alerte",
        _ => "Inconnu",
    }
}

fn words(all: &[(String, String)]) -> Vec<&str> {
    all.iter().map(|(_, w)| w.as_str()).collect()
}

type Orders = Vec<(String, Value)>;

impl Appliance {
    pub fn new(id: String, entry: &Value, info: &Value) -> Self {
        let kind = text(entry, "applianceType").unwrap_or_default().to_uppercase();
        let family = family(&kind, &text(&info["applianceInfo"], "deviceType").unwrap_or_default().to_uppercase());
        let mut able = BTreeMap::new();
        flatten(&info["capabilities"], "", &mut able);
        let name = text(entry, "applianceName").unwrap_or_else(|| family_name(family, &kind).into());
        Appliance { id, name, kind, family, able, said: Value::Null, connected: false, until: 0 }
    }

    pub fn take(&mut self, state: &Value) {
        self.said = state["properties"]["reported"].clone();
        let told = self.word("connectivityState").or_else(|| self.word("airConditioner/connectivityState")).or_else(|| text(state, "connectionState"));
        self.connected = told.is_none_or(|c| c.eq_ignore_ascii_case("connected"));
    }

    pub fn diagnostic(&self) -> Value {
        json!({"kind": self.kind, "able": self.able, "said": self.said})
    }

    fn at(&self, path: &str) -> &Value {
        path.split('/').fold(&self.said, |v, k| &v[k])
    }

    fn set(&mut self, path: &str, value: Value) {
        let slot = path.split('/').fold(&mut self.said, |v, k| {
            if !v.is_object() {
                *v = json!({});
            }
            &mut v[k]
        });
        *slot = value;
    }

    /// What a command leads to, until the appliance tells it.
    pub fn expect(&mut self, path: &str, value: &Value) {
        let then = match value.as_str().unwrap_or_default().to_uppercase().as_str() {
            "ON" | "START" | "RESUME" => "RUNNING",
            "OFF" | "STOPRESET" => "OFF",
            "PAUSE" => "PAUSED",
            _ => return self.set(path, value.clone()),
        };
        match path.strip_suffix("executeCommand") {
            Some(of) => self.set(&format!("{of}applianceState"), json!(then)),
            None => self.set(path, value.clone()),
        }
    }

    fn word(&self, path: &str) -> Option<String> {
        self.at(path).as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
    }

    fn upper(&self, path: &str) -> String {
        self.word(path).unwrap_or_default().to_uppercase()
    }

    fn n(&self, path: &str) -> Option<f64> {
        number(self.at(path))
    }

    fn values(&self, path: &str) -> Vec<String> {
        let on = |v: &Value| v["disabled"].as_bool() != Some(true);
        self.able.get(path).and_then(|c| c["values"].as_object()).into_iter().flatten().filter(|(_, v)| on(v)).map(|(k, _)| k.clone()).collect()
    }

    /// The word this appliance has for one of ours, whatever its case.
    fn own(&self, path: &str, wanted: &str) -> Option<String> {
        self.values(path).into_iter().find(|v| v.eq_ignore_ascii_case(wanted))
    }

    fn writable(&self, path: &str) -> bool {
        self.able.get(path).is_some_and(|c| c["access"].as_str().is_some_and(|a| a.contains("write")))
    }

    fn range(&self, path: &str) -> Option<(f64, f64, f64)> {
        let c = self.able.get(path)?;
        let of = |k: &str| number(&c[k]);
        let bounds = c["range"].as_array().filter(|r| r.len() >= 2).and_then(|r| Some((number(&r[0])?, number(&r[1])?, r.get(2).and_then(number))));
        let (min, max, step) = bounds.or_else(|| Some((of("min")?, of("max")?, of("step")))).or_else(|| {
            let all: Vec<f64> = self.values(path).iter().filter_map(|v| v.parse().ok()).collect();
            Some((all.iter().copied().reduce(f64::min)?, all.iter().copied().reduce(f64::max)?, None))
        })?;
        (min < max).then_some((min, max, step.filter(|s| *s > 0.0).unwrap_or(1.0)))
    }

    /// Its cavities or compartments: a prefix of paths, and how each is called.
    fn zones(&self) -> Vec<(&'static str, &'static str)> {
        let all: &[(&str, &str)] = match self.family {
            Oven => &[("upperOven", "four du haut"), ("bottomOven", "four du bas")],
            Fridge => &[("fridge", "réfrigérateur"), ("freezer", "congélateur"), ("extraCavity", "troisième zone")],
            _ => &[],
        };
        let found: Vec<_> = all.iter().filter(|(z, _)| self.able.keys().any(|k| k.starts_with(&format!("{z}/")))).copied().collect();
        if found.is_empty() && self.family == Oven {
            vec![("", "")]
        } else {
            found
        }
    }

    /// The paths of an air conditioner: state, on and off, mode, setpoint, fan, room.
    fn air(&self) -> [&'static str; 6] {
        if self.able.contains_key("airConditioner/mode") || self.able.contains_key("airConditioner/executeCommand") {
            ["airConditioner/applianceState", "airConditioner/executeCommand", "airConditioner/mode", "airConditioner/targetTemperature", "airConditioner/fanMode", "temperature"]
        } else {
            ["applianceState", "executeCommand", "mode", "targetTemperatureC", "fanSpeedSetting", "ambientTemperatureC"]
        }
    }

    fn timed(&self) -> bool {
        matches!(self.family, Laundry | Dishwasher)
    }

    /// What may be asked of its program. A machine that dries heats: it is stopped, not started.
    fn commands(&self) -> Vec<(&'static str, &'static str, &'static str)> {
        let all: &[(&str, &str, &str)] = match self.family {
            Dishwasher => &[("pause", "PAUSE", "pause"), ("resume", "RESUME", "reprendre"), ("stop", "STOPRESET", "arrêter")],
            Laundry if self.kind == "WM" => &[("start", "START", "démarrer"), ("pause", "PAUSE", "pause"), ("resume", "RESUME", "reprendre"), ("stop", "STOPRESET", "arrêter")],
            Laundry => &[("pause", "PAUSE", "pause"), ("stop", "STOPRESET", "arrêter")],
            _ => &[],
        };
        all.iter().filter(|(_, c, _)| self.own("executeCommand", c).is_some()).copied().collect()
    }

    fn alerts(&self) -> Vec<String> {
        let paths = std::iter::once("alerts".to_string()).chain(self.zones().into_iter().filter(|(z, _)| !z.is_empty()).map(|(z, _)| format!("{z}/alerts")));
        let mut out: Vec<String> = vec![];
        for path in paths {
            for a in self.at(&path).as_array().into_iter().flatten() {
                let code = a.as_str().or_else(|| a["code"].as_str()).map(word).or_else(|| a["code"].as_i64().map(|c| format!("Code {c}")));
                out.extend(code.filter(|c| !out.contains(c)));
            }
        }
        out
    }

    pub fn shown(&self) -> Vec<Shown> {
        if self.family == Robot {
            return self.robot();
        }
        let id = &self.id;
        let name = |label: &str| format!("{} – {label}", self.name);
        let state = self.upper(if self.family == Air { self.air()[0] } else { "applianceState" });
        let mut out = vec![];
        let told = if !self.connected {
            "Déconnecté".to_string()
        } else if state.is_empty() {
            let zones = self.zones();
            let busy = zones.iter().map(|(z, _)| self.upper(&format!("{z}/applianceState"))).find(|s| !s.is_empty() && s != "OFF");
            status_word(busy.as_deref().unwrap_or(if self.family == Fridge { "RUNNING" } else { "OFF" })).into()
        } else {
            status_word(&state).into()
        };
        let busy = matches!(state.as_str(), "RUNNING" | "PAUSED" | "DELAYED_START");
        let left = self.n("timeToEnd").filter(|s| self.timed() && busy && *s > 0.0).map(|s| (s / 60.0).round());
        out.push(shown(format!("{id}/state"), "sensor", "generic.sensor@1", name("état"), json!({"text": told, "value": left, "unit": left.map(|_| "min")})));
        if !self.connected {
            return out;
        }
        let alerts = self.alerts();
        let mut alert = flag(format!("{id}/alert"), name("alerte"), !alerts.is_empty());
        if !alerts.is_empty() {
            alert.state.insert("text".into(), json!(alerts.join(", ")));
        }
        out.push(alert);
        if self.timed() {
            let said = |path: &str| {
                self.word(path)
                    .filter(|w| busy && !["UNAVAILABLE", "NONE", "KEY_ERROR"].contains(&w.to_uppercase().as_str()) && !w.to_uppercase().contains("HIDDEN"))
                    .map(|w| word(&w))
            };
            let program: Vec<String> = [said("userSelections/programUID"), said("cyclePhase")].into_iter().flatten().collect();
            out.push(shown(
                format!("{id}/program"),
                "sensor",
                "generic.sensor@1",
                name("programme"),
                json!({"text": if program.is_empty() { "—".into() } else { program.join(" – ") }}),
            ));
            for (key, _, label) in self.commands() {
                out.push(shown(format!("{id}/{key}"), "generic.button", "generic.button@1", name(label), json!({})));
            }
        }
        let door = |path: &str, reference: String, title: String| {
            let open = match self.upper(path).as_str() {
                "OPEN" => true,
                "CLOSED" => false,
                _ => return None,
            };
            Some(shown(reference, "sensor.contact", "sensor.contact@1", title, json!({"open": open})))
        };
        if self.zones().is_empty() {
            out.extend(door("doorState", format!("{id}/door"), name("porte")));
        }
        for (z, label) in self.zones() {
            let path = |k: &str| if z.is_empty() { k.to_string() } else { format!("{z}/{k}") };
            let reference = |k: &str| if z.is_empty() { format!("{id}/{k}") } else { format!("{id}/{z}.{k}") };
            let title = |what: &str| if z.is_empty() { name(what) } else { name(&format!("{label}, {what}")) };
            if let Some(t) = self.n(&path("displayTemperatureC")) {
                out.push(shown(reference("temperature"), "sensor", "environment.sensor@1", title("température"), json!({"temperature": round(t, 1)})));
            }
            if let Some(t) = self.n(&path("targetTemperatureC")) {
                match self.range(&path("targetTemperatureC")).filter(|_| self.family == Fridge && self.writable(&path("targetTemperatureC"))) {
                    Some(range) => out.push(number_of(reference("target"), title("température voulue"), t, range, "°C")),
                    None => out.push(measure(reference("target"), title("température voulue"), t, "°C")),
                }
            }
            if self.own(&path("fastMode"), "ON").is_some() && self.family == Fridge {
                out.push(switch(reference("fast"), title("froid rapide"), self.upper(&path("fastMode")) == "ON"));
            }
            if let Some(on) = self.at(&path("cavityLight")).as_bool() {
                out.push(switch(reference("light"), title("éclairage"), on));
            }
            if let Some(m) = self.n(&path("timeToEnd")).filter(|s| *s > 0.0 && self.family == Oven && self.upper(&path("applianceState")) == "RUNNING") {
                out.push(measure(reference("left"), title("temps restant"), (m / 60.0).round(), "min"));
            }
            out.extend(door(&path("doorState"), reference("door"), title("porte")));
        }
        match self.family {
            Air => self.air_shown(&mut out),
            Purifier => {
                if let Some(fan) = self.fan() {
                    out.push(shown(id.clone(), "fan", "fan@1", self.name.clone(), fan));
                }
            }
            Dehumidifier if self.able.contains_key("executeCommand") => out.push(switch(format!("{id}/on"), self.name.clone(), !matches!(state.as_str(), "OFF" | ""))),
            _ => {}
        }
        let first = |paths: &[&str]| paths.iter().find_map(|p| self.n(p)).map(|v| round(v, 1));
        if matches!(self.family, Purifier | Dehumidifier | Fridge) {
            let (t, h, co2) = (first(&["Temp"]), first(&["Humidity", "sensorHumidity"]), first(&["CO2", "ECO2"]));
            if t.or(h).or(co2).is_some() {
                out.push(shown(format!("{id}/air"), "sensor", "environment.sensor@1", name("air"), json!({"temperature": t, "humidity": h, "co2": co2.map(|c| c as i64)})));
            }
        }
        for (paths, key, label, unit) in [
            (["PM2_5", "PM2_5_approximate"], "pm25", "particules PM2,5", "µg/m³"),
            (["PM10", ""], "pm10", "particules PM10", "µg/m³"),
            (["TVOC", ""], "tvoc", "composés organiques volatils", "ppb"),
            (["FilterLife", "FilterLife_1"], "filter", "filtre restant", "%"),
        ] {
            if let Some(v) = first(&paths) {
                out.push(measure(format!("{id}/{key}"), name(label), v, unit));
            }
        }
        for (path, label) in [("filterState", "filtre"), ("waterFilterState", "filtre à eau"), ("airFilterState", "filtre à air")] {
            if let Some(w) = self.word(path) {
                out.push(shown(format!("{id}/{path}"), "sensor", "generic.sensor@1", name(label), json!({"text": word(&w)})));
            }
        }
        out
    }

    fn air_shown(&self, out: &mut Vec<Shown>) {
        let [state, _, mode, target, fan, room] = self.air();
        let now = self.upper(mode);
        let on = !matches!(self.upper(state).as_str(), "" | "OFF") && now != "OFF";
        let word_of = AIR_MODES.iter().find(|(k, _)| *k == now.replace('_', "")).map(|(_, m)| *m);
        out.push(shown(
            self.id.clone(),
            "climate.zone",
            "climate.zone@1",
            self.name.clone(),
            json!({"on": on, "demand": on, "mode": if on { word_of } else { Some("stop") }, "setpoint": self.n(target), "room_temp": self.n(room)}),
        ));
        let speeds = self.speeds();
        if let Some((_, w)) = speeds.iter().find(|(v, _)| v.eq_ignore_ascii_case(&self.upper(fan))) {
            out.push(select(format!("{}/fan", self.id), format!("{} – ventilation", self.name), w, &words(&speeds)));
        }
    }

    fn speeds(&self) -> Vec<(String, String)> {
        self.values(self.air()[4]).into_iter().map(|v| (v.clone(), word(&v))).collect()
    }

    fn presets(&self) -> Vec<(String, String)> {
        self.values("Workmode").into_iter().filter(|v| !v.eq_ignore_ascii_case("PowerOff")).map(|v| (v.clone(), word(&v))).collect()
    }

    fn fan(&self) -> Option<Value> {
        let mode = self.word("Workmode");
        let on = match (&mode, self.able.contains_key("executeCommand")) {
            (_, true) => self.upper("applianceState") == "RUNNING",
            (Some(m), _) => !m.eq_ignore_ascii_case("PowerOff"),
            _ => return None,
        };
        let presets = self.presets();
        let speed = self.range("Fanspeed").and_then(|(_, max, _)| Some((self.n("Fanspeed")? / max * 100.0).round().clamp(0.0, 100.0) as i64));
        let preset = presets.iter().find(|(v, _)| Some(v) == mode.as_ref()).map(|(_, w)| w);
        let words: Vec<&String> = presets.iter().map(|(_, w)| w).collect();
        Some(json!({"on": on, "speed": speed, "preset": preset, "presets": words}))
    }

    fn robot(&self) -> Vec<Shown> {
        let docked = matches!(self.word("chargingStatus").as_deref(), Some("charging" | "fullyCharged")) || self.at("inCharger").as_bool() == Some(true);
        let status = match (self.n("robotStatus").map(|s| s as i64), self.word("state").as_deref()) {
            _ if !self.connected => "idle",
            (Some(1 | 3), _) | (None, Some("inProgress" | "vacuuming" | "mopping" | "vaccumAndMopping" | "pitStop")) => "cleaning",
            (Some(2 | 4 | 6 | 8), _) | (None, Some("paused")) => "paused",
            (Some(5 | 7), _) | (None, Some("goingHome")) => "returning",
            (Some(9 | 10 | 12), _) | (None, Some("stationAction")) => "docked",
            (Some(11), _) => "error",
            _ if docked => "docked",
            _ => "idle",
        };
        // The Pure i9 counts its battery in sixths.
        let battery = self.n("batteryStatus").map(|b| if self.kind == "PUREI9" { b.clamp(0.0, 6.0) / 6.0 * 100.0 } else { b.clamp(0.0, 100.0) }.round() as i64);
        vec![shown(self.id.clone(), "vacuum", "vacuum@1", self.name.clone(), json!({"status": status, "battery": battery}))]
    }

    /// What to send for a command: paths and values. None when it is not one of its.
    pub fn order(&self, part: &str, action: &str, params: &State) -> Result<Option<Orders>> {
        if !self.connected {
            return Err(Error::Unreachable(format!("{} is not connected", self.name)));
        }
        let one = |path: &str, v: Value| Ok(Some(vec![(path.to_string(), v)]));
        let on_off = |path: &str, on: bool| self.own(path, if on { "ON" } else { "OFF" }).map(|v| (path.to_string(), json!(v)));
        if self.family == Robot {
            let old = self.kind == "PUREI9";
            let paused = matches!(self.n("robotStatus").map(|s| s as i64), Some(2 | 4 | 6 | 8)) || self.word("state").as_deref() == Some("paused");
            let command = match (action, old) {
                ("start", true) => "play",
                ("pause", true) => "pause",
                ("stop", true) => "stop",
                ("dock", true) => "home",
                ("start", _) if paused => "resumeClean",
                ("start", _) => "startGlobalClean",
                ("pause", _) => "pauseClean",
                ("stop", _) => "stopClean",
                ("dock", _) => "startGoToCharger",
                _ => return Ok(None),
            };
            return one(if old { "CleaningCommand" } else { "cleaningCommand" }, json!(command));
        }
        if let Some((_, command, _)) = self.commands().into_iter().find(|(k, ..)| *k == part) {
            if self.word("remoteControl").is_some_and(|r| !r.eq_ignore_ascii_case("ENABLED")) {
                return Err(Error::Invalid(format!("{}: allow the remote control on the appliance first", self.name)));
            }
            return match self.own("executeCommand", command) {
                Some(v) if action == "press" => one("executeCommand", json!(v)),
                _ => Ok(None),
            };
        }
        if action != "set" {
            return Ok(None);
        }
        match (self.family, part.split_once('.')) {
            (Fridge, Some((z, what))) if self.zones().iter().any(|(k, _)| *k == z) => match what {
                "target" => {
                    let path = format!("{z}/targetTemperatureC");
                    let Some((min, max, step)) = self.range(&path).filter(|_| self.writable(&path)) else { return Ok(None) };
                    one(&path, json!(asked(params, "value", min, max, step)?))
                }
                "fast" => Ok(on_off(&format!("{z}/fastMode"), wants(params)?).map(|o| vec![o])),
                _ => Ok(None),
            },
            (Oven, _) if part.rsplit('.').next() == Some("light") => {
                let path = part.split_once('.').map_or("cavityLight".to_string(), |(z, _)| format!("{z}/cavityLight"));
                if self.writable(&path) {
                    one(&path, json!(wants(params)?))
                } else {
                    Ok(None)
                }
            }
            (Dehumidifier, _) if part == "on" => Ok(on_off("executeCommand", wants(params)?).map(|o| vec![o])),
            (Air, _) => self.air_order(part, params),
            (Purifier, _) if part.is_empty() => self.fan_order(params),
            _ => Ok(None),
        }
    }

    fn air_order(&self, part: &str, params: &State) -> Result<Option<Orders>> {
        let [_, execute, mode, target, fan, _] = self.air();
        if part == "fan" {
            let speeds = self.speeds();
            let v = &speeds[choice(params, &words(&speeds))?].0;
            return Ok(Some(vec![(fan.into(), json!(v))]));
        }
        if !part.is_empty() {
            return Ok(None);
        }
        let mut out = vec![];
        let wanted = params.get("mode").and_then(Value::as_str);
        let on = params.get("on").and_then(Value::as_bool).or_else(|| wanted.map(|m| m != "stop"));
        if let Some(v) = on.and_then(|on| self.own(execute, if on { "ON" } else { "OFF" })) {
            out.push((execute.to_string(), json!(v)));
        }
        if let Some(m) = wanted.filter(|m| *m != "stop") {
            let v = self.values(mode).into_iter().find(|v| AIR_MODES.iter().any(|(k, b)| *b == m && *k == v.to_uppercase().replace('_', "")));
            out.push((mode.into(), json!(v.ok_or_else(|| Error::Unsupported(format!("{}: {m}", self.name)))?)));
        }
        if params.contains_key("setpoint") {
            let (min, max, step) = self.range(target).unwrap_or((16.0, 30.0, 1.0));
            out.push((target.into(), json!(asked(params, "setpoint", min, max, step)?)));
        }
        Ok((!out.is_empty()).then_some(out))
    }

    fn fan_order(&self, params: &State) -> Result<Option<Orders>> {
        let mut out = vec![];
        let presets = self.presets();
        let speed = params.get("speed").and_then(Value::as_f64);
        let on = params.get("on").and_then(Value::as_bool).or_else(|| speed.map(|s| s > 0.0));
        let running = self.fan().is_some_and(|f| f["on"].as_bool() == Some(true));
        let own = |w: &str| self.own("Workmode", w);
        if let Some(on) = on.filter(|on| *on != running) {
            let v = match self.own("executeCommand", if on { "ON" } else { "OFF" }) {
                Some(v) => ("executeCommand".to_string(), json!(v)),
                None if on => ("Workmode".into(), json!(own("AUTO").or_else(|| own("SMART")).or_else(|| own("MANUAL")).unwrap_or_else(|| "Auto".into()))),
                None => ("Workmode".into(), json!(own("PowerOff").unwrap_or_else(|| "PowerOff".into()))),
            };
            out.push(v);
        }
        if let Some(p) = params.get("preset").and_then(Value::as_str) {
            let (v, _) = presets.iter().find(|(_, w)| w == p).ok_or_else(|| Error::Invalid(format!("{p}: no such choice")))?;
            out.push(("Workmode".into(), json!(v)));
        }
        if let Some((s, (min, max, _))) = speed.filter(|s| *s > 0.0).zip(self.range("Fanspeed")) {
            // Only its manual mode takes a speed.
            if let Some(m) = own("MANUAL").filter(|m| self.word("Workmode").as_ref() != Some(m)) {
                out.push(("Workmode".into(), json!(m)));
            }
            out.push(("Fanspeed".into(), json!((s / 100.0 * max).round().clamp(min.max(1.0), max) as i64)));
        }
        Ok((!out.is_empty()).then_some(out))
    }
}
