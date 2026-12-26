//! Growatt inverters and batteries, through the account of the ShinePhone application:
//!
//!   POST /newTwoLoginAPI.do {userName, password}               → a session (cookies) and the plants
//!   GET  /PlantListAPI.do?userId=…                             → the plants
//!   GET  /newTwoPlantAPI.do?op=getAllDeviceListTwo&plantId=…   → a plant: totals and devices
//!   GET  /newTlxApi.do?op=getTlxDetailData&id=…                → an inverter MIN, MIC, MOD, NEO…
//!   GET  /newInverterAPI.do?op=getInverterDetailData&inverterId=…  → an older inverter
//!   POST /newMixApi.do?op=getSystemStatus_KW, getEnergyOverview    → a hybrid SPH
//!
//! Each region has its server; the account is on one of them. The data loggers send every five
//! minutes, and Growatt locks an account that signs in or asks too often.

#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{devices, form, need, number, round, shown, states, text, unsupported, Browser, Maker, Shown, REFUSED_S};
use md5::{Digest, Md5};
use std::cell::RefCell;

const GROWATT: Maker = Maker { kind: "growatt", name: "Growatt" };
const AGENT: &str = "ShinePhone/8.1.17 (iPhone; iOS 15.6.1; Scale/2.00)";
const SERVERS: [&str; 3] = ["https://openapi.growatt.com", "https://openapi-us.growatt.com", "https://openapi-au.growatt.com"];
/// A session is kept this long when nothing says it ended.
const SESSION_S: i64 = 12 * 3600;
/// Two sign-ins are never closer.
const LOGIN_GAP_S: i64 = 600;
/// Once the account is locked.
const LOCKED_S: i64 = 24 * 3600;
const LIST_S: i64 = 3600;

/// The MD5 of the password, as the application writes it: a pair that starts with 0 starts with c.
fn hashed(password: &str) -> String {
    let hex: String = Md5::digest(password.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    hex.char_indices().map(|(i, c)| if i % 2 == 0 && c == '0' { 'c' } else { c }).collect()
}

fn login(account: &Value) -> Result<Value> {
    GROWATT.held(account)?;
    let now = host::now();
    if now - account["signed_at"].as_i64().unwrap_or(0) < LOGIN_GAP_S {
        return Err(Error::Unreachable("Growatt closed the session: signing in again in a few minutes".into()));
    }
    let body = form(&[("userName", &need(account, "username")?), ("password", &hashed(&need(account, "password")?))]);
    // The account is on the server of its region: the one it was found on, or each in turn.
    let known = text(account, "server");
    let servers: Vec<&str> = known.as_deref().map_or_else(|| SERVERS.to_vec(), |s| vec![s]);
    for server in servers {
        let b = Browser::new(AGENT);
        let a = b.page("POST", &format!("{server}/newTwoLoginAPI.do"), &[("Content-Type", "application/x-www-form-urlencoded")], Some(&body))?;
        let back = a.json().map_err(|_| GROWATT.unexpected())?["back"].clone();
        if back["success"].as_bool() == Some(true) {
            let user = &back["user"]["id"];
            let user = user.as_str().map(str::to_string).or_else(|| user.as_i64().map(|n| n.to_string())).unwrap_or_default();
            return Ok(json!({"access_token": b.kept(), "expires_at": now + SESSION_S, "signed_at": now, "server": server, "user": user}));
        }
        if back["msg"].as_str() == Some("507") || back["msg"].as_i64() == Some(507) {
            return Err(GROWATT.hold(Error::Invalid("Growatt locked this account for a while: try again tomorrow".into()), LOCKED_S));
        }
    }
    Err(GROWATT.hold(Error::Invalid("Growatt refuses the user name or the password".into()), REFUSED_S))
}

fn call(method: &str, path: &str, body: Option<&str>) -> Result<Value> {
    GROWATT.good(GROWATT.call(login, |cookies| {
        let server = text(&host::account(GROWATT.kind)?, "server").unwrap_or_else(|| SERVERS[0].into());
        let headers: &[(&str, &str)] = if body.is_some() { &[("Content-Type", "application/x-www-form-urlencoded")] } else { &[] };
        let mut a = Browser::with(AGENT, cookies).page(method, &format!("{server}/{path}"), headers, body)?;
        // The end of a session shows as the sign-in page.
        if (300..400).contains(&a.status) || (a.status == 200 && a.json().is_err()) {
            a.status = 401;
        }
        Ok(a)
    })?)
}

fn id_of(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string).or_else(|| v.as_i64().map(|n| n.to_string())).filter(|i| !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// A number, even with its unit behind.
fn n(v: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|k| number(&v[*k]).or_else(|| v[*k].as_str()?.split_whitespace().next()?.parse().ok()))
}

fn plants() -> Result<Vec<(String, String)>> {
    GROWATT.token(login)?;
    let user = text(&host::account(GROWATT.kind)?, "user").unwrap_or_default();
    let v = call("GET", &format!("PlantListAPI.do?{}", form(&[("userId", &user)])), None)?;
    let all = v["back"]["data"].as_array().ok_or_else(|| GROWATT.unexpected())?;
    Ok(all.iter().filter_map(|p| Some((id_of(&p["plantId"])?, text(p, "plantName").unwrap_or_else(|| "Growatt".into())))).collect())
}

/// What an inverter says, in W and kWh whatever its family.
#[derive(Default)]
struct Reading {
    lost: bool,
    power: Option<f64>,
    today: Option<f64>,
    total: Option<f64>,
    temperature: Option<f64>,
    strings: usize,
    soc: Option<f64>,
    charge: Option<f64>,
    discharge: Option<f64>,
    import: Option<f64>,
    export: Option<f64>,
    import_total: Option<f64>,
    export_total: Option<f64>,
}

/// The object an answer wraps its values in.
fn unwrapped(v: &Value) -> &Value {
    let v = if v["data"].is_object() { &v["data"] } else { v };
    ["tlxBean", "tlx", "min", "mix"].iter().map(|k| &v[*k]).find(|i| i.is_object()).unwrap_or(v)
}

fn strings(v: &Value) -> usize {
    (1..=8).filter(|i| n(v, &[&format!("vpv{i}")]).is_some_and(|u| u > 0.0)).count()
}

fn tlx(v: &Value) -> Reading {
    let v = unwrapped(v);
    let sum = |keys: [&str; 2]| keys.iter().filter_map(|k| n(v, &[k])).reduce(|a, b| a + b);
    // Behind an inverter with a battery, only what the panels give is a production.
    let solar = n(v, &["epvTotal"]).is_some();
    Reading {
        lost: v["lost"].as_bool() == Some(true),
        power: n(v, &["ppv"]).or_else(|| n(v, &["pac"])),
        today: n(v, if solar { &["epvToday"] } else { &["eacToday"] }),
        total: n(v, if solar { &["epvTotal"] } else { &["eacTotal"] }),
        temperature: n(v, &["temp1", "temperature"]),
        strings: strings(v),
        soc: n(v, &["bmsSoc", "soc"]).filter(|s| *s > 0.0),
        charge: sum(["bdc1ChargePower", "bdc2ChargePower"]),
        discharge: sum(["bdc1DischargePower", "bdc2DischargePower"]),
        import: n(v, &["pacToUserTotal"]),
        export: n(v, &["pacToGridTotal"]),
        import_total: n(v, &["etoUserTotal"]),
        export_total: n(v, &["etoGridTotal"]),
    }
}

fn inverter(v: &Value) -> Reading {
    let v = unwrapped(v);
    Reading {
        lost: v["lost"].as_bool() == Some(true),
        power: n(v, &["pac"]).or_else(|| n(v, &["ppv"])),
        today: n(v, &["powerToday", "eToday"]),
        total: n(v, &["powerTotal", "eTotal"]),
        temperature: n(v, &["temperature"]),
        strings: strings(v),
        ..Reading::default()
    }
}

fn mix(now: &Value, sums: &Value) -> Reading {
    let (now, sums) = (&now["obj"], &sums["obj"]);
    let kw = |keys: &[&str]| n(now, keys).map(|p| p * 1000.0);
    Reading {
        lost: now["lost"].as_str().is_some_and(|l| l.contains("lost")),
        power: kw(&["ppv"]),
        today: n(sums, &["epvToday"]),
        total: n(sums, &["epvTotal"]),
        temperature: None,
        strings: ["vPv1", "vPv2"].iter().filter(|k| n(now, &[k]).is_some_and(|u| u > 0.0)).count(),
        soc: n(now, &["SOC"]),
        charge: kw(&["chargePower"]),
        discharge: kw(&["pdisCharge1"]),
        import: kw(&["pactouser"]),
        export: kw(&["pactogrid"]),
        import_total: n(sums, &["etouserTotal", "etoUserTotal"]),
        export_total: n(sums, &["etogridTotal", "etoGridTotal"]),
    }
}

impl Reading {
    fn shown(&self, id: &str, name: &str) -> Vec<Shown> {
        let power = |w: f64| round(w, 0);
        let mut out = vec![
            shown(id, "solar.inverter", "energy.power@1", name, json!({"power": power(self.power.filter(|_| !self.lost).unwrap_or(0.0).max(0.0))})),
            shown(
                id,
                "solar.inverter",
                "solar.inverter@1",
                name,
                json!({"energy_today": round(self.today.unwrap_or(0.0), 2), "energy_total": self.total.map(|t| round(t, 1)), "temperature": self.temperature.filter(|t| *t != 0.0), "panels": self.strings}),
            ),
        ];
        if self.lost {
            return out;
        }
        if let Some(soc) = self.soc {
            let (charge, discharge) = (self.charge.unwrap_or(0.0), self.discharge.unwrap_or(0.0));
            let status = if charge > discharge + 10.0 {
                "charging"
            } else if discharge > charge + 10.0 {
                "discharging"
            } else {
                "idle"
            };
            let (reference, title) = (format!("{id}/battery"), format!("{name} – batterie"));
            let state = json!({"soc": soc.clamp(0.0, 100.0).round() as i64, "status": status, "output_power": power(discharge)});
            out.push(shown(reference.clone(), "energy.battery", "energy.battery@1", title.clone(), state));
            out.push(shown(reference, "energy.battery", "energy.power@1", title, json!({"power": power(charge - discharge)})));
        }
        if let (Some(import), Some(export)) = (self.import, self.export) {
            let (reference, title) = (format!("{id}/grid"), format!("{name} – réseau"));
            out.push(shown(reference.clone(), "energy.meter", "energy.power@1", title.clone(), json!({"power": power(import - export)})));
            if let Some(total) = self.import_total {
                out.push(shown(reference, "energy.meter", "energy.meter@1", title, json!({"energy_in": round(total, 1), "energy_out": self.export_total.map(|e| round(e, 1))})));
            }
        }
        out
    }
}

struct Plant {
    id: String,
    name: String,
    /// Its devices read one by one: their family, number and name.
    parts: Vec<(String, String, String)>,
}

impl Plant {
    /// The plant itself: its totals, and its devices when they are to be known again.
    fn page(&mut self) -> Result<Reading> {
        let v = call("GET", &format!("newTwoPlantAPI.do?op=getAllDeviceListTwo&plantId={}&pageNum=1&pageSize=20", self.id), None)?;
        let all = v["deviceList"].as_array().ok_or_else(|| GROWATT.unexpected())?;
        self.parts = all
            .iter()
            .filter_map(|d| {
                let family = text(d, "deviceType").filter(|f| ["tlx", "inverter", "mix"].contains(&f.as_str()))?;
                let sn = id_of(&d["deviceSn"])?;
                let name = text(d, "deviceAilas").or_else(|| text(d, "deviceAlias")).unwrap_or_else(|| format!("Growatt {sn}"));
                Some((family, sn, name))
            })
            .collect();
        Ok(Reading { power: n(&v, &["invTodayPpv"]), today: n(&v, &["todayEnergy"]), total: n(&v, &["totalEnergy"]), ..Reading::default() })
    }

    fn part(&self, family: &str, sn: &str) -> Result<Reading> {
        Ok(match family {
            "tlx" => tlx(&call("GET", &format!("newTlxApi.do?op=getTlxDetailData&id={sn}"), None)?),
            "inverter" => inverter(&call("GET", &format!("newInverterAPI.do?op=getInverterDetailData&inverterId={sn}"), None)?),
            _ => {
                let body = form(&[("mixId", sn), ("plantId", &self.id)]);
                mix(&call("POST", "newMixApi.do?op=getSystemStatus_KW", Some(&body))?, &call("POST", "newMixApi.do?op=getEnergyOverview", Some(&body))?)
            }
        })
    }
}

#[derive(Default)]
pub struct Growatt {
    plants: RefCell<(i64, Vec<Plant>)>,
}

impl Growatt {
    fn shown(&self) -> Result<Vec<Shown>> {
        let now = host::now();
        let mut kept = self.plants.borrow_mut();
        let again = kept.1.is_empty() || now - kept.0 > LIST_S;
        if again {
            *kept = (now, plants()?.into_iter().map(|(id, name)| Plant { id, name, parts: vec![] }).collect());
        }
        if kept.1.is_empty() {
            return Err(GROWATT.empty());
        }
        let mut out = vec![];
        for p in &mut kept.1 {
            // A plant whose devices are not read one by one shows its totals.
            let whole = if again || p.parts.is_empty() { Some(p.page()?) } else { None };
            for (family, sn, name) in &p.parts {
                out.extend(p.part(family, sn)?.shown(sn, name));
            }
            if let Some(r) = whole.filter(|_| p.parts.is_empty()) {
                out.extend(r.shown(&format!("plant{}", p.id), &p.name));
            }
        }
        Ok(out)
    }
}

impl Driver for Growatt {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Growatt::default())
    }

    fn describe(&self) -> Result<Described> {
        let all = devices(&self.shown()?);
        let identity = self.plants.borrow().1.first().map(|p| format!("growatt-{}", p.id));
        Ok(Described { model: "Growatt".into(), firmware: None, identity, devices: all })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        Ok(states(self.shown()?))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, _params: &State) -> Result<()> {
        Err(unsupported(reference, trait_name, action))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        GROWATT.restart()?;
        host::account_update(&json!({"server": null, "signed_at": 0}))?;
        GROWATT.tell(&plants()?.into_iter().map(|(_, name)| name).collect::<Vec<_>>())
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Growatt, service: Account);
