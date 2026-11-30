//! The sync base: what both sides held after the last completed step, per path.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use wa_vault::fsx::{read_optional, write_atomic};

use crate::error::SyncError;

const VERSION: u32 = 1;

/// Content hash and remote revision of a path when both sides last agreed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Base {
    pub(crate) hash: String,
    pub(crate) rev: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Saved {
    version: u32,
    base: BTreeMap<String, Base>,
    #[serde(default)]
    handed: BTreeMap<String, String>,
}

/// One device's sync base for one remote, saved as JSON after every completed step.
///
/// It holds paths, hashes and revisions only. Keep one state file per remote.
#[derive(Debug)]
pub struct SyncState {
    file: PathBuf,
    saved: Saved,
}

impl SyncState {
    /// Opens the state saved in `file`, or an empty state if the file does not exist yet.
    ///
    /// # Errors
    /// [`SyncError::Io`] when the file cannot be read, [`SyncError::State`] when it is damaged.
    pub fn load(file: impl Into<PathBuf>) -> Result<Self, SyncError> {
        let file = file.into();
        let saved = match read_optional(&file).map_err(|err| SyncError::io(&file, err))? {
            None => Saved {
                version: VERSION,
                base: BTreeMap::new(),
                handed: BTreeMap::new(),
            },
            Some(bytes) => serde_json::from_slice::<Saved>(&bytes)
                .ok()
                .filter(|loaded| loaded.version == VERSION)
                .ok_or_else(|| SyncError::State(file.clone()))?,
        };
        Ok(Self { file, saved })
    }

    /// The recorded base of `path`.
    pub(crate) fn base(&self, path: &str) -> Option<&Base> {
        self.saved.base.get(path)
    }

    /// Every path with a recorded base.
    pub(crate) fn paths(&self) -> impl Iterator<Item = &str> {
        self.saved.base.keys().map(String::as_str)
    }

    /// The remote revision of `path` already handed to the conflict sink, if any.
    pub(crate) fn handed(&self, path: &str) -> Option<&str> {
        self.saved.handed.get(path).map(String::as_str)
    }

    /// Records that both sides now hold `base` for `path`, and saves.
    pub(crate) fn set_base(&mut self, path: &str, base: Base) -> Result<(), SyncError> {
        self.saved.handed.remove(path);
        self.saved.base.insert(path.to_owned(), base);
        self.save()
    }

    /// Records that `path` is gone on both sides, and saves.
    pub(crate) fn clear_base(&mut self, path: &str) -> Result<(), SyncError> {
        self.saved.handed.remove(path);
        self.saved.base.remove(path);
        self.save()
    }

    /// Records that the remote version `rev` of `path` reached the sink, and saves.
    pub(crate) fn set_handed(&mut self, path: &str, rev: &str) -> Result<(), SyncError> {
        self.saved.handed.insert(path.to_owned(), rev.to_owned());
        self.save()
    }

    /// Forgets a handed-over version once its remote file is gone, and saves.
    pub(crate) fn clear_handed(&mut self, path: &str) -> Result<(), SyncError> {
        self.saved.handed.remove(path);
        self.save()
    }

    fn save(&self) -> Result<(), SyncError> {
        let bytes =
            serde_json::to_vec(&self.saved).map_err(|_err| SyncError::State(self.file.clone()))?;
        write_atomic(&self.file, &bytes).map_err(|err| SyncError::io(&self.file, err))
    }
}

#[cfg(test)]
mod tests {
    use super::{Base, SyncState};
    use crate::SyncError;
    use wa_vault::fsx::write_atomic;

    #[test]
    fn saves_every_change_and_loads_it_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("state.json");
        let mut state = SyncState::load(&file).unwrap();
        assert_eq!(state.paths().count(), 0, "a missing file is an empty state");
        let base = Base {
            hash: "h".to_owned(),
            rev: "r".to_owned(),
        };
        state.set_handed("vault.json", "r0").unwrap();
        state.set_base("vault.json", base.clone()).unwrap();
        state.set_handed("pages/x", "r1").unwrap();
        let loaded = SyncState::load(&file).unwrap();
        assert_eq!(loaded.base("vault.json"), Some(&base), "base persisted");
        assert_eq!(
            loaded.handed("vault.json"),
            None,
            "a new base clears the hand-over"
        );
        assert_eq!(loaded.handed("pages/x"), Some("r1"), "hand-over persisted");
        state.clear_base("vault.json").unwrap();
        state.clear_handed("pages/x").unwrap();
        let cleared = SyncState::load(&file).unwrap();
        assert_eq!(cleared.paths().count(), 0, "base cleared");
        assert_eq!(cleared.handed("pages/x"), None, "hand-over cleared");
    }

    #[test]
    fn refuses_damaged_or_unknown_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("state.json");
        for bytes in [&b"{not json"[..], br#"{"version":9,"base":{}}"#] {
            write_atomic(&file, bytes).unwrap();
            let err = SyncState::load(&file).unwrap_err();
            assert!(
                matches!(err, SyncError::State(_)),
                "damaged state is reported"
            );
        }
    }
}
