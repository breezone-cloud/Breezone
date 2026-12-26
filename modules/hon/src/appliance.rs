//! What an appliance tells and takes, by its kind. Nothing that heats is started from Breezone:
//! dryers, dishwashers and ovens are only paused and stopped.

use crate::orders::{written, Command, Param, Sent};
use breezone_module_sdk::{json, Error, Result, State, Value};
use cloud_account::{asked, choice, flag, measure, number, number_of, round, select, shown, switch, text, wants, Shown};
use std::collections::BTreeMap;

/// hOn's modes of an air conditioner, Breezone's.
const AIR_MODES: [(&str, &str); 7] = [("0", "auto"), ("1", "cooling"), ("2", "dry"), ("3", "dry"), ("4", "heating"), ("5", "fan"), ("6", "fan")];
const SPEEDS: [(&str, &str); 5] = [("5", "Auto"), ("4", "Auto"), ("3", "Lente"), ("2", "Moyenne"), ("1", "Rapide")];
/// The switches of an air conditioner: reference, parameter, its value on, label.
const AIR_SWITCHES: [(&str, &str, &str, &str); 4] = [
    ("swing", "windDirectionVertical", "8", "balayage vertical"),
    ("swing_h", "windDirectionHorizontal", "7", "balayage horizontal"),
    ("quiet", "muteStatus", "1", "silencieux"),
    ("boost", "rapidMode", "1", "turbo"),
];
/// The modes of a fridge: reference, parameter, label.
const COLD: [(&str, &str, &str); 4] = [
    ("super_cool", "quickModeZ1", "froid rapide"),
    ("super_freeze", "quickModeZ2", "congélation rapide"),
    ("holiday", "holidayMode", "vacances"),
    ("auto", "intelligenceMode", "réglage automatique"),
];

pub struct Appliance {
    pub id: String,
    pub mac: String,
    pub kind: String,
    pub name: String,
    pub entry: Value,
    able: Value,
    programs: Vec<Command>,
    said: BTreeMap<String, String>,
    connected: bool,
    /// The program chosen for the next start.
    chosen: Option<String>,
    pub until: i64,
}

fn kind_name(kind: &str) -> &'static str {
    match kind {
        "WM" => "Lave-linge",
        "WD" => "Lave-linge séchant",
        "TD" => "Sèche-linge",
        "DW" => "Lave-vaisselle",
        "OV" => "Four",
        "AC" => "Climatiseur",
        "REF" => "Réfrigérateur",
        "FRE" => "Congélateur",
        "WC" => "Cave à vin",
        "WH" => "Chauffe-eau",
        "AP" => "Purificateur",
        "HO" => "Hotte",
        "IH" => "Table de cuisson",
        "MW" => "Micro-ondes",
        _ => "Appareil hOn",
    }
}

fn phase(kind: &str, code: i64) -> Option<&'static str> {
    Some(match (kind, code) {
        ("DW", 1) => "Prélavage",
        ("DW", 2) => "Lavage",
        ("DW", 3) => "Rinçage",
        ("DW", 4) => "Séchage",
        ("DW", 6) => "Rinçage chaud",
        ("TD", 1 | 14 | 15) => "Chauffe",
        ("TD", 2 | 19 | 20) => "Séchage",
        ("TD", 3 | 13 | 16) => "Refroidissement",
        ("TD", 18) => "Défroissage",
        ("WM" | "WD", 1 | 2 | 14 | 15 | 16 | 25 | 27) => "Lavage",
        ("WM" | "WD", 3 | 11) => "Essorage",
        ("WM" | "WD", 4 | 5 | 6 | 17 | 18) => "Rinçage",
        ("WM" | "WD", 7 | 8) => "Séchage",
        ("WM" | "WD", 9) => "Vapeur",
        ("WM" | "WD", 12 | 13) => "Pesée",
        ("WM" | "WD", 20) => "Défroissage",
        ("WM" | "WD", 24) => "Rafraîchissement",
        ("WM" | "WD", 26) => "Chauffe",
        _ => return None,
    })
}

impl Appliance {
    pub fn new(v: &Value) -> Option<Self> {
        let (mac, kind) = (text(v, "macAddress")?, text(v, "applianceTypeName")?);
        let id: String = mac.to_lowercase().chars().filter(char::is_ascii_hexdigit).collect();
        let name = text(v, "nickName").unwrap_or_else(|| format!("{} {}", kind_name(&kind), text(v, "modelName").unwrap_or_default()).trim().into());
        Some(Appliance { id, mac, kind, name, entry: v.clone(), able: Value::Null, programs: vec![], said: BTreeMap::new(), connected: true, chosen: None, until: 0 })
    }

    pub fn learn(&mut self, able: Value) {
        self.programs = Command::programs(&able);
        self.able = able;
    }

    /// What was already known of it, when the list is read again.
    pub fn keep(&mut self, old: &mut Self) {
        self.programs = std::mem::take(&mut old.programs);
        self.able = old.able.take();
        self.said = std::mem::take(&mut old.said);
        self.connected = old.connected;
        self.chosen = old.chosen.take();
    }

    pub fn options(&self) -> Value {
        if self.able["options"].is_object() {
            self.able["options"].clone()
        } else {
            json!({})
        }
    }

    pub fn take(&mut self, v: &Value) {
        // Some answers only carry a part: the rest stays.
        for (key, p) in v["shadow"]["parameters"].as_object().into_iter().flatten() {
            let raw = if p.is_object() { &p["parNewVal"] } else { p };
            if let Some(t) = raw.as_str().map(str::to_string).or_else(|| raw.is_number().then(|| raw.to_string())) {
                self.said.insert(key.clone(), t);
            }
        }
        self.connected = v["lastConnEvent"]["category"].as_str() != Some("DISCONNECTED");
    }

    pub fn diagnostic(&self) -> Value {
        json!({"kind": self.kind, "model": self.entry["modelName"], "connected": self.connected, "said": self.said, "able": self.able})
    }

    fn has(&self, key: &str) -> bool {
        self.said.contains_key(key)
    }

    fn n(&self, key: &str) -> Option<f64> {
        number(&self.said.get(key)?.as_str().into())
    }

    fn on(&self, key: &str) -> bool {
        self.n(key).is_some_and(|v| v > 0.0)
    }

    fn is(&self, kinds: &[&str]) -> bool {
        kinds.contains(&self.kind.as_str())
    }

    /// Those that run a program with an end.
    fn cycles(&self) -> bool {
        self.is(&["WM", "WD", "TD", "DW"])
    }

    fn mode(&self) -> i64 {
        self.n("machMode").map_or(0, |m| m as i64)
    }

    pub fn busy(&self) -> bool {
        self.connected && if self.cycles() { matches!(self.mode(), 2..=5 | 9) } else { self.is(&["OV", "AC", "HO", "IH", "MW"]) && self.on("onOffStatus") }
    }

    fn settings(&self) -> Option<Command> {
        Command::of(&self.able, "settings")
    }

    fn range(&self, key: &str) -> Option<(f64, f64, f64)> {
        match self.settings()?.param(key)? {
            Param::Range { min, max, step, .. } if min < max => Some((*min, *max, *step)),
            _ => None,
        }
    }

    /// The values a setting takes, when it is a choice.
    fn list(&self, key: &str) -> Vec<String> {
        match self.settings().as_ref().and_then(|s| s.param(key)) {
            Some(Param::List { values, .. }) => values.clone(),
            Some(Param::Range { min, max, .. }) if min < max => vec![written(*min), written(*max)],
            _ => vec![],
        }
    }

    fn state_word(&self) -> &'static str {
        if !self.connected {
            return "Déconnecté";
        }
        if self.cycles() {
            return match self.mode() {
                1 => "Programme choisi",
                2 => "En marche",
                3 => "En pause",
                4 | 5 => "Départ différé",
                6 => "En erreur",
                7 => "Terminé",
                8 => "Essai",
                9 => "En cours d'arrêt",
                _ => "Prêt",
            };
        }
        match (self.has("onOffStatus"), self.on("onOffStatus")) {
            (true, false) => "Éteint",
            (true, true) if self.kind == "OV" && self.on("preheatStatus") => "Préchauffage",
            _ => "En marche",
        }
    }

    fn program(&self) -> Option<&Command> {
        let code = self.said.get("prCode").filter(|c| *c != "0")?;
        let same = |c: &&Command| c.code().as_ref() == Some(code);
        self.programs.iter().filter(same).find(|c| !c.key().starts_with("iot_")).or_else(|| self.programs.iter().find(same))
    }

    /// The fridge's program that only sets one of its modes.
    fn cold(&self, key: &str) -> Option<&Command> {
        self.programs.iter().find(|c| matches!(c.parameters.as_slice(), [(k, Param::Fixed(v))] if k == key && number(v) == Some(1.0)))
    }

    /// The programs a washing machine may start, by name.
    fn choices(&self) -> Vec<String> {
        let mut out: Vec<String> = if self.kind == "WM" { self.programs.iter().map(Command::label).collect() } else { vec![] };
        out.dedup();
        out
    }

    fn buttons(&self) -> Vec<(&'static str, &'static str, &'static str)> {
        [("pause", "pauseProgram", "pause"), ("resume", "resumeProgram", "reprendre"), ("stop", "stopProgram", "arrêter")]
            .into_iter()
            .filter(|(_, c, _)| (self.cycles() || self.kind == "OV" && *c == "stopProgram") && Command::of(&self.able, c).is_some())
            .collect()
    }

    fn errors(&self) -> Option<String> {
        self.said.get("errors").filter(|e| !e.chars().all(|c| c == '0')).cloned()
    }

    pub fn shown(&self) -> Vec<Shown> {
        let id = &self.id;
        let name = |label: &str| format!("{} – {label}", self.name);
        let at = |key: &str| format!("{id}/{key}");
        let mut out = vec![];
        if self.kind == "AC" {
            self.air(&mut out);
        } else {
            let left = self.n("remainingTimeMM").filter(|m| self.busy() && *m > 0.0);
            out.push(shown(at("state"), "sensor", "generic.sensor@1", name("état"), json!({"text": self.state_word(), "value": left, "unit": left.map(|_| "min")})));
        }
        if self.has("errors") {
            let mut e = flag(at("error"), name("erreur"), self.errors().is_some());
            if let Some(code) = self.errors() {
                e.state.insert("text".into(), json!(format!("Code {code}")));
            }
            out.push(e);
        }
        if self.cycles() {
            let phase = self.n("prPhase").and_then(|p| phase(&self.kind, p as i64));
            let told: Vec<String> = if self.busy() { [self.program().map(Command::label), phase.map(str::to_string)].into_iter().flatten().collect() } else { vec![] };
            out.push(shown(at("program"), "sensor", "generic.sensor@1", name("programme"), json!({"text": if told.is_empty() { "—".into() } else { told.join(" – ") }})));
            for (key, label) in
                [("saltStatus", "sel à remettre"), ("rinseAidStatus", "liquide de rinçage à remettre"), ("detWarn", "lessive à remettre"), ("softWarn", "assouplissant à remettre")]
            {
                if self.has(key) && (key.ends_with("Status") == (self.kind == "DW")) {
                    out.push(flag(at(key), name(label), self.on(key)));
                }
            }
        }
        let choices = self.choices();
        if !choices.is_empty() {
            let words: Vec<&str> = choices.iter().map(String::as_str).collect();
            let now = self.chosen.clone().or_else(|| self.program().map(Command::label)).unwrap_or_else(|| choices[0].clone());
            out.push(select(at("next"), name("programme à lancer"), &now, &words));
            out.push(shown(at("start"), "generic.button", "generic.button@1", name("démarrer"), json!({})));
        }
        for (key, _, label) in self.buttons() {
            out.push(shown(at(key), "generic.button", "generic.button@1", name(label), json!({})));
        }
        for (key, reference, label) in [("doorStatus", "door", "porte"), ("doorStatusZ1", "door1", "porte du réfrigérateur"), ("doorStatusZ2", "door2", "porte du congélateur")]
        {
            if self.has(key) {
                out.push(shown(at(reference), "sensor.contact", "sensor.contact@1", name(label), json!({"open": self.on(key)})));
            }
        }
        if self.is(&["REF", "FRE", "WC"]) {
            self.fridge(&mut out);
        } else if !self.cycles() && self.kind != "AC" {
            if let Some(t) = self.n("temp") {
                out.push(shown(at("temperature"), "sensor", "environment.sensor@1", name("température"), json!({"temperature": round(t, 1)})));
            }
            if let Some(t) = self.n("tempSel") {
                out.push(measure(at("target"), name("température voulue"), t, "°C"));
            }
        }
        if let (Some(speed), Some((_, max, _)), "HO") = (self.n("windSpeed"), self.range("windSpeed"), self.kind.as_str()) {
            out.push(shown(at("fan"), "fan", "fan@1", name("ventilation"), json!({"on": speed > 0.0, "speed": (speed / max * 100.0).round().clamp(0.0, 100.0) as i64})));
        }
        if let (true, Some((_, max, _)), Some(v)) = (self.is(&["WC", "HO", "AP", "DW"]), self.range("lightStatus"), self.n("lightStatus")) {
            let brightness = (max > 1.0).then(|| (v / max * 100.0).round().clamp(0.0, 100.0) as i64);
            out.push(shown(at("light"), "light", "light@1", name("éclairage"), json!({"on": v > 0.0, "brightness": brightness})));
        }
        // Zero is an appliance that does not count.
        if let Some(e) = self.n("totalElectricityUsed").filter(|e| *e > 0.0) {
            out.push(shown(at("energy"), "energy.meter", "energy.meter@1", name("consommation"), json!({"energy_in": round(e, 2)})));
        }
        if let Some(l) = self.n("totalWaterUsed").filter(|l| *l > 0.0) {
            out.push(measure(at("water"), name("eau consommée"), l, "L"));
        }
        out
    }

    fn air(&self, out: &mut Vec<Shown>) {
        let on = self.connected && self.on("onOffStatus");
        let mode = AIR_MODES.iter().find(|(k, _)| k.parse() == Ok(self.mode())).map(|(_, m)| *m);
        out.push(shown(
            self.id.clone(),
            "climate.zone",
            "climate.zone@1",
            self.name.clone(),
            json!({"on": on, "demand": on, "mode": if on { mode } else { Some("stop") }, "setpoint": self.n("tempSel"), "room_temp": self.n("tempIndoor")}),
        ));
        let name = |label: &str| format!("{} – {label}", self.name);
        if let Some(t) = self.n("tempOutdoor") {
            out.push(shown(format!("{}/outside", self.id), "sensor", "environment.sensor@1", name("température extérieure"), json!({"temperature": round(t, 1)})));
        }
        let speeds = self.speeds();
        if let Some((_, w)) = SPEEDS.iter().find(|(k, _)| k.parse().ok() == self.n("windSpeed")).filter(|(_, w)| speeds.contains(w)) {
            out.push(select(format!("{}/fan", self.id), name("ventilation"), w, &speeds));
        }
        for (key, param, value, label) in AIR_SWITCHES {
            if self.list(param).iter().any(|v| v == value) && self.has(param) {
                out.push(switch(format!("{}/{key}", self.id), name(label), self.n(param) == value.parse().ok()));
            }
        }
    }

    fn speeds(&self) -> Vec<&'static str> {
        let own = self.list("windSpeed");
        let mut out: Vec<&str> = SPEEDS.iter().filter(|(k, _)| own.iter().any(|v| v == k)).map(|(_, w)| *w).collect();
        out.dedup();
        out
    }

    fn fridge(&self, out: &mut Vec<Shown>) {
        let name = |label: &str| format!("{} – {label}", self.name);
        let at = |key: &str| format!("{}/{key}", self.id);
        let (first, second) = match self.kind.as_str() {
            "WC" => ("zone 1", "zone 2"),
            "FRE" => ("zone 1", "congélateur"),
            _ => ("réfrigérateur", "congélateur"),
        };
        let zones = [("1", if self.kind == "WC" { ["temp", "tempSel"] } else { ["tempZ1", "tempSelZ1"] }, first), ("2", ["tempZ2", "tempSelZ2"], second)];
        for (zone, [now, target], label) in zones {
            // -38: a fridge that does not measure.
            if let Some(t) = self.n(now).filter(|t| *t > -38.0) {
                out.push(shown(at(&format!("temperature{zone}")), "sensor", "environment.sensor@1", name(&format!("{label}, température")), json!({"temperature": round(t, 1)})));
            }
            if let Some(t) = self.n(target) {
                let title = name(&format!("{label}, température voulue"));
                out.push(match self.range(target) {
                    Some(range) => number_of(at(&format!("target{zone}")), title, t, range, "°C"),
                    None => measure(at(&format!("target{zone}")), title, t, "°C"),
                });
            }
        }
        if self.n("tempEnv").or(self.n("humidityEnv")).is_some() {
            out.push(shown(at("room"), "sensor", "environment.sensor@1", name("pièce"), json!({"temperature": self.n("tempEnv"), "humidity": self.n("humidityEnv")})));
        }
        for (key, param, label) in COLD {
            if self.has(param) && (self.cold(param).is_some() || self.range(param).is_some()) {
                out.push(switch(at(key), name(label), self.on(param)));
            }
        }
    }

    /// The settings with some changed, the others as they are.
    fn set(&self, wanted: &[(&str, String)]) -> Option<Sent> {
        let mut wanted = wanted.to_vec();
        // It is always there and would switch the appliance on.
        if let Some(on) = self.said.get("onOffStatus").filter(|_| !wanted.iter().any(|(k, _)| *k == "onOffStatus")) {
            wanted.push(("onOffStatus", on.clone()));
        }
        Some(self.settings()?.sent("settings", |k| self.said.get(k).cloned(), &wanted))
    }

    /// What to send: nothing when the choice only waits for the start. None when it is not one of its.
    pub fn order(&mut self, part: &str, action: &str, params: &State) -> Result<Option<Option<Sent>>> {
        if part == "next" && action == "set" {
            let choices = self.choices();
            let words: Vec<&str> = choices.iter().map(String::as_str).collect();
            self.chosen = Some(choices[choice(params, &words)?].clone());
            return Ok(Some(None));
        }
        if !self.connected {
            return Err(Error::Unreachable(format!("{} is not connected", self.name)));
        }
        if self.has("remoteCtrValid") && !self.on("remoteCtrValid") && (part == "start" || self.buttons().iter().any(|(k, ..)| *k == part)) {
            return Err(Error::Invalid(format!("{}: allow the remote control on the appliance first", self.name)));
        }
        let sent = match (part, action) {
            ("start", "press") if self.kind == "WM" => {
                if self.busy() {
                    return Err(Error::Invalid(format!("{}: a program already runs", self.name)));
                }
                let choices = self.choices();
                let label = self.chosen.clone().or_else(|| self.program().map(Command::label)).or_else(|| choices.first().cloned());
                self.programs.iter().find(|c| Some(c.label()) == label).map(|c| c.sent("startProgram", |_| None, &[]))
            }
            (_, "press") => self.buttons().into_iter().find(|(k, ..)| *k == part).and_then(|(_, c, _)| Some(Command::of(&self.able, c)?.sent(c, |_| None, &[]))),
            ("", "set") if self.kind == "AC" => self.air_order(params)?,
            ("fan", "set") if self.kind == "AC" => {
                let speeds = self.speeds();
                let word = speeds[choice(params, &speeds)?];
                let own = self.list("windSpeed");
                let v = SPEEDS.iter().find(|(k, w)| *w == word && own.iter().any(|v| v == k)).map(|(k, _)| (*k).to_string());
                v.and_then(|v| self.set(&[("windSpeed", v)]))
            }
            ("fan", "set") if self.kind == "HO" => {
                let Some((min, max, step)) = self.range("windSpeed") else { return Ok(None) };
                let speed = match (params.get("on").and_then(Value::as_bool), params.get("speed").and_then(Value::as_f64)) {
                    (Some(false), _) => 0.0,
                    (_, Some(s)) => (s / 100.0 * max / step).ceil() * step,
                    _ => step,
                };
                self.set(&[("windSpeed", written(speed.clamp(min, max)))])
            }
            ("light", "set") if self.is(&["WC", "HO", "AP", "DW"]) => {
                let Some((min, max, _)) = self.range("lightStatus") else { return Ok(None) };
                let v = match (params.get("on").and_then(Value::as_bool), params.get("brightness").and_then(Value::as_f64)) {
                    (Some(false), _) => min,
                    (_, Some(b)) => (b / 100.0 * max).round().clamp(min, max),
                    _ => max,
                };
                self.set(&[("lightStatus", written(v))])
            }
            ("target1" | "target2", "set") if self.is(&["REF", "FRE", "WC"]) => {
                let key = match (part, self.kind.as_str()) {
                    ("target1", "WC") => "tempSel",
                    ("target1", _) => "tempSelZ1",
                    _ => "tempSelZ2",
                };
                let Some((min, max, step)) = self.range(key) else { return Ok(None) };
                self.set(&[(key, written(asked(params, "value", min, max, step)?))])
            }
            (_, "set") => {
                if let Some((_, param, value, _)) = AIR_SWITCHES.iter().find(|(k, ..)| *k == part && self.kind == "AC") {
                    let own = self.list(param);
                    let v = if wants(params)? { Some((*value).to_string()).filter(|v| own.contains(v)) } else { self.still(param, value) };
                    v.and_then(|v| self.set(&[(*param, v)]))
                } else if let Some((_, param, _)) = COLD.iter().find(|(k, ..)| *k == part) {
                    let on = wants(params)?;
                    match self.cold(param) {
                        Some(c) if on => Some(c.sent("startProgram", |_| None, &[])),
                        Some(_) => Command::of(&self.able, "stopProgram").and_then(|c| c.only("stopProgram", param)),
                        None if self.range(param).is_some() => self.set(&[(*param, if on { "1" } else { "0" }.into())]),
                        None => None,
                    }
                } else {
                    None
                }
            }
            _ => None,
        };
        Ok(sent.map(Some))
    }

    /// The usual place of a flap that no longer sweeps, or zero.
    fn still(&self, param: &str, moving: &str) -> Option<String> {
        let settings = self.settings()?;
        match settings.param(param)? {
            Param::List { values, usual } => Some(usual).filter(|u| *u != moving && values.contains(u)).or_else(|| values.iter().find(|v| *v != moving)).cloned(),
            Param::Range { min, .. } => Some(written(*min)),
            Param::Fixed(_) => None,
        }
    }

    fn air_order(&self, params: &State) -> Result<Option<Sent>> {
        let wanted = params.get("mode").and_then(Value::as_str);
        let on = params.get("on").and_then(Value::as_bool).or_else(|| wanted.map(|m| m != "stop"));
        if on == Some(false) {
            let now = |k: &str| self.said.get(k).cloned();
            return Ok(Command::of(&self.able, "stopProgram").map(|c| c.sent("stopProgram", now, &[])).or_else(|| self.set(&[("onOffStatus", "0".into())])));
        }
        let mut out = vec![];
        if on == Some(true) {
            out.push(("onOffStatus", "1".to_string()));
        }
        if let Some(m) = wanted.filter(|m| *m != "stop") {
            let own = self.list("machMode");
            let v = AIR_MODES.iter().find(|(k, b)| *b == m && own.iter().any(|v| v == k)).ok_or_else(|| Error::Unsupported(format!("{}: {m}", self.name)))?;
            out.push(("machMode", v.0.to_string()));
        }
        if params.contains_key("setpoint") {
            let (min, max, step) = self.range("tempSel").unwrap_or((16.0, 30.0, 1.0));
            out.push(("tempSel", written(asked(params, "setpoint", min, max, step)?)));
        }
        Ok(if out.is_empty() { None } else { self.set(&out) })
    }

    /// What a command leads to, until the appliance tells it.
    pub fn expect(&mut self, sent: &Sent) {
        for (k, v) in &sent.parameters {
            if let (Some(now), Some(v)) = (self.said.get_mut(k), v.as_str()) {
                *now = v.into();
            }
        }
        if self.cycles() {
            let mode = match sent.command {
                "startProgram" | "resumeProgram" => "2",
                "pauseProgram" => "3",
                "stopProgram" => "9",
                _ => return,
            };
            self.said.insert("machMode".into(), mode.into());
        }
        if sent.command == "startProgram" {
            if let Some(m) = self.programs.iter().find(|c| c.category == sent.program).and_then(|c| c.minutes) {
                self.said.insert("remainingTimeMM".into(), written(m));
            }
        }
    }
}
