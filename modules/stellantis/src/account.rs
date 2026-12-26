//! The sign-in of the application of a brand. The user signs in on the page of the brand, which
//! ends on an address only the telephone opens: the code is copied from there.

use crate::apps::{App, APPS};
use crate::STELLANTIS;
use base64::{engine::general_purpose::STANDARD, Engine};
use breezone_module_sdk::{host, json, Error, Result, Value};
use cloud_account::{code_of, encode, form, need, number, text};

const COUNTRIES: [(&str, &str); 30] = [
    ("france", "FR"),
    ("belgique", "BE"),
    ("belgium", "BE"),
    ("belgica", "BE"),
    ("luxembourg", "LU"),
    ("luxemburgo", "LU"),
    ("suisse", "CH"),
    ("switzerland", "CH"),
    ("suiza", "CH"),
    ("allemagne", "DE"),
    ("germany", "DE"),
    ("alemania", "DE"),
    ("espagne", "ES"),
    ("spain", "ES"),
    ("espana", "ES"),
    ("italie", "IT"),
    ("italy", "IT"),
    ("italia", "IT"),
    ("portugal", "PT"),
    ("pays-bas", "NL"),
    ("netherlands", "NL"),
    ("autriche", "AT"),
    ("austria", "AT"),
    ("royaume-uni", "GB"),
    ("united kingdom", "GB"),
    ("uk", "GB"),
    ("irlande", "IE"),
    ("ireland", "IE"),
    ("la reunion", "RE"),
    ("reunion", "RE"),
];

/// What this account signs in with.
pub struct Way {
    pub app: &'static App,
    pub client: &'static str,
    secret: &'static str,
    pub locale: &'static str,
}

fn plain(typed: &str) -> String {
    typed
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ë' => 'e',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

pub fn way(account: &Value) -> Result<Way> {
    let brand = plain(&need(account, "brand")?);
    let app = APPS
        .iter()
        .find(|a| brand.split(|c: char| !c.is_alphanumeric()).any(|w| w == a.key))
        .ok_or_else(|| Error::Invalid("the brand is Peugeot, Citroën, DS, Opel or Vauxhall".into()))?;
    let typed = plain(account["country"].as_str().unwrap_or_default());
    let home = if app.key == "vauxhall" { "GB" } else { "FR" };
    let country = if typed.is_empty() { home.to_string() } else { COUNTRIES.iter().find(|(k, _)| *k == typed).map_or_else(|| typed.to_uppercase(), |(_, c)| (*c).to_string()) };
    app.clients
        .iter()
        .find_map(|(client, secret, locales)| {
            let locale = locales.split(' ').find(|l| l.split_once('-').is_some_and(|(_, c)| c == country))?;
            Some(Way { app, client, secret, locale })
        })
        .ok_or_else(|| Error::Invalid(format!("{} has no application in this country", app.name)))
}

impl Way {
    fn redirect(&self) -> String {
        let country = self.locale.split_once('-').map_or("fr", |(_, c)| c).to_lowercase();
        format!("{}://oauth2redirect/{country}", self.app.scheme)
    }

    fn page(&self) -> String {
        let fields = [("client_id", self.client), ("response_type", "code"), ("redirect_uri", &self.redirect()), ("scope", "openid profile email"), ("locale", self.locale)];
        format!("{}/am/oauth2/authorize?{}", self.app.host, form(&fields))
    }

    /// Asks for the access: what to keep, nothing when it is refused.
    fn tokens(&self, fields: &[(&str, &str)]) -> Result<Option<Value>> {
        let basic = format!("Basic {}", STANDARD.encode(format!("{}:{}", self.client, self.secret)));
        let headers = [("Authorization", basic.as_str()), ("Content-Type", "application/x-www-form-urlencoded")];
        let a = STELLANTIS.send("POST", &format!("{}/am/oauth2/access_token?{}", self.app.host, form(fields)), &headers, Some(""))?;
        let v = a.json().unwrap_or(Value::Null);
        let Some(access) = text(&v, "access_token") else { return if a.status >= 400 { Ok(None) } else { Err(STELLANTIS.unexpected()) } };
        let ends = host::now() + number(&v["expires_in"]).filter(|s| *s > 0.0).unwrap_or(3600.0) as i64;
        let mut kept = json!({"access_token": access, "expires_at": ends, "signed": self.signed(), "code": null, "resume": null});
        // It changes each time.
        if let Some(refresh) = text(&v, "refresh_token") {
            kept["refresh_token"] = json!(refresh);
        }
        Ok(Some(kept))
    }

    /// Which application the access is for: another brand needs another.
    fn signed(&self) -> String {
        format!("{} {}", self.app.key, self.locale)
    }
}

pub fn login(account: &Value) -> Result<Value> {
    let refresh = text(account, "refresh_token").ok_or_else(|| STELLANTIS.lost())?;
    way(account)?.tokens(&[("grant_type", "refresh_token"), ("refresh_token", &refresh)])?.ok_or_else(|| STELLANTIS.lost())
}

/// The code of what was pasted: the code, the address, or the whole line of the browser's console.
fn pasted(typed: &str) -> Option<String> {
    let from = typed.find("code=").map_or(typed, |at| &typed[at..]);
    let end = |c: char| c.is_whitespace() || "'\"“”‘’<>".contains(c);
    code_of(from.trim_matches(end).split(end).next()?)
}

/// Trades the code for the access; without one, says where to get it.
pub fn link(account: &Value) -> Result<()> {
    let way = way(account)?;
    if let Some(code) = text(account, "code") {
        let code = pasted(&code).ok_or_else(|| Error::Invalid("Stellantis: there is no code in what was pasted in « Code »".into()))?;
        let kept = way.tokens(&[("redirect_uri", &way.redirect()), ("grant_type", "authorization_code"), ("code", &code)])?;
        return host::account_update(
            &kept.ok_or_else(|| Error::Invalid("Stellantis refuses the code: empty « Code » and connect again, a code serves once and for a few minutes".into()))?,
        );
    }
    if text(account, "refresh_token").is_some() && account["signed"].as_str() == Some(&way.signed()) {
        return Ok(());
    }
    host::account_update(&json!({"resume": true}))?;
    Err(Error::Invalid(format!(
        "Stellantis: on a computer, open {} , sign in, then copy in « Code » the address starting with mym that the browser could not open (F12 key, « Console » tab)",
        way.page()
    )))
}

/// What the calls of this account carry.
pub fn query(way: &Way) -> String {
    format!("client_id={}&locale={}", encode(way.client), encode(way.locale))
}
