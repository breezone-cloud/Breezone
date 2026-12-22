//! Who is home, told by the phones: the app of a phone chosen for it says whether it is home when
//! its network changes (it reaches this server at its local address), and the module that
//! `finds_phones` looks for it on the home network meanwhile. Its owner is home while one of their
//! phones is. They may still tell it by hand: it holds until their phones say something new.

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
    /// Empty: not known yet.
    pub address: String,
    /// Minutes.
    pub away_after: i64,
    /// `None`: not known yet.
    pub there: Option<bool>,
    /// When the app last said it.
    pub said_at: Option<i64>,
    /// It is told by the system when it leaves the home (iOS).
    pub zone: bool,
}

impl From<&PresencePhone> for PhonePresence {
    fn from(p: &PresencePhone) -> Self {
        let config: Value = p.config.as_deref().and_then(|c| serde_json::from_str(c).ok()).unwrap_or_default();
        Self { address: config["host"].as_str().unwrap_or_default().into(), away_after: p.away_after, there: p.there, said_at: p.said_at, zone: p.zone }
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

/// The module that looks for phones on the network, when installed.
fn finder() -> Option<&'static str> {
    crate::modules::manifests().find(|m| m.finds_phones && crate::modules::installed_dir(&m.id).is_some()).map(|m| m.id.as_str())
}

/// Makes a phone tell whether its owner is home, or changes where it is looked for. Without an
/// `address`, the one it had, else the one it was last seen at; none known, the app gives it when
/// it is home.
pub async fn turn_on(state: &AppState, session: &Session, username: &str, address: Option<&str>, away_after: Option<i64>) -> ApiResult<()> {
    let module = finder().ok_or_else(|| {
        ApiError::conflict(crate::text!(
            "le module « Présence par le réseau » n'est pas installé : un administrateur l'ajoute depuis la page Modules",
            "the “Presence by the network” module is not installed: an administrator adds it from the Modules page",
            "el módulo «Presencia por la red» no está instalado: un administrador lo añade desde la página Módulos"
        ))
        .with_detail("code", "module")
    })?;
    let current = db::presence_phone(&state.db, session.id).await?;
    let before = current.as_ref().map(PhonePresence::from);
    let known = before.as_ref().map(|b| b.address.clone()).filter(|a| !a.is_empty());
    let address = match address.map(str::trim).filter(|a| !a.is_empty()).map(str::to_string).or(known) {
        Some(a) => Some(a),
        None => db::session_address(&state.db, session.id).await?,
    };
    let away_after = away_after.or(before.map(|b| b.away_after)).unwrap_or(AWAY_AFTER);
    let source_id = current.and_then(|p| p.source_id);
    match address {
        Some(address) => look_for(state, module, session, username, source_id, &address, away_after).await?,
        None => db::save_presence_phone(&state.db, session.id, None, away_after).await?,
    }
    follow(state).await?;
    Ok(())
}

/// Has the network asked for a phone at `address`.
async fn look_for(state: &AppState, module: &str, session: &Session, username: &str, source_id: Option<i64>, address: &str, away_after: i64) -> ApiResult<()> {
    let name = session.device_name.trim_end_matches(" (Android)").trim_end_matches(" (iOS)");
    let name: String = format!("{name} – {username}").chars().take(60).collect();
    let config = json!({ "name": name, "host": address, "away_after": away_after });
    crate::modules::open_source(module, None, &config, None).await.map_err(ApiError::bad_request)?;
    let id = match source_id {
        Some(id) => {
            db::update_source(&state.db, id, &name, &config.to_string(), true).await?;
            id
        }
        None => db::insert_source(&state.db, module, &name, &config.to_string()).await?,
    };
    if let Err(e) = db::save_presence_phone(&state.db, session.id, Some(id), away_after).await {
        if source_id.is_none() {
            db::delete_source(&state.db, id).await?;
        }
        return Err(e.into());
    }
    state.drivers.reload().await?;
    state.drivers.poll(id).await;
    Ok(())
}

/// What the app of a phone says of it.
#[derive(Debug, Default, serde::Deserialize)]
pub struct Report {
    /// It reaches this server at its local address; `None`: it cannot tell.
    #[serde(default)]
    pub home: Option<bool>,
    /// Its own address on the Wi-Fi.
    #[serde(default)]
    pub address: Option<String>,
    /// The system wakes the app when it leaves the home: silence is not enough to be away.
    #[serde(default)]
    pub zone: bool,
}

/// Takes what a phone says (`false`: it does not tell whether its owner is home).
pub async fn report(state: &AppState, session: &Session, username: &str, report: &Report) -> ApiResult<bool> {
    let Some(phone) = db::presence_phone(&state.db, session.id).await? else { return Ok(false) };
    db::note_presence_said(&state.db, session.id, report.home, report.zone).await?;
    // Its address may have changed since: only one of the home counts.
    let address = report.address.as_deref().filter(|_| report.home == Some(true)).and_then(home_address).map(|ip| ip.to_string());
    if let (Some(address), Some(module)) = (address, finder()) {
        if PhonePresence::from(&phone).address != address {
            db::note_session_address(&state.db, session.id, &address).await?;
            if let Err(e) = look_for(state, module, session, username, phone.source_id, &address, phone.away_after).await {
                tracing::warn!("presence: cannot look for the phone of {username}: {e:?}");
            }
        }
    }
    follow(state).await?;
    Ok(true)
}

/// The owner of the phone stays as last told, until told otherwise.
pub async fn turn_off(state: &AppState, session_id: i64) -> sqlx::Result<()> {
    if let Some(p) = db::presence_phone(&state.db, session_id).await? {
        forget(state, &p).await?;
        if p.source_id.is_some() {
            state.drivers.reload().await?;
        }
    }
    Ok(())
}

async fn forget(state: &AppState, p: &PresencePhone) -> sqlx::Result<()> {
    if let Some(id) = p.source_id {
        db::delete_source(&state.db, id).await?;
    }
    db::delete_presence_phone(&state.db, p.session_id).await
}

/// Whether a phone is home. `live`: what the network answers now (`None`: it is not asked, or
/// cannot tell). The network answers late when a phone leaves, and not at all while one sleeps:
/// the app is believed first, then the network.
fn verdict(p: &PresencePhone, live: Option<bool>, now: i64) -> Option<bool> {
    let said_within = |minutes: i64| p.said_at.is_some_and(|at| now - at < minutes * 60);
    match (live, p.said) {
        // It left, the network has not noticed yet.
        (Some(true), Some(false)) if p.net != Some(false) && said_within(p.away_after + 2) => Some(false),
        (Some(true), _) => Some(true),
        (_, Some(false)) => Some(false),
        (_, Some(true)) if p.zone || said_within(p.away_after) => Some(true),
        (Some(false), _) => Some(false),
        (None, _) => p.there,
    }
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

/// `says`: whether the phone a source looks for is there (`None`: it cannot tell).
pub async fn follow_with(state: &AppState, says: impl Fn(i64) -> Option<bool>) -> sqlx::Result<()> {
    let (phones, gone): (Vec<_>, Vec<_>) = db::presence_phones(&state.db).await?.into_iter().partition(|p| p.user_id.is_some());
    for p in &gone {
        forget(state, p).await?;
    }
    if gone.iter().any(|p| p.source_id.is_some()) {
        state.drivers.reload().await?;
    }
    let mut people: BTreeMap<i64, Person> = BTreeMap::new();
    for p in phones {
        let live = p.source_id.and_then(&says);
        let there = verdict(&p, live, db::now());
        let net = live.or(p.net);
        if (there, net) != (p.there, p.net) {
            db::note_presence_phone(&state.db, p.session_id, there, net).await?;
        }
        if (p.net, live, p.said) == (Some(false), Some(true), Some(false)) {
            db::forget_presence_said(&state.db, p.session_id, p.said_at).await?;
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
    fn the_app_is_believed_before_the_network() {
        const NOW: i64 = 1_800_000_000;
        let phone = |said: Option<(bool, i64)>, net, zone| PresencePhone {
            session_id: 1,
            source_id: Some(1),
            away_after: 10,
            there: Some(true),
            net,
            said: said.map(|s| s.0),
            said_at: said.map(|s| NOW - s.1 * 60),
            zone,
            config: None,
            user_id: Some(1),
            username: None,
        };
        for (what, said, net, zone, live, expected) in [
            ("left, still answering for the network", Some((false, 1)), Some(true), false, Some(true), Some(false)),
            ("said away by mistake: it still answers", Some((false, 13)), Some(true), false, Some(true), Some(true)),
            ("back on the network after it left", Some((false, 5)), Some(false), false, Some(true), Some(true)),
            ("away, the network silent or unable to tell", Some((false, 600)), Some(false), false, None, Some(false)),
            ("just home, not answering yet", Some((true, 1)), Some(false), false, Some(false), Some(true)),
            ("silent for long", Some((true, 30)), Some(true), false, Some(false), Some(false)),
            ("an iPhone asleep, which tells when it leaves", Some((true, 600)), Some(true), true, Some(false), Some(true)),
            ("a network that cannot tell", Some((true, 600)), Some(true), false, None, Some(true)),
            ("an older app says nothing", None, Some(true), false, Some(false), Some(false)),
        ] {
            assert_eq!(verdict(&phone(said, net, zone), live, NOW), expected, "{what}");
        }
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
