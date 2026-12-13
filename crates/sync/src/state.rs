//! The sync base: what both sides held after the last completed step, per path.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wa_vault::fsx::{read_optional, write_atomic};

use crate::error::SyncError;
use crate::local;

const VERSION: u32 = 1;

/// Content hash and remote revision of a path when both sides last agreed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Base {
    pub(crate) hash: String,
    pub(crate) rev: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    version: u32,
    base: BTreeMap<String, Base>,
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
            },
            Some(bytes) => serde_json::from_slice::<Saved>(&bytes)
                .ok()
                .filter(|loaded| loaded.version == VERSION)
                .ok_or_else(|| SyncError::state(&file))?,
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

    /// How many synced files of the working copy at `root` this base does not hold: new or
    /// changed since the last sync, or unreadable. Zero means nothing waits to be sent.
    ///
    /// # Errors
    /// [`SyncError::Io`] when the working copy cannot be listed or `vault.json` read.
    pub fn unsent(&self, root: &Path) -> Result<usize, SyncError> {
        let scan = local::scan(root)?;
        let changed = scan.hashes.iter().filter(|(path, hash)| {
            self.base(path)
                .is_none_or(|base| base.hash.as_str() != hash.as_str())
        });
        Ok(changed.count() + scan.failed.len())
    }

    /// The synced files of the working copy at `root` this base does not hold, sorted:
    /// what a device wrote and never sent.
    ///
    /// # Errors
    /// [`SyncError::Io`] when the working copy cannot be listed.
    pub fn unsent_paths(&self, root: &Path) -> Result<Vec<String>, SyncError> {
        let scan = local::scan(root)?;
        let changed = scan.hashes.iter().filter(|(path, hash)| {
            self.base(path)
                .is_none_or(|base| base.hash.as_str() != hash.as_str())
        });
        let mut paths: Vec<String> = changed.map(|(path, _)| path.clone()).collect();
        paths.sort();
        Ok(paths)
    }

    /// Records that both sides now hold `base` for `path`, and saves.
    pub(crate) fn set_base(&mut self, path: &str, base: Base) -> Result<(), SyncError> {
        self.saved.base.insert(path.to_owned(), base);
        self.save()
    }

    /// Records that `path` is gone on both sides, and saves.
    pub(crate) fn clear_base(&mut self, path: &str) -> Result<(), SyncError> {
        if self.saved.base.remove(path).is_none() {
            return Ok(());
        }
        self.save()
    }

    fn save(&self) -> Result<(), SyncError> {
        let bytes = serde_json::to_vec(&self.saved).map_err(|_err| SyncError::state(&self.file))?;
        write_atomic(&self.file, &bytes).map_err(|err| SyncError::io(&self.file, err))
    }
}

#[cfg(test)]
mod tests {
    use super::{Base, SyncState};
    use crate::SyncError;
    use crate::encode::content_hash;
    use wa_vault::fsx::write_atomic;

    #[test]
    fn unsent_counts_files_the_base_does_not_hold() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("vault");
        let page = "pages/0123456789abcdefghjkmnpqrs.wa";
        write_atomic(&root.join("vault.json"), b"header").unwrap();
        write_atomic(&root.join(page), b"one").unwrap();
        write_atomic(&root.join("notes.txt"), b"not synced").unwrap();
        let mut state = SyncState::load(dir.path().join("state.json")).unwrap();
        assert_eq!(state.unsent(&root).unwrap(), 2, "never synced");
        for (path, bytes) in [("vault.json", &b"header"[..]), (page, b"one")] {
            let base = Base {
                hash: content_hash(bytes),
                rev: "r".to_owned(),
            };
            state.set_base(path, base).unwrap();
        }
        assert_eq!(state.unsent(&root).unwrap(), 0, "all synced");
        write_atomic(&root.join(page), b"two").unwrap();
        assert_eq!(state.unsent(&root).unwrap(), 1, "changed since");
    }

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
        state.set_base("vault.json", base.clone()).unwrap();
        let loaded = SyncState::load(&file).unwrap();
        assert_eq!(loaded.base("vault.json"), Some(&base), "base persisted");
        state.clear_base("vault.json").unwrap();
        let cleared = SyncState::load(&file).unwrap();
        assert_eq!(cleared.paths().count(), 0, "base cleared");
    }

    #[test]
    fn refuses_damaged_or_unknown_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("state.json");
        for bytes in [
            &b"{not json"[..],
            br#"{"version":9,"base":{}}"#,
            br#"{"version":1,"base":{},"later":1}"#,
        ] {
            write_atomic(&file, bytes).unwrap();
            let err = SyncState::load(&file).unwrap_err();
            assert!(
                matches!(err, SyncError::State(_)),
                "damaged state is reported"
            );
        }
    }
}
