//! Moving a home from another box to Breezone. A backup of the box is read as it is sent, never
//! kept on disk, but for a database, put aside while it is read (see `sqlite`); what is read stays in memory, in a session of the admin, for half an hour at most.
//! Reading writes nothing in Breezone: the report says what an import would take and how. The import
//! itself (`api::moving`) takes the session: its secrets are wiped when it ends.

pub mod access;
pub mod domoticz;
pub mod gladys;
pub mod ha_rules;
pub mod homeassistant;
pub mod jeedom;
pub mod mapping;
pub mod model;
pub mod openhab;
pub mod place;
pub mod report;
pub mod rules;
pub mod securetar;
pub mod sqldump;
pub mod sqlite;
pub mod table;
pub mod terms;
pub mod zip;

use std::collections::HashMap;
use std::io::{self, Read};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use axum::body::Bytes;

use model::{Home, Source};

/// How long a backup read stays in memory.
pub const TTL: Duration = Duration::from_secs(30 * 60);
/// The largest backup sent (the history of a box can be large).
pub const MAX_BACKUP: u64 = 64 * 1024 * 1024 * 1024;

/// Why a backup could not be read.
#[derive(Debug)]
pub enum ReadError {
    /// Not a backup of this box at all.
    NotABackup,
    /// A backup without its configuration (the add-ons only, another database).
    NoConfiguration,
    KeyNeeded,
    WrongKey,
    /// Encrypted the oldest way, which Home Assistant itself no longer reads.
    TooOld,
    /// A file over its ceiling.
    TooBig(String),
    /// Cut short, or not what it says.
    Broken(String),
}

fn broken(e: impl std::fmt::Display) -> ReadError {
    ReadError::Broken(e.to_string())
}

/// The name of an entry of an archive, without `./`.
fn clean(path: &[u8]) -> String {
    let mut name = String::from_utf8_lossy(path).into_owned();
    while let Some(rest) = name.strip_prefix("./") {
        name = rest.to_string();
    }
    name
}

/// Reads the home out of a backup of `source`. Blocking. `aside`: where a database is put while it
/// is read.
pub fn read<R: Read>(source: Source, input: R, key: Option<&str>, aside: &std::path::Path) -> Result<Home, ReadError> {
    match source {
        Source::HomeAssistant => homeassistant::read(input, key),
        Source::Gladys => gladys::read(input, aside),
        Source::Jeedom => jeedom::read(input),
        Source::Domoticz => domoticz::read(input, aside),
        Source::OpenHab => openhab::read(input),
    }
}

pub struct Session {
    pub user: i64,
    pub source: Source,
    pub home: Home,
    pub at: Instant,
}

static SESSIONS: LazyLock<Mutex<HashMap<String, Session>>> = LazyLock::new(Default::default);

fn sessions() -> std::sync::MutexGuard<'static, HashMap<String, Session>> {
    SESSIONS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Keeps what was read for `user`, in place of what they read before. Gives its id.
pub fn keep(user: i64, source: Source, home: Home) -> String {
    let mut id = [0u8; 16];
    rand::fill(&mut id[..]);
    let id = hex::encode(id);
    let mut all = sessions();
    all.retain(|_, s| s.user != user && s.at.elapsed() < TTL);
    all.insert(id.clone(), Session { user, source, home, at: Instant::now() });
    id
}

/// Runs `f` on the session `id` of `user`, if it is still there.
pub fn with<T>(user: i64, id: &str, f: impl FnOnce(&Session) -> T) -> Option<T> {
    let mut all = sessions();
    all.retain(|_, s| s.at.elapsed() < TTL);
    all.get(id).filter(|s| s.user == user).map(f)
}

/// Forgets the session `id` of `user` (its secrets are wiped). False when there was none.
pub fn forget(user: i64, id: &str) -> bool {
    let mut all = sessions();
    if all.get(id).is_some_and(|s| s.user == user) {
        all.remove(id);
        true
    } else {
        false
    }
}

/// Takes the session `id` of `user` out: what holds it wipes its secrets when done.
pub fn take(user: i64, id: &str) -> Option<Session> {
    let mut all = sessions();
    all.retain(|_, s| s.at.elapsed() < TTL);
    if all.get(id).is_some_and(|s| s.user == user) {
        all.remove(id)
    } else {
        None
    }
}

/// The body of a request, as a blocking reader for a thread of `spawn_blocking`.
pub struct ChannelReader {
    rx: tokio::sync::mpsc::Receiver<io::Result<Bytes>>,
    chunk: Bytes,
}

impl ChannelReader {
    pub fn new(rx: tokio::sync::mpsc::Receiver<io::Result<Bytes>>) -> Self {
        ChannelReader { rx, chunk: Bytes::new() }
    }
}

impl Read for ChannelReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.chunk.is_empty() {
            match self.rx.blocking_recv() {
                Some(Ok(chunk)) => self.chunk = chunk,
                Some(Err(e)) => return Err(e),
                None => return Ok(0),
            }
        }
        let n = buf.len().min(self.chunk.len());
        buf[..n].copy_from_slice(&self.chunk.split_to(n));
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_belongs_to_its_admin_only() {
        let id = keep(9001, Source::HomeAssistant, Home::default());
        assert_eq!(with(9002, &id, |_| ()), None);
        assert!(!forget(9002, &id));
        assert_eq!(with(9001, &id, |s| s.user), Some(9001));
        // A new reading replaces the previous one.
        let again = keep(9001, Source::HomeAssistant, Home::default());
        assert_eq!(with(9001, &id, |_| ()), None);
        assert!(forget(9001, &again));
        assert_eq!(with(9001, &again, |_| ()), None);
    }
}
