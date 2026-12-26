//! What each family of EcoFlow says and takes. They do not share their words:
//!   `pd.` `inv.` `mppt.` `bms_emsStatus.`   Delta 2, River 2
//!   `pd.` `inv.` `mppt.` `ems.`             Delta Pro, Delta Max
//!   plain names (`cmsBattSoc`, `powInSumW`) Delta 3, Delta Pro 3, Stream, PowerOcean, meter
//!   `20_1.`                                 PowerStream; `2_1.` Smart Plug

use breezone_module_sdk::{device, json, serde_json, DeviceInfo, State, Value};

const POWER: &str = "energy.power@1";
/// Below, a battery is at rest.
const IDLE_W: f64 = 10.0;

pub struct Unit {
    pub sn: String,
    pub name: String,
    pub values: serde_json::Map<String, Value>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Family {
    Second,
    Pro,
    Plain,
    Stream,
    PowerStream,
    Plug,
}

fn state(pairs: &[(&str, Value)]) -> State {
    pairs.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.to_string(), v.clone())).collect()
}

/// The envelope of the plain family.
fn plain(params: Value) -> Value {
    json!({"cmdId": 17, "cmdFunc": 254, "dirDest": 1, "dirSrc": 1, "dest": 2, "needAck": true, "params": params})
}

fn module(kind: u8, operate: &str, params: Value) -> Value {
    json!({"id": 123_456_789, "version": "1.0", "moduleType": kind, "operateType": operate, "params": params})
}

fn tcp(id: u8, key: &str, v: Value) -> Value {
    json!({"operateType": "TCP", "params": {"cmdSet": 32, "id": id, key: v}})
}

impl Unit {
    fn n(&self, key: &str) -> Option<f64> {
        match self.values.get(key)? {
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            v => v.as_f64(),
        }
    }

    fn first(&self, keys: &[&str]) -> Option<f64> {
        keys.iter().find_map(|k| self.n(k))
    }

    fn has(&self, start: &str) -> bool {
        self.values.keys().any(|k| k.starts_with(start))
    }

    fn family(&self) -> Family {
        if self.has("2_1.") {
            Family::Plug
        } else if self.has("20_1.") {
            Family::PowerStream
        } else if self.has("bms_emsStatus.") {
            Family::Second
        } else if self.has("ems.") || self.has("bmsMaster.") {
            Family::Pro
        } else if self.has("relay2Onoff") || self.has("powGetBpCms") {
            Family::Stream
        } else {
            Family::Plain
        }
    }

    /// The panels: some families count them in tenths of a watt.
    fn solar(&self, family: Family) -> Option<f64> {
        let sum = |keys: &[&str], unit: f64| {
            let all: Vec<f64> = keys.iter().filter_map(|k| self.n(k)).collect();
            (!all.is_empty()).then(|| all.iter().sum::<f64>() / unit)
        };
        match family {
            Family::Second => sum(&["mppt.inWatts", "mppt.pv2InWatts"], 1.0),
            Family::Pro => sum(&["mppt.inWatts"], 10.0),
            Family::PowerStream => sum(&["20_1.pv1InputWatts", "20_1.pv2InputWatts"], 10.0),
            Family::Stream => {
                // The recent firmwares leave the powers at zero: they are the volts by the amperes.
                let powers = self.n("powGetPvSum").or_else(|| sum(&["powGetPv", "powGetPv2", "powGetPv3", "powGetPv4"], 1.0)).unwrap_or(0.0);
                let each = ["", "2", "3", "4"].iter().filter_map(|i| Some(self.n(&format!("plugInInfoPv{i}Amp"))? * self.n(&format!("plugInInfoPv{i}Vol"))?));
                Some(powers.max(each.sum()))
            }
            Family::Plain => self.n("mpptPwr").or_else(|| self.mppts()).or_else(|| sum(&["powGetPv", "powGetPv2", "powGetPvH", "powGetPvL"], 1.0)),
            Family::Plug => None,
        }
    }

    /// The strings of a PowerOcean: `mpptHeartBeat[0].mpptPv[1].pwr`, whatever stands before.
    fn mppts(&self) -> Option<f64> {
        let all: Vec<f64> = self.values.iter().filter(|(k, _)| k.contains("mpptPv") && k.ends_with(".pwr")).filter_map(|(_, v)| v.as_f64()).collect();
        (!all.is_empty()).then(|| all.iter().sum())
    }

    /// The charge, the power taken (given, below zero), and what goes out.
    fn battery(&self, family: Family) -> Option<(f64, f64, Option<f64>)> {
        let net = |i: Option<f64>, o: Option<f64>| (i.unwrap_or(0.0) - o.unwrap_or(0.0), o);
        let (soc, (power, out)) = match family {
            Family::Second | Family::Pro => {
                let soc = self.first(&["bms_emsStatus.lcdShowSoc", "ems.lcdShowSoc", "pd.soc", "bms_bmsStatus.soc", "bmsMaster.soc"]);
                (soc, net(self.n("pd.wattsInSum"), self.n("pd.wattsOutSum")))
            }
            Family::PowerStream => (self.n("20_1.batSoc").filter(|s| *s > 0.0), (self.n("20_1.batInputWatts").unwrap_or(0.0) / 10.0, None)),
            Family::Stream => (self.first(&["cmsBattSoc"]).filter(|s| *s > 0.0).or(self.first(&["soc", "bmsBattSoc"])), (self.n("powGetBpCms").unwrap_or(0.0), None)),
            Family::Plain => match self.first(&["bpSoc", "96_8.bpSoc"]) {
                Some(soc) => (Some(soc), (self.first(&["bpPwr", "96_8.bpPwr"]).unwrap_or(0.0), None)),
                None => (self.first(&["cmsBattSoc", "bmsBattSoc"]), net(self.n("powInSumW"), self.n("powOutSumW"))),
            },
            Family::Plug => (None, (0.0, None)),
        };
        Some((soc?, power, out))
    }

    /// Part, label, whether it is on.
    fn switches(&self, family: Family) -> Vec<(&'static str, &'static str, bool)> {
        let table: &[(&str, &str, &str)] = match family {
            Family::Second => &[
                ("ac", "sortie 230 V", "mppt.cfgAcEnabled"),
                ("ac", "sortie 230 V", "inv.cfgAcEnabled"),
                ("dc", "sortie 12 V", "pd.carState"),
                ("usb", "sorties USB", "pd.dcOutState"),
            ],
            Family::Pro => &[("ac", "sortie 230 V", "inv.cfgAcEnabled"), ("dc", "sortie 12 V", "mppt.carState")],
            Family::Plain => &[
                ("ac", "sortie 230 V", "flowInfoAcHvOut"),
                ("ac", "sortie 230 V", "cfgHvAcOutOpen"),
                ("ac", "sortie 230 V", "flowInfoAcOut"),
                ("ac2", "seconde sortie 230 V", "flowInfoAc2Out"),
                ("dc", "sortie 12 V", "flowInfo12v"),
            ],
            Family::Stream => &[("ac", "prise 1", "relay2Onoff"), ("ac2", "prise 2", "relay3Onoff")],
            Family::PowerStream | Family::Plug => &[],
        };
        let mut out: Vec<(&str, &str, bool)> = vec![];
        for (part, label, key) in table {
            if let Some(v) = self.n(key).filter(|_| !out.iter().any(|o| o.0 == *part)) {
                // A flow says 4 when its output is off.
                out.push((part, label, v != 0.0 && !(key.starts_with("flowInfo") && v == 4.0)));
            }
        }
        out
    }

    /// Part, label, value, lowest, highest, unit.
    fn numbers(&self, family: Family) -> Vec<(&'static str, &'static str, f64, u16, u16, &'static str)> {
        let (up, down) = match family {
            Family::Second => ("bms_emsStatus.maxChargeSoc", "bms_emsStatus.minDsgSoc"),
            Family::Pro => ("ems.maxChargeSoc", "ems.minDsgSoc"),
            Family::Plain => ("cmsMaxChgSoc", "cmsMinDsgSoc"),
            Family::PowerStream => ("20_1.upperLimit", "20_1.lowerLimit"),
            Family::Stream => ("", "backupReverseSoc"),
            Family::Plug => ("", ""),
        };
        let (low, reserve) = if family == Family::PowerStream {
            (70, "décharge jusqu'à")
        } else if family == Family::Stream {
            (50, "réserve")
        } else {
            (50, "décharge jusqu'à")
        };
        let mut out = vec![];
        if let Some(v) = self.n(up) {
            out.push(("limit", "charge jusqu'à", v, low, 100, "%"));
        }
        if let Some(v) = self.n(down) {
            out.push(("reserve", reserve, v, if family == Family::Stream { 3 } else { 0 }, if family == Family::Stream { 95 } else { 30 }, "%"));
        }
        if let Some(v) = self.n("20_1.permanentWatts") {
            out.push(("output", "puissance envoyée à la maison", v / 10.0, 0, 800, "W"));
        }
        out
    }

    /// Its parts, with their traits, their names and what they tell.
    pub fn parts(&self) -> Vec<(DeviceInfo, State)> {
        let family = self.family();
        let mut out = vec![];
        let mut add = |part: &str, kind: &str, traits: &[&str], label: &str, s: State| {
            let reference = if part.is_empty() { self.sn.clone() } else { format!("{}/{part}", self.sn) };
            let name = if label.is_empty() { self.name.clone() } else { format!("{} – {label}", self.name) };
            out.push((device(reference, kind, traits, name), s));
        };
        let watts = |w: f64| state(&[("power", json!(w.round() + 0.0))]);
        if family == Family::Plug {
            let s = state(&[("on", json!(self.n("2_1.switchSta").unwrap_or(0.0) != 0.0)), ("power", json!(self.n("2_1.watts").unwrap_or(0.0) / 10.0))]);
            add("", "generic.switch", &["generic.switch@1", POWER], "", s);
            return out;
        }
        let solar = self.solar(family);
        if let Some((soc, power, output)) = self.battery(family) {
            let status = if power > IDLE_W {
                "charging"
            } else if power < -IDLE_W {
                "discharging"
            } else {
                "idle"
            };
            let mut s = state(&[
                ("soc", json!(soc.round().clamp(0.0, 100.0) as i64)),
                ("status", json!(status)),
                ("solar_power", json!(solar.map(f64::round))),
                ("output_power", json!(output)),
            ]);
            s.extend(watts(power));
            add("", "energy.battery", &["energy.battery@1", POWER], "", s);
        }
        if let Some(w) = solar {
            add("solar", "energy.power", &[POWER], "production solaire", watts(w));
        }
        let grid = self.first(&["sysGridPwr", "powGetSysGrid"]);
        if let Some(w) = grid {
            add("grid", "energy.power", &[POWER], "réseau", watts(w));
        }
        if let Some(w) = self.first(&["sysLoadPwr", "powGetSysLoad"]) {
            add("home", "energy.power", &[POWER], "consommation de la maison", watts(w));
        }
        if let Some(w) = self.n("20_1.invOutputWatts") {
            add("inverter", "energy.power", &[POWER], "puissance de l'onduleur", watts(w / 10.0));
        }
        for (part, label, on) in self.switches(family) {
            add(part, "generic.switch", &["generic.switch@1"], label, state(&[("on", json!(on))]));
        }
        for (part, label, v, min, max, unit) in self.numbers(family) {
            let s = state(&[("value", json!(v)), ("min", json!(min)), ("max", json!(max)), ("step", json!(1)), ("unit", json!(unit))]);
            add(part, "generic.number", &["generic.number@1"], label, s);
        }
        out
    }

    /// The command of an order, and what it changes here.
    pub fn order(&self, part: &str, params: &State) -> Option<(Value, &'static str, Value)> {
        let family = self.family();
        if let Some(on) = params.get("on").and_then(Value::as_bool) {
            let n = u8::from(on);
            if family == Family::Plug && part.is_empty() {
                return Some((json!({"cmdCode": "WN511_SOCKET_SET_PLUG_SWITCH_MESSAGE", "params": {"plugSwitch": n}}), "2_1.switchSta", json!(n)));
            }
            self.switches(family).iter().find(|(p, ..)| *p == part)?;
            // What it does not change is said by 255, and -1 for the volts.
            let ac = json!({"enabled": n, "xboost": 255, "out_voltage": -1, "out_freq": 255});
            let flow = json!(if on { 2 } else { 4 });
            return Some(match (family, part) {
                (Family::Second, "ac") if self.n("mppt.cfgAcEnabled").is_some() => (module(5, "acOutCfg", ac), "mppt.cfgAcEnabled", json!(n)),
                (Family::Second, "ac") => (module(3, "acOutCfg", ac), "inv.cfgAcEnabled", json!(n)),
                (Family::Second, "dc") => (module(5, "mpptCar", json!({"enabled": n})), "pd.carState", json!(n)),
                (Family::Second, "usb") => (module(1, "dcOutCfg", json!({"enabled": n})), "pd.dcOutState", json!(n)),
                (Family::Pro, "ac") => (tcp(66, "enabled", json!(n)), "inv.cfgAcEnabled", json!(n)),
                (Family::Pro, "dc") => (tcp(81, "enabled", json!(n)), "mppt.carState", json!(n)),
                (Family::Stream, "ac") => (plain(json!({"cfgRelay2Onoff": on})), "relay2Onoff", json!(on)),
                (Family::Stream, "ac2") => (plain(json!({"cfgRelay3Onoff": on})), "relay3Onoff", json!(on)),
                (Family::Plain, "ac") if self.n("flowInfoAcHvOut").is_some() => (plain(json!({"cfgHvAcOutOpen": on})), "flowInfoAcHvOut", flow),
                (Family::Plain, "ac") if self.n("cfgHvAcOutOpen").is_some() => (plain(json!({"cfgHvAcOutOpen": on})), "cfgHvAcOutOpen", json!(on)),
                (Family::Plain, "ac") => (plain(json!({"cfgAcOutOpen": on})), "flowInfoAcOut", flow),
                (Family::Plain, "ac2") => (plain(json!({"cfgAc2OutOpen": on})), "flowInfoAc2Out", flow),
                (Family::Plain, "dc") => (plain(json!({"cfgDc12vOutOpen": on})), "flowInfo12v", flow),
                _ => return None,
            });
        }
        let v = params.get("value").and_then(Value::as_f64)?;
        self.numbers(family).iter().find(|n| n.0 == part && (f64::from(n.3)..=f64::from(n.4)).contains(&v))?;
        let v = v.round() as i64;
        let code = |code: &str, key: &str, v: i64| json!({"cmdCode": code, "params": {key: v}});
        Some(match (family, part) {
            (Family::Second, "limit") => (module(2, "upsConfig", json!({"maxChgSoc": v})), "bms_emsStatus.maxChargeSoc", json!(v)),
            (Family::Second, "reserve") => (module(2, "dsgCfg", json!({"minDsgSoc": v})), "bms_emsStatus.minDsgSoc", json!(v)),
            (Family::Pro, "limit") => (tcp(49, "maxChgSoc", json!(v)), "ems.maxChargeSoc", json!(v)),
            (Family::Pro, "reserve") => (tcp(51, "minDsgSoc", json!(v)), "ems.minDsgSoc", json!(v)),
            (Family::Plain, "limit") => (plain(json!({"cfgMaxChgSoc": v})), "cmsMaxChgSoc", json!(v)),
            (Family::Plain, "reserve") => (plain(json!({"cfgMinDsgSoc": v})), "cmsMinDsgSoc", json!(v)),
            (Family::Stream, "reserve") => (plain(json!({"cfgBackupReverseSoc": v})), "backupReverseSoc", json!(v)),
            (Family::PowerStream, "limit") => (code("WN511_SET_BAT_UPPER_PACK", "upperLimit", v), "20_1.upperLimit", json!(v)),
            (Family::PowerStream, "reserve") => (code("WN511_SET_BAT_LOWER_PACK", "lowerLimit", v), "20_1.lowerLimit", json!(v)),
            (Family::PowerStream, "output") => (code("WN511_SET_PERMANENT_WATTS_PACK", "permanentWatts", v * 10), "20_1.permanentWatts", json!(v * 10)),
            _ => return None,
        })
    }
}
