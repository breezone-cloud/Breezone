//! The interface of the hub, and its pairing.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use breezone_module_sdk::{host, json, Error, Paired, PairedSource, Result, Value};
use sha2::{Digest, Sha256};

const TIMEOUT_MS: u32 = 10_000;
/// How long the button is waited for in one go: 20 times 2 s.
const TRIES: u32 = 20;

pub struct Hub {
    host: String,
    bearer: String,
}

impl Hub {
    pub fn new(host: &str, token: &str) -> Hub {
        Hub { host: format!("{}:8443", host.split(':').next().unwrap_or(host)), bearer: format!("Bearer {token}") }
    }

    pub fn call(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value> {
        let headers = [("Authorization", self.bearer.as_str()), ("Content-Type", "application/json")];
        let body = body.map(|b| b.to_string());
        let a = host::request_insecure(method, &format!("https://{}/v1{path}", self.host), &headers, body.as_deref().map(str::as_bytes), TIMEOUT_MS)?;
        match a.status {
            200..=299 => Ok(a.json().unwrap_or(Value::Null)),
            401 | 403 => Err(Error::Invalid("the DIRIGERA hub no longer knows Breezone: pair it again".into())),
            s => Err(Error::Unreachable(format!("DIRIGERA: HTTP {s}"))),
        }
    }

    pub fn events(&self) -> Result<u32> {
        host::subscribe_with(&format!("wss://{}/v1", self.host), &[("Authorization", &self.bearer)], false)
    }
}

/// Asks for an access, then waits for the button under the hub.
pub fn pair(address: &str, lang: Option<&str>) -> Result<Paired> {
    let mut random = [0u8; 48];
    getrandom::fill(&mut random).map_err(|e| Error::Unreachable(e.to_string()))?;
    let verifier = URL_SAFE_NO_PAD.encode(random);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let base = format!("https://{}:8443/v1/oauth", address.split(':').next().unwrap_or(address));
    let url = format!("{base}/authorize?audience=homesmart.local&response_type=code&code_challenge={challenge}&code_challenge_method=S256");
    let a = host::request_insecure("GET", &url, &[], None, TIMEOUT_MS)?;
    let code = a.json().ok().and_then(|v| v["code"].as_str().map(str::to_string)).filter(|c| c.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~')));
    let code = code.ok_or_else(|| Error::Invalid("no DIRIGERA hub answers at this address".into()))?;
    let form = format!("code={code}&name=Breezone&grant_type=authorization_code&code_verifier={verifier}");
    for _ in 0..TRIES {
        host::wait(2_000);
        // Refused until the button is pressed.
        let a = host::request_insecure("POST", &format!("{base}/token"), &[("Content-Type", "application/x-www-form-urlencoded")], Some(form.as_bytes()), TIMEOUT_MS)?;
        let Some(token) = a.json().ok().filter(|_| a.status == 200).and_then(|v| v["access_token"].as_str().map(str::to_string)) else { continue };
        let all = Hub::new(address, &token).call("GET", "/devices", None)?;
        let gateway = all.as_array().into_iter().flatten().find(|d| d["deviceType"] == "gateway").cloned().unwrap_or_default();
        let name = gateway["attributes"]["customName"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("IKEA DIRIGERA").to_string();
        return Ok(Paired::Done(PairedSource { config: json!({"host": address, "device_id": gateway["id"]}).to_string(), secret: token, name }));
    }
    Ok(Paired::Waiting(
        match lang {
            Some("en") => "Click « Add » again, then press the button under the DIRIGERA hub once, within 40 seconds.",
            Some("es") => "Haga clic de nuevo en «Añadir» y pulse una vez el botón situado bajo el hub DIRIGERA, en 40 segundos.",
            _ => "Cliquez à nouveau sur « Ajouter », puis appuyez une fois sur le bouton sous le hub DIRIGERA, dans les 40 secondes.",
        }
        .into(),
    ))
}
