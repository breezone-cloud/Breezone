//! What an appliance takes, as hOn lists it: commands, each with parameters that are fixed, in a
//! range or in a list. Every parameter goes with a command, as a text.

use breezone_module_sdk::{Map, Value};
use cloud_account::{number, round};

pub enum Param {
    Fixed(Value),
    Range { min: f64, max: f64, step: f64, usual: f64 },
    List { values: Vec<String>, usual: String },
}

fn plain(v: &Value) -> String {
    v.as_str().map_or_else(|| if v.is_null() { "0".into() } else { v.to_string() }, |t| if t.is_empty() { "0".into() } else { t.into() })
}

/// `22`, `0.5`
pub fn written(v: f64) -> String {
    round(v, 3).to_string()
}

impl Param {
    fn new(v: &Value) -> Option<Self> {
        let n = |key: &str| number(&v[key]);
        match v["typology"].as_str()? {
            "fixed" => Some(Param::Fixed(v["fixedValue"].clone())),
            "range" => {
                let min = n("minimumValue").unwrap_or(0.0);
                Some(Param::Range {
                    min,
                    max: n("maximumValue").unwrap_or(0.0),
                    step: n("incrementValue").filter(|s| *s > 0.0).unwrap_or(1.0),
                    usual: n("defaultValue").unwrap_or(min),
                })
            }
            "enum" => {
                let values: Vec<String> = v["enumValues"].as_array().into_iter().flatten().map(plain).collect();
                let usual = if v["defaultValue"].is_null() { values.first().cloned().unwrap_or_else(|| "0".into()) } else { plain(&v["defaultValue"]) };
                Some(Param::List { values, usual })
            }
            _ => None,
        }
    }

    fn usual(&self) -> Value {
        match self {
            Param::Fixed(v) if v.is_null() || v.as_str() == Some("") => "0".into(),
            Param::Fixed(v) => v.clone(),
            Param::Range { usual, .. } => written(*usual).into(),
            Param::List { usual, .. } => usual.clone().into(),
        }
    }

    /// This value as the appliance writes it, when it takes it.
    fn accept(&self, value: &str) -> Option<String> {
        let as_number = |t: &str| number(&t.into());
        match self {
            Param::Fixed(_) => None,
            Param::Range { min, max, .. } => as_number(value).filter(|v| (*min..=*max).contains(v)).map(written),
            Param::List { values, .. } => {
                values.iter().find(|v| *v == value).or_else(|| values.iter().find(|v| as_number(v).is_some() && as_number(v) == as_number(value))).cloned()
            }
        }
    }
}

pub struct Command {
    /// `PROGRAMS.WM_WD.COTTONS` for a program.
    pub category: String,
    pub parameters: Vec<(String, Param)>,
    ancillary: Vec<(String, Param)>,
    /// How long it takes, in minutes.
    pub minutes: Option<f64>,
}

fn group(v: &Value) -> Vec<(String, Param)> {
    v.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), Param::new(v)?))).collect()
}

/// What goes to the appliance.
pub struct Sent {
    pub command: &'static str,
    pub program: String,
    pub parameters: Map<String, Value>,
    pub ancillary: Map<String, Value>,
}

impl Command {
    fn new(category: &str, v: &Value) -> Option<Self> {
        (v["protocolType"].is_string() && v["description"].is_string()).then(|| Command {
            category: category.into(),
            parameters: group(&v["parameters"]),
            ancillary: group(&v["ancillaryParameters"]),
            minutes: number(&v["remainingTimes"]["remainingTime"]["fixedValue"]).or_else(|| number(&v["ancillaryParameters"]["remainingTime"]["fixedValue"])),
        })
    }

    /// `parameters`: a command, or the one among its categories that sets what one uses.
    pub fn of(able: &Value, name: &str) -> Option<Self> {
        let v = &able[name];
        Command::new("", v).or_else(|| {
            let all = v.as_object()?;
            all.get("setParameters").and_then(|c| Command::new("", c)).or_else(|| all.iter().find_map(|(k, c)| Command::new(k, c)))
        })
    }

    /// The programs, but the recipes, which want steps on the telephone.
    pub fn programs(able: &Value) -> Vec<Self> {
        let mut all: Vec<Command> = able["startProgram"].as_object().into_iter().flatten().filter_map(|(k, c)| Command::new(k, c)).collect();
        all.retain(|c| !["iot_recipe", "iot_guided"].iter().any(|w| c.key().contains(w)));
        all.sort_by_key(Command::label);
        all
    }

    pub fn key(&self) -> String {
        self.category.rsplit('.').next().unwrap_or_default().to_lowercase()
    }

    /// `iot_wash_dark` → « Wash dark »
    pub fn label(&self) -> String {
        let key = self.key();
        let words = key.trim_start_matches("iot_").trim_start_matches("hqd_").trim_end_matches("_new_energy_label").replace('_', " ");
        let mut c = words.trim().chars();
        c.next().map_or_else(|| key.clone(), |f| f.to_uppercase().chain(c).collect())
    }

    pub fn param(&self, key: &str) -> Option<&Param> {
        self.parameters.iter().find(|(k, _)| k == key).map(|(_, p)| p)
    }

    /// The number of a program.
    pub fn code(&self) -> Option<String> {
        match self.param("prCode")? {
            Param::Fixed(v) => Some(plain(v)),
            _ => None,
        }
    }

    /// `now`: what the appliance says of a parameter, kept; `wanted`: what changes, whatever it lists.
    pub fn sent(&self, command: &'static str, now: impl Fn(&str) -> Option<String>, wanted: &[(&str, String)]) -> Sent {
        let mut parameters = Map::new();
        for (key, p) in &self.parameters {
            let value = match wanted.iter().find(|(k, _)| k == key) {
                Some((_, v)) => p.accept(v).unwrap_or_else(|| v.clone()),
                None => now(key).and_then(|v| p.accept(&v)).unwrap_or_else(|| plain(&p.usual())),
            };
            parameters.insert(key.clone(), if key == "prStr" { self.category.to_uppercase() } else { value }.into());
        }
        let ancillary = self.ancillary.iter().filter(|(k, _)| k != "programRules").map(|(k, p)| (k.clone(), p.usual())).collect();
        Sent { command, program: self.category.clone(), parameters, ancillary }
    }

    /// The same with one parameter alone, when the others may be left out.
    pub fn only(&self, command: &'static str, key: &str) -> Option<Sent> {
        let mut sent = self.sent(command, |_| None, &[]);
        sent.parameters.retain(|k, _| k == key);
        (!sent.parameters.is_empty()).then_some(sent)
    }
}
