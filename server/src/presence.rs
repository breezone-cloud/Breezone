//! Who is home, told by the phones: a phone chosen for it is looked for on the home network by the
//! module that `finds_phones`, and its owner is home while one of their phones is there. They may
//! still tell it by hand: it holds until their phones say something new.

use crate::db::{self, PresencePhone, Session};
use crate::error::{ApiError, ApiResult};
use crate::AppState;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

/// Minutes of silence before a phone is away: one asleep misses more questions than a computer.
const AWAY_AFTER: i64 = 10;

#[derive(Debug, Serialize)]
pub struct PhonePresence {
    pub address: String,
    /// Minutes.
    pub away_after: i64,
    /// `None`: not known yet.
    pub there: Option<bool>,
}

impl From<&PresencePhone> for PhonePresence {
    fn from(p: &PresencePhone) -> Self {
        let config: Value = serde_json::from_str(&p.config).unwrap_or_default();
        Self { address: config["host"].as_str().unwrap_or_default().into(), away_after: config["away_after"].as_i64().unwrap_or(AWAY_AFTER), there: p.there }
    }
}

/// The address of a phone on the home network, from the one its request came from. A router or a
/// container gateway (`.1`, `.254`) that forwards the request is not the phone.
pub fn home_address(client: &str) -> Option<Ipv4Addr> {
    let IpAddr::V4(ip) = client.parse::<IpAddr>().ok()?.to_canonical() else { return None };
    (ip.is_private() && !matches!(ip.octets()[3], 1 | 254)).then_some(ip)
}

/// Records whether a user is home, told by hand or by their phones.
pub async fn tell(state: &AppState, user_id: i64, username: &str, home: bool) -> sqlx::Result<()> {
    if db::set_presence(&state.db, user_id, home).await? {
        let message = if home {
            crate::text!("{0} : à la maison", "{0}: at home", "{0}: en casa", username)
        } else {
            crate::text!("{0} : parti de la maison", "{0}: away from home", "{0}: fuera de casa", username)
        };
        state.hub.log("presence", "info", None, Some(username), message, None).await;
        state.hub.routines_changed();
    }
    Ok(())
}

/// Makes a phone tell whether its owner is home, or changes where it is looked for. Without an
/// `address`, the one it had, else the one it was last seen at.
pub async fn turn_on(state: &AppState, session: &Session, username: &str, address: Option<&str>, away_after: Option<i64>) -> ApiResult<()> {
    let module = crate::modules::manifests().find(|m| m.finds_phones && crate::modules::installed_dir(&m.id).is_some()).map(|m| m.id.as_str());
    let module = module.ok_or_else(|| {
        ApiError::conflict(crate::text!(
            "le module « Présence par le réseau » n'est pas installé : un administrateur l'ajoute depuis la page Modules",
            "the “Presence by the network” module is not installed: an administrator adds it from the Modules page",
            "el módulo «Presencia por la red» no está instalado: un administrador lo añade desde la página Módulos"
        ))
        .with_detail("code", "module")
    })?;
    let current = db::presence_phone(&state.db, session.id).await?;
    let before = current.as_ref().map(PhonePresence::from);
    let address = match address.map(str::trim).filter(|a| !a.is_empty()) {
        Some(a) => Some(a.to_string()),
        None => match &before {
            Some(b) => Some(b.address.clone()),
            None => db::session_address(&state.db, session.id).await?,
        },
    };
    let address = address.ok_or_else(|| {
        ApiError::conflict(crate::text!(
            "l'adresse de ce téléphone n'est pas connue : ouvrez l'application depuis le Wi-Fi de la maison, ou un administrateur l'indique dans Réglages › Utilisateurs",
            "the address of this phone is not known: open the app from the home Wi-Fi, or an administrator gives it in Settings › Users",
            "no se conoce la dirección de este teléfono: abra la aplicación desde el Wi-Fi de casa, o un administrador la indica en Ajustes › Usuarios"
        ))
        .with_detail("code", "address")
    })?;
    let away_after = away_after.or(before.map(|b| b.away_after)).unwrap_or(AWAY_AFTER);
    let name = session.device_name.trim_end_matches(" (Android)").trim_end_matches(" (iOS)");
    let name: String = format!("{name} – {username}").chars().take(60).collect();
    let config = json!({ "name": name, "host": address, "away_after": away_after });
    crate::modules::open_source(module, None, &config, None).await.map_err(ApiError::bad_request)?;
    let source_id = match current {
        Some(p) => {
            db::update_source(&state.db, p.source_id, &name, &config.to_string(), true).await?;
            p.source_id
        }
        None => {
            let id = db::insert_source(&state.db, module, &name, &config.to_string()).await?;
            if let Err(e) = db::insert_presence_phone(&state.db, session.id, id).await {
                db::delete_source(&state.db, id).await?;
                return Err(e.into());
            }
            id
        }
    };
    state.drivers.reload().await?;
    state.drivers.poll(source_id).await;
    follow(state).await?;
    Ok(())
}

/// The owner of the phone stays as last told, until told otherwise.
pub async fn turn_off(state: &AppState, session_id: i64) -> sqlx::Result<()> {
    if let Some(p) = db::presence_phone(&state.db, session_id).await? {
        db::delete_source(&state.db, p.source_id).await?;
        state.drivers.reload().await?;
    }
    Ok(())
}

/// Whether someone is home, from what each of their phones says.
fn home(phones: impl Iterator<Item = Option<bool>>) -> Option<bool> {
    phones.flatten().reduce(|a, b| a || b)
}

/// Someone and what each of their phones said, then says.
type Person = (String, Vec<(Option<bool>, Option<bool>)>);

/// Brings what the phones say to their owners, and removes the sources of those signed out.
pub async fn follow(state: &AppState) -> sqlx::Result<()> {
    let devices = state.drivers.devices().await;
    // A source in error says nothing.
    follow_with(state, |source_id| devices.iter().filter(|d| d.source_id == source_id && d.online).find_map(|d| d.state.as_ref()?.get("presence")?.as_bool())).await
}

/// `says`: whether the phone a source looks for is there; what it last said holds when it is `None`.
pub async fn follow_with(state: &AppState, says: impl Fn(i64) -> Option<bool>) -> sqlx::Result<()> {
    let (phones, gone): (Vec<_>, Vec<_>) = db::presence_phones(&state.db).await?.into_iter().partition(|p| p.user_id.is_some());
    for p in &gone {
        db::delete_source(&state.db, p.source_id).await?;
    }
    if !gone.is_empty() {
        state.drivers.reload().await?;
    }
    let mut people: BTreeMap<i64, Person> = BTreeMap::new();
    for p in phones {
        let there = says(p.source_id).or(p.there);
        if there != p.there {
            db::note_presence_phone(&state.db, p.session_id, there).await?;
        }
        people.entry(p.user_id.unwrap_or_default()).or_insert_with(|| (p.username.unwrap_or_default(), vec![])).1.push((p.there, there));
    }
    for (user_id, (username, phones)) in people {
        let now = home(phones.iter().map(|p| p.1));
        if let Some(now) = now.filter(|n| home(phones.iter().map(|p| p.0)) != Some(*n)) {
            tell(state, user_id, &username, now).await?;
        }
    }
    Ok(())
}

pub async fn run_loop(state: AppState) {
    loop {
        tokio::time::sleep(Duration::from_secs(5)).await;
        if let Err(e) = follow(&state).await {
            tracing::error!("presence of the phones: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn someone_is_home_with_any_of_their_phones() {
        assert_eq!(home([Some(false), Some(true)].into_iter()), Some(true));
        assert_eq!(home([Some(false), None].into_iter()), Some(false));
        assert_eq!(home([None].into_iter()), None);
    }

    #[test]
    fn only_an_address_of_the_home_is_a_phone() {
        for (client, known) in
            [("192.168.1.42", true), ("::ffff:10.0.0.7", true), ("172.17.0.1", false), ("192.168.1.254", false), ("8.8.8.8", false), ("127.0.0.1", false), ("unknown", false)]
        {
            assert_eq!(home_address(client).is_some(), known, "{client}");
        }
    }
}
