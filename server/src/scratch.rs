//! Where the tests write: one folder per process, removed when the process ends. A test that
//! removes its own folder at its next start never finds it again, as the process has another number.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// The folder of this process, in place of `std::env::temp_dir()`.
pub fn dir() -> PathBuf {
    FOLDER
        .get_or_init(|| {
            let all = std::env::temp_dir().join("breezone-tests");
            sweep(&all);
            let own = all.join(std::process::id().to_string());
            std::fs::create_dir_all(&own).expect("the folder of the tests");
            #[cfg(unix)]
            // SAFETY: `clean` is a plain function without arguments, there until the process ends.
            unsafe {
                libc::atexit(clean);
            }
            own
        })
        .clone()
}

/// Runs whether the tests passed or failed, but not when they are killed: see `sweep`.
#[cfg(unix)]
extern "C" fn clean() {
    if let Some(own) = FOLDER.get() {
        let _ = std::fs::remove_dir_all(own);
    }
}

/// Removes what killed processes left, and what an older process of the same number did.
fn sweep(all: &Path) {
    for entry in std::fs::read_dir(all).into_iter().flatten().flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        if pid == std::process::id() || !runs(pid) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(unix)]
fn runs(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else { return false };
    // SAFETY: signal 0 sends nothing, it only tells whether the process is there.
    let there = unsafe { libc::kill(pid, 0) } == 0;
    there || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Unknown: kept.
#[cfg(not(unix))]
fn runs(_pid: u32) -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_folders_of_ended_processes_are_swept() {
        let mut ended = std::process::Command::new("true").spawn().unwrap();
        let gone = ended.id().to_string();
        ended.wait().unwrap();
        let all = dir().join("sweep");
        let alive = std::os::unix::process::parent_id().to_string();
        for name in [gone.as_str(), alive.as_str(), "other"] {
            std::fs::create_dir_all(all.join(name).join("data")).unwrap();
        }
        sweep(&all);
        assert!(!all.join(&gone).exists());
        assert!(all.join(&alive).exists() && all.join("other").exists());
    }
}
