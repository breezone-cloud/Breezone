//! The modules that come along with a kind of device (`added_with` of their manifest): the page of
//! the speakers once the home has one. Added once: removed by hand, one does not come back.

use crate::drivers::SourceDevice;
use crate::i18n::Lang;
use crate::{db, devices, AppState};
use std::time::Duration;

/// The setting that says a module was already added, by itself or by hand.
fn key(module: &str) -> String {
    format!("modules.added_with.{module}")
}

/// Whether the home has a device of `kind` of its own: neither one another server shares, nor a
/// browser that offers itself as a speaker.
fn has_own(all: &[SourceDevice], kind: &str) -> bool {
    all.iter()
        .filter(|d| d.driver != crate::node_devices::NODE_DRIVER && d.driver != crate::web_players::PLAYER_DRIVER)
        .any(|d| devices::type_of(&d.info.kind, &d.info.traits) == kind)
}

/// Adds the modules whose kind of device is now in the home, named in `lang`.
pub async fn add(state: &AppState, lang: Lang) -> sqlx::Result<()> {
    // One at a time: a module added by hand and the background would both add it.
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = ONE.lock().await;
    let mut waiting = vec![];
    for m in crate::modules::manifests() {
        let Some(kind) = &m.added_with else { continue };
        if db::get_setting(&state.db, &key(&m.id)).await?.is_none() {
            waiting.push((m, kind));
        }
    }
    if waiting.is_empty() {
        return Ok(());
    }
    let installed = db::list_modules(&state.db).await?;
    let sources = db::list_sources(&state.db).await?;
    let there = state.drivers.devices().await;
    let mut added = false;
    for (m, kind) in waiting {
        if !sources.iter().any(|s| s.driver == m.id) {
            let ready = installed.iter().any(|r| r.id == m.id && r.enabled && r.state == "installed");
            if !ready || !has_own(&there, kind) {
                continue;
            }
            let name = match lang {
                Lang::Fr => &m.name.fr,
                Lang::En => &m.name.en,
                Lang::Es => &m.name.es,
            };
            db::insert_source(&state.db, &m.id, name, "{}").await?;
            tracing::info!("module {} added: the home has a device of the kind {kind}", m.id);
            added = true;
        }
        db::set_setting(&state.db, &key(&m.id), "1").await?;
    }
    if added {
        state.drivers.reload().await?;
    }
    Ok(())
}

/// The devices that come without anybody adding a module by hand (an import, an update).
pub async fn run_loop(state: AppState) {
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        // Nobody asks: the language a module of an account is named in.
        if let Err(e) = add(&state, Lang::Fr).await {
            tracing::error!("modules that come along: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speaker_of_another_home_or_a_browser_is_not_one_of_this_home() {
        let speaker = |driver: &str| SourceDevice {
            source_id: 1,
            driver: driver.into(),
            info: crate::drivers::DeviceInfo { reference: "a".into(), kind: "speaker".into(), traits: vec!["media.player@1".into()], name: "Salon".into() },
            state: None,
            online: true,
        };
        assert!(!has_own(&[speaker(crate::node_devices::NODE_DRIVER), speaker(crate::web_players::PLAYER_DRIVER)], "speaker"));
        assert!(has_own(&[speaker("sonos")], "speaker"));
        assert!(!has_own(&[speaker("sonos")], "light"));
    }
}
