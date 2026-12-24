//! Requests to the server of a calendar: its redirections followed (the host of Breezone follows
//! none), its refusals told.

use breezone_module_sdk::{host, Error, Result};

/// Who asks (HTTP Basic).
pub struct Auth(String);

impl Auth {
    pub fn new(username: &str, password: &str) -> Self {
        use base64::{engine::general_purpose::STANDARD, Engine};
        Self(format!("Basic {}", STANDARD.encode(format!("{username}:{password}"))))
    }
}

pub struct Page {
    /// Where it was found in the end.
    pub url: String,
    pub etag: Option<String>,
    pub body: String,
    /// Not changed since the `If-None-Match` given.
    pub same: bool,
}

/// The server of an address: what is between "://" and the path.
pub fn server(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

pub fn send(method: &str, url: &str, headers: &[(&str, &str)], body: Option<&[u8]>, auth: Option<&Auth>) -> Result<Page> {
    let mut url = url.to_string();
    for _ in 0..5 {
        let mut all = headers.to_vec();
        if let Some(a) = auth {
            all.push(("Authorization", &a.0));
        }
        let a = host::request(method, &url, &all, body, 30_000).map_err(|e| match e {
            Error::Unreachable(m) if m.contains("too large") => Error::Invalid("agenda : plus de 4 Mo, trop gros pour être lu".into()),
            e => e,
        })?;
        let header = |name: &str| a.headers.iter().find(|h| h.name.eq_ignore_ascii_case(name)).map(|h| h.value.clone());
        match a.status {
            200..=299 | 304 => return Ok(Page { url, etag: header("etag"), same: a.status == 304, body: String::from_utf8_lossy(&a.body).into_owned() }),
            301 | 302 | 303 | 307 | 308 => {
                let to = crate::dav::join(&url, &header("location").unwrap_or_default());
                // The password goes over HTTPS as long as it was asked so.
                if url.starts_with("https://") && !to.starts_with("https://") {
                    return Err(Error::Invalid("agenda : le serveur renvoie vers une adresse non chiffrée".into()));
                }
                // Another server of the Internet: Breezone lets the module reach only the one typed.
                if server(&to) != server(&url) && !server(&to).ends_with(".icloud.com") {
                    return Err(Error::Invalid(format!("agenda : cette adresse renvoie vers {} ; donnez l'adresse complète qui s'y trouve", server(&to))));
                }
                url = to;
            }
            401 | 403 => return Err(Error::Invalid("agenda : accès refusé (adresse secrète renouvelée, identifiant ou mot de passe pour application)".into())),
            404 | 405 | 410 => return Err(Error::Unsupported("agenda : rien à cette adresse".into())),
            s => return Err(Error::Unreachable(format!("agenda : le serveur répond {s}"))),
        }
    }
    Err(Error::Unreachable("agenda : trop de redirections".into()))
}
