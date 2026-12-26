//! Frisquet boilers, through the Frisquet Connect box and the account of its application:
//!
//!   POST /authentifications?app_id=…                      → the access and the boilers
//!   GET  /sites/{boiler}?token=…                          → all of a boiler (temperatures in tenths)
//!   GET  /sites/{boiler}/conso?types[]=CHF&types[]=SAN    → the gas, by month
//!   POST /ordres/{boiler} [{cle, valeur}]                 → commands
//!
//! The boiler takes an order when its box next calls, a minute or two later: until then what was
//! asked is what is shown.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{asked, choice, date, devices, flag, form, measure, need, number, select, shown, states, switch, text, unsupported, wants, Maker, Shown, REFUSED_S};
use std::cell::RefCell;

const API: &str = "https://fcutappli.frisquet.com/api/v1";
/// The application's own name for this API.
const APP: &str = "fsmFOoGzGEz0q6MPLtvA_z";
const AGENT: &str = "Frisquet Connect/2.6.1 (com.frisquetsa.connect; build:54; iOS 26.1.0) Alamofire/5.9.1";
const FRISQUET: Maker = Maker { kind: "frisquet", name: "Frisquet Connect" };
const ACCESS_S: i64 = 7 * 86_400;
const FRESH_S: i64 = 50;
/// An order is taken before this.
const ORDER_S: i64 = 180;
const GAS_S: i64 = 6 * 3600;

/// How a zone is driven: Frisquet's number and its word.
const MODES: [(i64, &str); 4] = [(5, "Programme"), (6, "Confort"), (7, "Réduit"), (8, "Hors gel")];
const MODE_NAMES: [&str; 4] = [MODES[0].1, MODES[1].1, MODES[2].1, MODES[3].1];
const AUTO: i64 = 5;
const COMFORT: i64 = 6;
const FROST: i64 = 8;

fn login(account: &Value) -> Result<Value> {
    FRISQUET.held(account)?;
    let body = form(&[("locale", "fr"), ("email", &need(account, "email")?), ("password", &need(account, "password")?), ("type_client", "IOS")]);
    let headers = [("User-Agent", AGENT), ("Accept", "application/json"), ("Content-Type", "application/x-www-form-urlencoded")];
    let a = FRISQUET.send("POST", &format!("{API}/authentifications?app_id={APP}"), &headers, Some(&body))?;
    if a.status >= 400 {
        return Err(FRISQUET.hold(FRISQUET.refused(), REFUSED_S));
    }
    let v = a.json().unwrap_or(Value::Null);
    if v["maintenance_en_cours"].as_bool() == Some(true) {
        return Err(Error::Unreachable("Frisquet Connect is under maintenance".into()));
    }
    let access = text(&v, "token").ok_or_else(|| FRISQUET.unexpected())?;
    let boilers: Vec<Value> = v["utilisateur"]["sites"].as_array().into_iter().flatten().filter_map(|s| id_of(s).map(|id| json!({"id": id, "name": text(s, "nom")}))).collect();
    Ok(json!({"access_token": access, "expires_at": host::now() + ACCESS_S, "boilers": boilers}))
}

fn id_of(site: &Value) -> Option<String> {
    let id = &site["identifiant_chaudiere"];
    id.as_str().map(str::to_string).or_else(|| id.as_i64().map(|n| n.to_string())).filter(|i| !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

fn call(method: &str, path: &str, query: &str, body: Option<&Value>) -> Result<Value> {
    let body = body.map(Value::to_string);
    FRISQUET.good(FRISQUET.call(login, |token| {
        let url = format!("{API}{path}?{query}token={token}");
        let mut a = FRISQUET.send(method, &url, &[("User-Agent", AGENT), ("Accept", "application/json"), ("Content-Type", "application/json")], body.as_deref())?;
        if a.status == 403 {
            a.status = 401;
        }
        Ok(a)
    })?)
}

fn boilers() -> Result<Vec<(String, String)>> {
    FRISQUET.token(login)?;
    let account = host::account(FRISQUET.kind)?;
    Ok(account["boilers"].as_array().into_iter().flatten().filter_map(|b| Some((text(b, "id")?, text(b, "name").unwrap_or_else(|| "Chaudière".into())))).collect())
}

/// What a mode of the hot water is called: Frisquet draws a clock, or leaves a space, behind the
/// ones that follow the program.
fn water_word(name: &str) -> String {
    let base: String = name.chars().filter(char::is_ascii).collect::<String>().trim().to_string();
    let timed = !name.is_ascii() || name.ends_with(' ');
    match (base.to_lowercase().replace(' ', "").as_str(), timed) {
        ("eco", true) => "Éco, programme".into(),
        ("eco", _) => "Éco".into(),
        ("eco+", true) => "Éco+, programme".into(),
        ("stop", _) => "Arrêt".into(),
        ("on", _) => "Marche".into(),
        _ => base,
    }
}

/// The modes of the hot water: Frisquet's number and the word shown.
type Modes = Vec<(i64, String)>;

struct Boiler {
    id: String,
    name: String,
    site: Value,
    gas: Value,
    gas_at: i64,
    /// Not asked again before.
    until: i64,
}

fn tenths(v: &Value) -> Option<f64> {
    v.as_f64().map(|t| (t.round()) / 10.0)
}

fn mode_word(mode: i64) -> &'static str {
    MODES.iter().find(|(m, _)| *m == mode).map_or(MODES[0].1, |(_, w)| w)
}

impl Boiler {
    fn refresh(&mut self) -> Result<()> {
        let now = host::now();
        if now >= self.until || self.site.is_null() {
            self.site = call("GET", &format!("/sites/{}", self.id), "", None)?;
            self.until = now + FRESH_S;
        }
        if now - self.gas_at >= GAS_S {
            // Not every boiler counts its gas.
            self.gas = call("GET", &format!("/sites/{}/conso", self.id), "types[]=CHF&types[]=SAN&", None).unwrap_or(Value::Null);
            self.gas_at = now;
        }
        Ok(())
    }

    fn zones(&self) -> impl Iterator<Item = (i64, &Value)> {
        self.site["zones"].as_array().into_iter().flatten().filter_map(|z| Some((z["numero"].as_i64()?, z))).filter(|(_, z)| z["carac_zone"].is_object())
    }

    /// The setpoint a zone follows now, by the key of Frisquet.
    fn followed(&self, zone: &Value) -> &'static str {
        if self.site["vacances"]["MODE_VACANCES"].as_bool() == Some(true) {
            return "CONS_HG";
        }
        match zone["carac_zone"]["MODE"].as_i64() {
            Some(COMFORT) => "CONS_CONF",
            Some(FROST) => "CONS_HG",
            _ => "CONS_RED",
        }
    }

    /// The hot water: the key of its orders, its mode, and those there are.
    fn water(&self) -> Option<(&'static str, i64, Modes)> {
        let key = ["MODE_ECS", "MODE_ECS_PAC"].into_iter().find(|k| self.site["ecs"][*k].is_object())?;
        let mut modes: Modes = vec![];
        for m in self.site["modes_ecs"].as_array().into_iter().flatten() {
            if let Some((id, word)) = m["id"].as_i64().zip(m["nom"].as_str().map(water_word)) {
                if !modes.iter().any(|(_, w)| *w == word) {
                    modes.push((id, word));
                }
            }
        }
        Some((key, self.site["ecs"][key]["id"].as_i64()?, modes)).filter(|(.., m)| !m.is_empty())
    }

    fn shown(&self) -> Vec<Shown> {
        let mut out = vec![];
        let id = &self.id;
        let name = |label: &str| format!("{} – {label}", self.name);
        for (n, z) in self.zones() {
            let c = &z["carac_zone"];
            let title = name(&text(z, "nom").unwrap_or_else(|| format!("zone {n}")));
            let chosen = c["SELECTEUR"].as_i64().unwrap_or(AUTO);
            let (room, setpoint) = (tenths(&c["TAMB"]), tenths(&c["CAMB"]));
            out.push(shown(
                format!("{id}/z{n}"),
                "climate.zone",
                "climate.zone@1",
                title.clone(),
                json!({
                    "on": chosen != FROST,
                    "mode": match chosen { FROST => "stop", AUTO => "auto", _ => "heating" },
                    "room_temp": room,
                    "setpoint": setpoint,
                    "demand": chosen != FROST && room.zip(setpoint).is_some_and(|(r, s)| r < s),
                }),
            ));
            out.push(select(format!("{id}/z{n}/mode"), format!("{title}, mode"), mode_word(chosen), &MODE_NAMES));
            if z["boost_disponible"].as_bool() == Some(true) {
                out.push(switch(format!("{id}/z{n}/boost"), format!("{title}, boost"), c["ACTIVITE_BOOST"].as_bool() == Some(true)));
            }
        }
        if let Some((_, mode, modes)) = self.water() {
            let words: Vec<&str> = modes.iter().map(|(_, w)| w.as_str()).collect();
            let now = modes.iter().find(|(id, _)| *id == mode).map_or(words[0], |(_, w)| w);
            out.push(select(format!("{id}/water"), name("eau chaude"), now, &words));
        }
        if let Some(t) = tenths(&self.site["environnement"]["T_EXT"]) {
            out.push(shown(format!("{id}/outdoor"), "sensor", "environment.sensor@1", name("extérieur"), json!({"temperature": t})));
        }
        let alarms: Vec<String> = self.site["alarmes"].as_array().into_iter().flatten().filter_map(|a| text(a, "nom")).collect();
        let mut alarm = flag(format!("{id}/alarm"), name("alarme"), !alarms.is_empty());
        if !alarms.is_empty() {
            alarm.state.insert("text".into(), json!(alarms.join(", ")));
        }
        out.push(alarm);
        let (year, month, _) = date(host::now().div_euclid(86_400));
        for (key, label) in [("CHF", "chauffage"), ("SAN", "eau chaude")] {
            let Some(all) = self.gas[key].as_array() else { continue };
            let sum = |of: &dyn Fn(&Value) -> bool| -> f64 { all.iter().filter(|e| of(e)).filter_map(|e| number(&e["valeur"])).filter(|v| *v >= 0.0).sum::<f64>().round() };
            let is = |v: &Value, n: i64| number(v) == Some(n as f64);
            out.push(measure(format!("{id}/gas/{key}/month"), name(&format!("gaz du {label}, ce mois")), sum(&|e| is(&e["annee"], year) && is(&e["mois"], month)), "kWh"));
            out.push(measure(format!("{id}/gas/{key}/year"), name(&format!("gaz du {label}, cette année")), sum(&|e| is(&e["annee"], year)), "kWh"));
        }
        out
    }

    /// Sends orders, and shows them as done: `at` is where each is told.
    fn order(&mut self, orders: &[(String, i64)], done: impl Fn(&mut Value)) -> Result<()> {
        let body: Vec<Value> = orders.iter().map(|(k, v)| json!({"cle": k, "valeur": v.to_string()})).collect();
        call("POST", &format!("/ordres/{}", self.id), "", Some(&Value::from(body)))?;
        done(&mut self.site);
        self.until = host::now() + ORDER_S;
        host::changed();
        Ok(())
    }

    fn act(&mut self, part: &str, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        let refused = || unsupported(reference, trait_name, action);
        if part == "water" {
            let (key, _, modes) = self.water().ok_or_else(refused)?;
            let words: Vec<&str> = modes.iter().map(|(_, w)| w.as_str()).collect();
            let id = modes[choice(params, &words)?].0;
            return self.order(&[(key.into(), id)], |s| s["ecs"][key]["id"] = json!(id));
        }
        let (n, what) = part.strip_prefix('z').map(|p| p.split_once('/').unwrap_or((p, ""))).and_then(|(n, w)| Some((n.parse::<i64>().ok()?, w))).ok_or_else(refused)?;
        let zone = self.zones().find(|(z, _)| *z == n).map(|(_, z)| z.clone()).ok_or_else(refused)?;
        let put = |key: &'static str, v: Value| {
            move |s: &mut Value| {
                for z in s["zones"].as_array_mut().into_iter().flatten().filter(|z| z["numero"].as_i64() == Some(n)) {
                    z["carac_zone"][key] = v.clone();
                }
            }
        };
        let selector = |b: &mut Self, mode: i64| {
            let mut orders = vec![(format!("SELECTEUR_Z{n}"), mode)];
            // An override would keep the zone from its program.
            if mode == AUTO && zone["carac_zone"]["DERO"].as_bool() == Some(true) {
                orders.push(("MODE_DERO".into(), 0));
            }
            let setpoint = match mode {
                COMFORT => zone["carac_zone"]["CONS_CONF"].clone(),
                FROST => zone["carac_zone"]["CONS_HG"].clone(),
                7 => zone["carac_zone"]["CONS_RED"].clone(),
                _ => zone["carac_zone"]["CAMB"].clone(),
            };
            b.order(&orders, |s| {
                put("SELECTEUR", json!(mode))(s);
                put("CAMB", setpoint.clone())(s);
                if mode != AUTO {
                    put("MODE", json!(mode))(s);
                }
            })
        };
        match (what, trait_name) {
            ("", "climate.zone") => {
                let mode = params.get("mode").and_then(Value::as_str);
                let wanted = match (mode, params.get("on").and_then(Value::as_bool)) {
                    (Some("stop"), _) | (None, Some(false)) => Some(FROST),
                    (Some("heating"), _) => Some(COMFORT),
                    (Some("auto"), _) | (None, Some(true)) => Some(AUTO),
                    (Some(_), _) => return Err(refused()),
                    (None, None) => None,
                };
                if let Some(mode) = wanted {
                    selector(self, mode)?;
                }
                if params.contains_key("setpoint") {
                    let t = (asked(params, "setpoint", 5.0, 30.0, 0.5)? * 10.0).round() as i64;
                    let zone = self.zones().find(|(z, _)| *z == n).map(|(_, z)| z.clone()).ok_or_else(refused)?;
                    let key = self.followed(&zone);
                    self.order(&[(format!("{key}_Z{n}"), t)], |s| {
                        put(key, json!(t))(s);
                        put("CAMB", json!(t))(s);
                    })?;
                }
                Ok(())
            }
            ("mode", _) => selector(self, MODES[choice(params, &MODE_NAMES)?].0),
            ("boost", _) => {
                let on = wants(params)?;
                self.order(&[(format!("ACTIVITE_BOOST_Z{n}"), i64::from(on))], put("ACTIVITE_BOOST", json!(on)))
            }
            _ => Err(refused()),
        }
    }
}

pub struct Frisquet {
    boilers: RefCell<Vec<Boiler>>,
}

impl Frisquet {
    fn refresh(&self) -> Result<()> {
        let mut kept = self.boilers.borrow_mut();
        if kept.is_empty() {
            *kept = boilers()?.into_iter().map(|(id, name)| Boiler { id, name, site: Value::Null, gas: Value::Null, gas_at: 0, until: 0 }).collect();
        }
        if kept.is_empty() {
            return Err(FRISQUET.empty());
        }
        kept.iter_mut().try_for_each(Boiler::refresh)
    }

    fn shown(&self) -> Vec<Shown> {
        self.boilers.borrow().iter().flat_map(Boiler::shown).collect()
    }
}

impl Driver for Frisquet {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Frisquet { boilers: RefCell::default() })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let all = self.boilers.borrow();
        let product = &all[0].site["produit"];
        let model = ["chaudiere", "gamme", "puissance"].iter().filter_map(|k| text(product, k)).collect::<Vec<_>>().join(" ");
        Ok(Described {
            model: if model.is_empty() { "Frisquet".into() } else { model },
            firmware: None,
            identity: Some(format!("frisquet-{}", all[0].id)),
            devices: devices(&all.iter().flat_map(Boiler::shown).collect::<Vec<_>>()),
        })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(states(self.shown()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        if self.boilers.borrow().is_empty() {
            self.refresh()?;
        }
        let mut all = self.boilers.borrow_mut();
        let found = reference.split_once('/').and_then(|(id, part)| Some((all.iter_mut().find(|b| b.id == id)?, part)));
        let (boiler, part) = found.ok_or_else(|| unsupported(reference, trait_name, action))?;
        boiler.act(part, reference, trait_name, action, params)
    }

    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        let all: Vec<Value> =
            self.boilers.borrow().iter().map(|b| json!({"zones": b.site["zones"], "ecs": b.site["ecs"], "modes_ecs": b.site["modes_ecs"], "produit": b.site["produit"]})).collect();
        Ok(json!({"boilers": all}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        FRISQUET.restart()?;
        FRISQUET.tell(&boilers()?.into_iter().map(|(_, name)| name).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Frisquet, service: Account);
