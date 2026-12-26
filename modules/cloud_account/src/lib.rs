//! What the modules of cloud accounts share: the access of the account, kept and renewed, calls
//! and their refusals, and the list of devices with their states made from one place.

use breezone_module_sdk::{device, host, json, DeviceInfo, Error, Result, State, Value};

mod browser;

pub use browser::{header, Browser};

const TIMEOUT_MS: u32 = 20_000;
/// The access is renewed this long before its end.
const MARGIN_S: i64 = 120;

/// A filled text of an object.
pub fn text(v: &Value, key: &str) -> Option<String> {
    v[key].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string)
}

/// A field the account must have.
pub fn need(account: &Value, key: &str) -> Result<String> {
    text(account, key).ok_or_else(|| Error::Invalid(format!("« {key} » is required")))
}

pub fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The body of a form, or what follows the `?` of an address.
pub fn form(fields: &[(&str, &str)]) -> String {
    fields.iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&")
}

/// The code of an authorisation: itself, or taken from the address the browser reached.
pub fn code_of(text: &str) -> Option<String> {
    let t = text.trim();
    let code = t.split_once("code=").map_or(t, |(_, rest)| rest.split(['&', '#']).next().unwrap_or_default());
    let (mut out, mut bytes) = (vec![], code.bytes());
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let pair = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    let code = String::from_utf8(out).ok()?;
    (!code.is_empty() && !code.contains("://") && !code.contains(' ')).then_some(code)
}

/// The seconds of `2020-03-23T16:08:51.123+01:00`; UTC when it says no zone.
pub fn time(text: &str) -> Option<i64> {
    let n = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let days = days(y, m, d);
    let at = days * 86_400 + n(11, 13).unwrap_or(0) * 3600 + n(14, 16).unwrap_or(0) * 60 + n(17, 19).unwrap_or(0);
    let zone = text.get(19..).unwrap_or_default().trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let digits: String = zone.chars().filter(char::is_ascii_digit).collect();
    let off = digits.get(..4).and_then(|z| Some(z[..2].parse::<i64>().ok()? * 3600 + z[2..].parse::<i64>().ok()? * 60)).unwrap_or(0);
    Some(if zone.starts_with('-') { at + off } else { at - off })
}

/// Days since 1970 (Howard Hinnant's algorithm).
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * m + 2) / 5 + d - 1 - 719_468
}

/// The date (year, month, day) of a number of days since 1970.
pub fn date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

/// `2026-01-31` for a time in seconds.
pub fn day_text(at: i64) -> String {
    let (y, m, d) = date(at.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn round(v: f64, digits: i32) -> f64 {
    let by = 10f64.powi(digits);
    (v * by).round() / by
}

/// A number, written as one or as a text.
pub fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().replace(',', ".").parse().ok()).filter(|n: &f64| n.is_finite())
}

/// A state from an object; what is null is left out.
pub fn state(v: Value) -> State {
    match v {
        Value::Object(o) => o.into_iter().filter(|(_, v)| !v.is_null()).collect(),
        _ => State::new(),
    }
}

pub fn yes_no(v: bool) -> State {
    state(json!({"code": if v { "yes" } else { "no" }, "text": if v { "Oui" } else { "Non" }}))
}

/// Something shown: described and read from the same list.
#[derive(Debug, Clone)]
pub struct Shown {
    pub reference: String,
    pub kind: &'static str,
    pub of: &'static str,
    pub name: String,
    pub state: State,
}

/// `v`: the object of its state, what is null left out.
pub fn shown(reference: impl Into<String>, kind: &'static str, of: &'static str, name: impl Into<String>, v: Value) -> Shown {
    Shown { reference: reference.into(), kind, of, name: name.into(), state: state(v) }
}

/// A measure: value and unit.
pub fn measure(reference: impl Into<String>, name: impl Into<String>, value: f64, unit: &str) -> Shown {
    shown(reference, "sensor", "generic.sensor@1", name, json!({"value": value, "unit": (!unit.is_empty()).then_some(unit)}))
}

pub fn flag(reference: impl Into<String>, name: impl Into<String>, v: bool) -> Shown {
    Shown { reference: reference.into(), kind: "sensor", of: "generic.sensor@1", name: name.into(), state: yes_no(v) }
}

pub fn switch(reference: impl Into<String>, name: impl Into<String>, on: bool) -> Shown {
    shown(reference, "generic.switch", "generic.switch@1", name, json!({"on": on}))
}

pub fn select(reference: impl Into<String>, name: impl Into<String>, value: &str, options: &[&str]) -> Shown {
    shown(reference, "generic.select", "generic.select@1", name, json!({"value": value, "options": options}))
}

pub fn number_of(reference: impl Into<String>, name: impl Into<String>, value: f64, (min, max, step): (f64, f64, f64), unit: &str) -> Shown {
    let unit = (!unit.is_empty()).then_some(unit);
    shown(reference, "generic.number", "generic.number@1", name, json!({"value": value, "min": min, "max": max, "step": step, "unit": unit}))
}

/// The devices of what is shown: one by reference, with all it does.
pub fn devices(all: &[Shown]) -> Vec<DeviceInfo> {
    let mut out: Vec<DeviceInfo> = vec![];
    for s in all {
        match out.iter_mut().find(|d| d.reference == s.reference) {
            Some(d) => d.traits.push(s.of.into()),
            None => out.push(device(s.reference.clone(), s.kind, &[s.of], s.name.clone())),
        }
    }
    out
}

/// A button without a state has nothing to tell.
pub fn states(all: Vec<Shown>) -> Vec<(String, State)> {
    let mut out: Vec<(String, State)> = vec![];
    for s in all.into_iter().filter(|s| !s.state.is_empty()) {
        match out.iter_mut().find(|(r, _)| *r == s.reference) {
            Some((_, kept)) => kept.extend(s.state),
            None => out.push((s.reference, s.state)),
        }
    }
    out
}

/// The `on` of a command.
pub fn wants(params: &State) -> Result<bool> {
    params.get("on").and_then(Value::as_bool).ok_or_else(|| Error::Invalid("`on` is required".into()))
}

/// The number of a command (`value`, `setpoint`…), kept within its bounds.
pub fn asked(params: &State, key: &str, min: f64, max: f64, step: f64) -> Result<f64> {
    let v = params.get(key).and_then(Value::as_f64).ok_or_else(|| Error::Invalid(format!("`{key}` is required")))?;
    Ok(round(((v - min) / step).round() * step + min, 3).clamp(min, max))
}

/// The choice of a command, among those offered: its place.
pub fn choice(params: &State, options: &[&str]) -> Result<usize> {
    let said = params.get("value").and_then(Value::as_str).unwrap_or_default();
    options.iter().position(|o| *o == said).ok_or_else(|| Error::Invalid(format!("{said}: no such choice")))
}

pub fn unsupported(reference: &str, trait_name: &str, action: &str) -> Error {
    Error::Unsupported(format!("{reference}: {trait_name}.{action}"))
}

/// How long a refused password waits: only the user can correct it.
pub const REFUSED_S: i64 = 12 * 3600;

/// A service with an account.
#[derive(Clone, Copy)]
pub struct Maker {
    /// The module, whose account it is.
    pub kind: &'static str,
    pub name: &'static str,
}

impl Maker {
    pub fn refused(&self) -> Error {
        Error::Invalid(format!("{} refuses the e-mail or the password", self.name))
    }

    pub fn lost(&self) -> Error {
        Error::Invalid(format!("{} refuses this account: connect it again in Settings › Accounts and services", self.name))
    }

    pub fn empty(&self) -> Error {
        Error::Invalid(format!("no device in this {} account", self.name))
    }

    pub fn unexpected(&self) -> Error {
        Error::Unreachable(format!("{}: unexpected answer", self.name))
    }

    /// A call whose refusals the caller reads itself: only what is out of its hands is an error.
    pub fn send(&self, method: &str, url: &str, headers: &[(&str, &str)], body: Option<&str>) -> Result<host::Answer> {
        let a = host::request(method, url, headers, body.map(str::as_bytes), TIMEOUT_MS)?;
        match a.status {
            429 => Err(Error::Unreachable(format!("{}: too many calls, trying again later", self.name))),
            s if s >= 500 => Err(Error::Unreachable(format!("{}: HTTP {s}", self.name))),
            _ => Ok(a),
        }
    }

    /// The access of the account, taken again when it ends. `login` gives what to keep of the
    /// account: `access_token` and `expires_at`, and what else it wants.
    pub fn token(&self, login: impl Fn(&Value) -> Result<Value>) -> Result<String> {
        let account = host::account(self.kind)?;
        if let Some(t) = text(&account, "access_token").filter(|_| account["expires_at"].as_i64().unwrap_or(0) > host::now() + MARGIN_S) {
            return Ok(t);
        }
        let kept = login(&account)?;
        let t = text(&kept, "access_token").ok_or_else(|| self.unexpected())?;
        host::account_update(&kept)?;
        Ok(t)
    }

    /// Forgets the access: the next [`Maker::token`] takes another.
    pub fn expire(&self) -> Result<()> {
        host::account_update(&json!({"expires_at": 0}))
    }

    /// Forgets all of the access, before the account is checked with what was just typed.
    pub fn restart(&self) -> Result<()> {
        host::account_update(&json!({"expires_at": 0, "access_token": null, "refresh_token": null, "held": null}))
    }

    /// A call with the access of the account, taken again when it is refused. Gives the status and
    /// the JSON of the answer.
    pub fn call(&self, login: impl Fn(&Value) -> Result<Value>, send: impl Fn(&str) -> Result<host::Answer>) -> Result<(u16, Value)> {
        for again in [false, true] {
            let a = send(&self.token(&login)?)?;
            if a.status != 401 {
                return Ok((a.status, a.json().unwrap_or(Value::Null)));
            }
            if !again {
                self.expire()?;
            }
        }
        Err(self.lost())
    }

    /// The answer of a call that went well, or why it did not.
    pub fn good(&self, answer: (u16, Value)) -> Result<Value> {
        match answer.0 {
            200..=299 => Ok(answer.1),
            403 => Err(self.lost()),
            s => Err(Error::Unreachable(format!("{}: HTTP {s}", self.name))),
        }
    }

    /// Keeps why the service refused: a service locks an account that insists, and what it refused
    /// stays refused until the user corrects it. [`Maker::held`] says it again meanwhile, even
    /// when the module starts again; [`Maker::restart`] and [`Maker::release`] forget it.
    pub fn hold(&self, why: Error, secs: i64) -> Error {
        let (kind, said) = match &why {
            Error::Invalid(m) => ("invalid", m),
            Error::Unreachable(m) => ("unreachable", m),
            _ => return why,
        };
        if let Err(e) = host::account_update(&json!({"held": {"until": host::now() + secs, "kind": kind, "why": said}})) {
            host::log("warn", &format!("{}: {e:?}", self.name));
        }
        why
    }

    pub fn held(&self, account: &Value) -> Result<()> {
        let held = &account["held"];
        if held["until"].as_i64().is_none_or(|until| host::now() >= until) {
            return Ok(());
        }
        let why = text(held, "why").unwrap_or_default();
        Err(if held["kind"] == "invalid" { Error::Invalid(why) } else { Error::Unreachable(why) })
    }

    /// Before the account is checked with what was just typed.
    pub fn release(&self) -> Result<()> {
        host::account_update(&json!({"held": null}))
    }

    /// Shows the names of the devices with the account.
    pub fn tell(&self, names: &[String]) -> Result<()> {
        if names.is_empty() {
            return Err(self.empty());
        }
        host::account_update(&json!({"shown": {"devices": names}}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_dates() {
        assert_eq!(time("1970-01-02T00:00:00Z"), Some(86_400));
        assert_eq!(time("2020-03-23T16:08:51.250+01:00"), time("2020-03-23T15:08:51Z"));
        assert_eq!(time("2026-02-28"), Some(days(2026, 2, 28) * 86_400));
        for d in [0, 59, 60, 11_016, 20_512, 20_513, 24_836] {
            let (y, m, day) = date(d);
            assert_eq!(days(y, m, day), d);
        }
        assert_eq!(day_text(1_767_225_600), "2026-01-01");
    }

    #[test]
    fn codes_and_forms() {
        assert_eq!(code_of(" https://x.org/cb?state=a&code=ab%2Fc%3D&scope=x ").as_deref(), Some("ab/c="));
        assert_eq!(code_of("abc").as_deref(), Some("abc"));
        assert_eq!(code_of("https://x.org/cb?error=denied"), None);
        assert_eq!(form(&[("a", "b c"), ("e", "x@y.fr")]), "a=b%20c&e=x%40y.fr");
        assert_eq!(number(&json!("12,5")), Some(12.5));
    }
}
