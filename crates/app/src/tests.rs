//! Session tests without a Tauri runtime: managers on temporary folders, synthetic vaults only.

mod calendar;
mod canary;
mod copies;
mod devices;
mod devices_safety;
mod editor;
mod editor_random;
mod export;
mod fence;
mod forget;
mod forget_locked;
mod golden;
mod header;
#[cfg(unix)]
mod header_writes;
mod import;
pub(crate) mod join;
mod join_interrupted;
mod kept;
mod lineage;
mod lineage_bad;
mod lock;
mod login;
mod marks;
mod missing;
mod moved;
mod newer;
mod own_key;
mod prefix;
mod purge;
mod purge_snapshots;
mod rekey;
mod relations;
mod remote;
mod rescue;
mod review4;
mod review4_place;
mod screen;
mod second;
mod session;
mod sync;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tempfile::TempDir;
use wa_api::{ApiError, Call, CreateVault, Request, SessionState};

use crate::fence::Fence;
use crate::paths::Paths;
use crate::session::{Event, Notify, SessionManager};

/// The passphrase of every test vault.
pub(crate) const PASSPHRASE: &str = "correct horse battery staple";

/// One test device: its data folder, its manager and the events it sent.
pub(crate) struct Device {
    pub(crate) dir: TempDir,
    pub(crate) manager: SessionManager,
    pub(crate) events: Arc<Mutex<Vec<Event>>>,
}

impl Device {
    /// A fresh device behind `fence`.
    pub(crate) fn new(fence: Fence) -> Self {
        Self::on(tempfile::tempdir().unwrap(), fence)
    }

    /// A device on an existing data folder.
    pub(crate) fn on(dir: TempDir, fence: Fence) -> Self {
        let events = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&events);
        let notify: Notify = Box::new(move |event| seen.lock().unwrap().push(event));
        let paths = Paths::new(dir.path().to_path_buf());
        let manager = SessionManager::start(paths, fence, notify).unwrap();
        Self {
            dir,
            manager,
            events,
        }
    }

    /// A development device with a new demo vault, and its recovery words.
    pub(crate) fn created() -> (Self, Vec<String>) {
        let device = Self::new(Fence::Dev);
        let created = device
            .ask(&CreateVault {
                passphrase: PASSPHRASE.to_owned(),
            })
            .unwrap();
        (device, created.recovery_phrase)
    }

    /// Sends a typed call through `handle`, as the UI does.
    pub(crate) fn ask<C: Call>(&self, call: &C) -> Result<C::Reply, ApiError> {
        let reply = self.manager.handle(Request::new(call)?)?;
        serde_json::from_value(reply).map_err(|err| ApiError::Invalid(err.to_string()))
    }

    /// The app started again on the same folder.
    pub(crate) fn restart(self, fence: Fence) -> Self {
        Self::on(self.dir, fence)
    }

    /// The encrypted working copy.
    pub(crate) fn vault_dir(&self) -> PathBuf {
        self.manager.paths.vault()
    }

    /// The session state, read without counting as activity.
    pub(crate) fn state(&self) -> SessionState {
        self.manager.lock().session.state()
    }
}

/// Every file under `dir` with its bytes.
pub(crate) fn files_under(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let bytes = fs::read(&path).unwrap();
                found.push((path, bytes));
            }
        }
    }
    found
}

/// `path` below `dir` as a vault path: names joined by `/` on every system.
pub(crate) fn slashed(path: &Path, dir: &Path) -> String {
    let inside = path.strip_prefix(dir).unwrap();
    let names: Vec<&str> = inside.iter().map(|name| name.to_str().unwrap()).collect();
    names.join("/")
}

/// Whether `needle` occurs in `haystack`.
pub(crate) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}
