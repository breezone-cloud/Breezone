//! Atlantic, Thermor and Sauter, through the Cozytouch account. Atlantic has two platforms, and an
//! account may have appliances on both:
//!
//! - its own (`apis.groupe-atlantic.com`): the account, the room thermostats, air conditioners and
//!   recent water heaters, each a list of numbered capabilities (`atlantic`);
//! - Overkiz (`ha110-1.overkiz.com`), where the Cozytouch bridge puts its radiators, towel dryers,
//!   water heaters and heat pumps (`bridge`), entered with a token the first one gives.

mod atlantic;
mod bridge;
#[cfg(test)]
mod tests;

use breezone_module_sdk::{host, json, module, Described, Driver, Error, Result, Service, State, Value};
use cloud_account::{devices, form, need, states, text, unsupported, Browser, Maker, Shown, REFUSED_S};
use std::cell::{Cell, RefCell};

const API: &str = "https://apis.groupe-atlantic.com";
/// The client of the Cozytouch application, the same for everyone.
const CLIENT: &str = "Basic Q3RfMUpWeVRtSUxYOEllZkE3YVVOQmpGblpVYToyRWNORHpfZHkzNDJVSnFvMlo3cFNKTnZVdjBh";
const BRIDGE: &str = "https://ha110-1.overkiz.com/enduser-mobile-web/enduserAPI";
const COZYTOUCH: Maker = Maker { kind: "cozytouch", name: "Cozytouch" };
const FRESH_S: i64 = 120;
/// An account without a bridge is asked for one again after this.
const NO_BRIDGE_S: i64 = 6 * 3600;
/// What was asked shows this long before it is read again.
const HOLD_S: i64 = 30;

fn login(account: &Value) -> Result<Value> {
    COZYTOUCH.held(account)?;
    let (email, password) = (need(account, "email")?, need(account, "password")?);
    let scope = format!("openid device_{}", host::now());
    let body = form(&[("grant_type", "password"), ("scope", &scope), ("username", &format!("GA-PRIVATEPERSON/{email}")), ("password", &password)]);
    let a = COZYTOUCH.send("POST", &format!("{API}/users/token"), &[("Authorization", CLIENT), ("Content-Type", "application/x-www-form-urlencoded")], Some(&body))?;
    let v = a.json().unwrap_or(Value::Null);
    let access =
        text(&v, "access_token")
            .ok_or_else(|| if v["error"].as_str() == Some("invalid_grant") { COZYTOUCH.hold(COZYTOUCH.refused(), REFUSED_S) } else { COZYTOUCH.unexpected() })?;
    Ok(json!({"access_token": access, "expires_at": host::now() + v["expires_in"].as_i64().unwrap_or(3600)}))
}

fn ask(method: &str, path: &str, body: Option<&Value>) -> Result<(u16, Value)> {
    let body = body.map(Value::to_string);
    COZYTOUCH.call(login, |token| {
        let bearer = format!("Bearer {token}");
        COZYTOUCH.send(method, &format!("{API}{path}"), &[("Authorization", &bearer), ("Content-Type", "application/json")], body.as_deref())
    })
}

/// Writes a capability of an appliance of Atlantic's own platform.
fn write(device: i64, capability: i64, value: &str) -> Result<()> {
    let id = COZYTOUCH.good(ask("POST", "/magellan/executions/writecapability", Some(&json!({"capabilityId": capability, "deviceId": device, "value": value})))?)?;
    // 1 waiting, 2 under way, 3 done; what comes after is a refusal.
    if let Some(id) = id.as_i64() {
        let done = COZYTOUCH.good(ask("GET", &format!("/magellan/executions/{id}"), None)?)?;
        if done["state"].as_i64().is_some_and(|s| s > 3) {
            return Err(Error::Invalid("Cozytouch: the appliance refuses this setting".into()));
        }
    }
    Ok(())
}

pub struct Cozytouch {
    own: RefCell<Vec<atlantic::Appliance>>,
    bridged: RefCell<bridge::Setup>,
    /// The session of the bridge's platform: a cookie.
    session: Browser,
    open: Cell<bool>,
    until: Cell<i64>,
    no_bridge_until: Cell<i64>,
}

impl Cozytouch {
    fn enter(&self) -> Result<bool> {
        let Some(jwt) = bridge_token()? else { return Ok(false) };
        let a = self.session.page("POST", &format!("{BRIDGE}/login"), &[("Content-Type", "application/x-www-form-urlencoded")], Some(&form(&[("jwt", &jwt)])))?;
        self.open.set(a.status == 200);
        Ok(a.status == 200)
    }

    /// A call to the bridge's platform, entered again when its session ended. None: this account
    /// has nothing there.
    fn bridge(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Option<(u16, Value)>> {
        let body = body.map(Value::to_string);
        for _ in 0..2 {
            if !self.open.get() && !self.enter()? {
                return Ok(None);
            }
            let a = self.session.page(method, &format!("{BRIDGE}/{path}"), &[("Accept", "application/json"), ("Content-Type", "application/json")], body.as_deref())?;
            if a.status != 401 {
                return Ok(Some((a.status, a.json().unwrap_or(Value::Null))));
            }
            self.open.set(false);
        }
        Ok(None)
    }

    fn refresh(&self) -> Result<()> {
        let now = host::now();
        if now < self.until.get() {
            return Ok(());
        }
        let v = COZYTOUCH.good(ask("GET", "/magellan/cozytouch/setupviewv2", None)?)?;
        *self.own.borrow_mut() = atlantic::appliances(&v[0]);
        if now >= self.no_bridge_until.get() {
            match self.bridge("GET", "setup/devices", None)? {
                Some((200, v)) => self.bridged.borrow_mut().take(&v),
                Some((400..=499, _)) | None => {
                    self.bridged.borrow_mut().take(&Value::Null);
                    self.no_bridge_until.set(now + NO_BRIDGE_S);
                }
                Some(other) => {
                    COZYTOUCH.good(other)?;
                }
            }
        }
        self.until.set(now + FRESH_S);
        Ok(())
    }

    fn shown(&self) -> Vec<Shown> {
        self.own.borrow().iter().flat_map(atlantic::Appliance::shown).chain(self.bridged.borrow().shown()).collect()
    }
}

/// The token for the bridge's platform: a text, between quotes or not.
fn bridge_token() -> Result<Option<String>> {
    let (status, v) = COZYTOUCH.call(login, |token| {
        let bearer = format!("Bearer {token}");
        let mut a = COZYTOUCH.send("GET", &format!("{API}/magellan/accounts/jwt"), &[("Authorization", &bearer)], None)?;
        a.body = Value::from(String::from_utf8_lossy(&a.body).trim().trim_matches('"')).to_string().into_bytes();
        Ok(a)
    })?;
    Ok(v.as_str().filter(|t| status == 200 && !t.is_empty()).map(str::to_string))
}

impl Driver for Cozytouch {
    fn open(_config: Value, _secret: Option<Value>) -> Result<Self> {
        Ok(Cozytouch {
            own: RefCell::default(),
            bridged: RefCell::default(),
            session: Browser::new("Breezone"),
            open: Cell::default(),
            until: Cell::default(),
            no_bridge_until: Cell::default(),
        })
    }

    fn describe(&self) -> Result<Described> {
        self.refresh()?;
        let shown = self.shown();
        if shown.is_empty() {
            return Err(COZYTOUCH.empty());
        }
        let first = shown[0].reference.split('/').next().unwrap_or_default().to_string();
        Ok(Described { model: "Cozytouch".into(), firmware: None, identity: Some(format!("cozytouch-{first}")), devices: devices(&shown) })
    }

    fn read(&self) -> Result<Vec<(String, State)>> {
        self.refresh()?;
        Ok(states(self.shown()))
    }

    fn act(&self, reference: &str, trait_name: &str, action: &str, params: &State) -> Result<()> {
        self.refresh()?;
        let refused = || unsupported(reference, trait_name, action);
        if action != "set" {
            return Err(refused());
        }
        let (id, part) = reference.split_once('/').unwrap_or((reference, ""));
        if let Some(a) = self.own.borrow_mut().iter_mut().find(|a| a.id.to_string() == id) {
            for (capability, value) in a.order(part, trait_name, params)?.ok_or_else(refused)? {
                write(a.id, capability, &value)?;
                a.set(capability, value);
            }
        } else {
            let (url, commands, expected) = self.bridged.borrow().order(reference, trait_name, params)?.ok_or_else(refused)?;
            let actions = json!([{"deviceURL": url, "commands": commands}]);
            match self.bridge("POST", "exec/apply", Some(&json!({"label": "Breezone", "actions": actions})))? {
                Some((200..=299, _)) => self.bridged.borrow_mut().expect(&url, expected),
                Some((400, _)) => return Err(Error::Invalid("Cozytouch: the appliance refuses this setting".into())),
                Some(other) => {
                    COZYTOUCH.good(other)?;
                }
                None => return Err(COZYTOUCH.lost()),
            }
        }
        self.until.set(host::now() + HOLD_S);
        host::changed();
        Ok(())
    }

    fn diagnostic(&self) -> Result<Value> {
        self.refresh()?;
        Ok(json!({"appliances": self.own.borrow().iter().map(atlantic::Appliance::diagnostic).collect::<Vec<_>>(), "bridge": self.bridged.borrow().diagnostic()}))
    }
}

pub struct Account;

impl Service for Account {
    fn check() -> Result<()> {
        COZYTOUCH.restart()?;
        let c = Cozytouch::open(Value::Null, None)?;
        c.refresh()?;
        let mut names: Vec<String> = c.own.borrow().iter().filter(|a| !a.shown().is_empty()).map(|a| a.name.clone()).collect();
        names.extend(c.bridged.borrow().names());
        COZYTOUCH.tell(&names)
    }

    fn query(contract: &str, query: &str, _params: Value) -> Result<Value> {
        Err(Error::Unsupported(format!("{contract} {query}")))
    }
}

module!(driver: Cozytouch, service: Account);
