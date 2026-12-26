//! What a station measures (`MeterValues`): texts, with a unit, by phase or for all of them.

use breezone_module_sdk::Value;

#[derive(Default, Debug)]
pub struct Readings {
    pub energy_wh: Option<f64>,
    power_w: Option<f64>,
    pub voltage: Option<f64>,
    /// By phase; a single one when the station does not tell them apart.
    currents: Vec<f64>,
}

pub fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|n: &f64| n.is_finite())
}

/// The value for the whole station when it gives it, else those of each phase.
#[derive(Default)]
struct Phased {
    whole: Option<f64>,
    each: Vec<f64>,
}

impl Phased {
    fn sum(&self) -> Option<f64> {
        self.whole.or_else(|| (!self.each.is_empty()).then(|| self.each.iter().sum()))
    }
}

impl Readings {
    /// Only its meter, as last read.
    pub fn known(energy_wh: Option<f64>) -> Self {
        Readings { energy_wh, ..Readings::default() }
    }

    /// One `meterValue`.
    pub fn take(&mut self, v: &Value) {
        let (mut energy, mut power, mut current, mut voltage) = (Phased::default(), Phased::default(), Phased::default(), Phased::default());
        for s in v["sampledValue"].as_array().into_iter().flatten() {
            // What goes in the car, not what the station itself uses, nor a signed text.
            if matches!(s["location"].as_str(), Some("Body" | "Cable" | "EV")) || s["format"] == "SignedData" {
                continue;
            }
            let Some(n) = number(&s["value"]) else { continue };
            let kilo = s["unit"].as_str().is_some_and(|u| u.starts_with('k'));
            let n = if kilo { n * 1000.0 } else { n };
            let into = match s["measurand"].as_str().unwrap_or("Energy.Active.Import.Register") {
                "Energy.Active.Import.Register" => &mut energy,
                "Power.Active.Import" => &mut power,
                "Current.Import" => &mut current,
                "Voltage" => &mut voltage,
                _ => continue,
            };
            match s["phase"].as_str() {
                None | Some("") => into.whole = Some(n),
                Some("L1" | "L2" | "L3" | "L1-N" | "L2-N" | "L3-N") => into.each.push(n),
                // Between two phases, or the neutral.
                Some(_) => {}
            }
        }
        self.energy_wh = energy.sum().or(self.energy_wh);
        self.voltage = voltage.whole.or_else(|| voltage.each.iter().copied().find(|v| *v > 0.0)).or(self.voltage);
        if !current.each.is_empty() {
            self.currents = current.each;
        } else if let Some(a) = current.whole {
            self.currents = vec![a];
        }
        // Not told: worked out from the currents.
        self.power_w = power.sum();
    }

    pub fn power(&self) -> f64 {
        self.power_w.unwrap_or_else(|| self.currents.iter().sum::<f64>() * self.voltage.unwrap_or(230.0))
    }

    /// The phases with a current, once told apart.
    pub fn phases(&self) -> Option<usize> {
        (self.currents.len() > 1).then(|| self.currents.iter().filter(|a| **a > 0.5).count()).filter(|n| *n > 0)
    }

    pub fn single_current(&self) -> Option<f64> {
        let mut used = self.currents.iter().filter(|a| **a > 0.5);
        used.next().copied().filter(|_| used.next().is_none())
    }

    /// No charge any more: only its meter stays.
    pub fn rest(&mut self) {
        self.power_w = None;
        self.currents.clear();
    }
}
