//! Shared test helpers: a recording sink, a device replica and the remote contract.

mod sink;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use wa_vault::fsx::{read_optional, remove_optional, write_atomic};

use self::sink::stamped;
pub(crate) use self::sink::{DAMAGED, GONE, Kept, Key, Starts, built, passphrases, record, text};
use crate::layout::HEADER;
use crate::lineage::{Dot, Lineage};
use crate::{
    ConflictSink as _, Expect, Remote, RemoteEntry, SyncError, SyncReport, SyncState, sync_once,
};

/// The vault path of test page `n`.
pub(crate) fn page(n: usize) -> String {
    format!("pages/{n:026}.wa")
}

/// One device: working copy, sync state file and sink.
#[derive(Debug)]
pub(crate) struct Replica {
    pub(crate) root: PathBuf,
    pub(crate) state_file: PathBuf,
    pub(crate) state: SyncState,
    pub(crate) kept: Kept,
    /// What this session wrote last, by path: the chains it may go on with.
    session: BTreeMap<String, Vec<u8>>,
}

impl Replica {
    /// A device that holds a vault.
    pub(crate) fn new(dir: &Path, name: &str) -> Self {
        let replica = Self::joining(dir, name);
        replica.write(HEADER, b"h");
        replica
    }

    /// A device without a vault.
    pub(crate) fn joining(dir: &Path, name: &str) -> Self {
        let state_file = dir.join(format!("{name}.state.json"));
        let state = SyncState::load(&state_file).unwrap();
        Self {
            root: dir.join(name),
            state_file,
            state,
            kept: Kept {
                versions: Vec::new(),
                starts: Starts::Empty,
                key: Key::Open,
                root: dir.join(name),
            },
            session: BTreeMap::new(),
        }
    }

    pub(crate) fn sync(&mut self, remote: &mut dyn Remote) -> Result<SyncReport, SyncError> {
        sync_once(&self.root, remote, &mut self.state, &mut self.kept)
    }

    /// Edits `path` as the app does: built on what is there, going on with a chain only
    /// if this session wrote exactly that.
    pub(crate) fn edit(&mut self, path: &str, text: &str) {
        let shown = self.read(path);
        let going_on = shown
            .as_ref()
            .filter(|it| self.session.get(path) == Some(*it));
        let own = going_on
            .and_then(|it| Lineage::of(&record(it)).next())
            .unwrap_or_else(|| Dot::fresh().unwrap());
        let version = stamped(text, shown.as_deref(), own);
        self.write(path, &version);
        self.session.insert(path.to_owned(), version);
    }

    /// Imports what was set aside, as the app does once the vault is open.
    pub(crate) fn import(&mut self) {
        if self.kept.key != Key::Open {
            return;
        }
        for (file, path, version) in self.kept.set_aside() {
            let here = self.read(&path).unwrap_or_default();
            let lineage = |bytes: &[u8]| Lineage::of(&record(bytes));
            let (held, found) = (lineage(&here), lineage(&version));
            let live = !here.is_empty() && !text(&here).starts_with(GONE);
            if text(&version).starts_with(GONE) {
                if live && !found.covers(&held) {
                    self.kept.keep(&path, &here, &version).unwrap();
                }
                if live {
                    self.edit(&path, &text(&version));
                }
            } else if here.is_empty() || !(held.covers(&found) || held.content() == found.content())
            {
                self.kept.keep(&path, &version, &here).unwrap();
            }
            remove_optional(&file).unwrap();
        }
    }

    /// The text of `path` in the working copy.
    pub(crate) fn text(&self, path: &str) -> Option<String> {
        self.read(path).as_deref().map(text)
    }

    /// Syncs until a round is quiet, which must be soon.
    pub(crate) fn settle(&mut self, remote: &mut dyn Remote) {
        for _ in 0..6 {
            if self.sync(remote).unwrap().is_empty() {
                return;
            }
        }
        panic!("the rounds never became quiet");
    }

    /// Loads the state again from disk and starts a new session, as after a restart.
    pub(crate) fn restart(&mut self) {
        self.session.clear();
        self.state = SyncState::load(&self.state_file).unwrap();
    }

    /// The saved base, as a backup would hold it.
    pub(crate) fn base(&self) -> Option<Vec<u8>> {
        read_optional(&self.state_file).unwrap()
    }

    /// Replaces the saved base and restarts on it.
    pub(crate) fn set_base(&mut self, base: Option<Vec<u8>>) {
        match base {
            Some(bytes) => write_atomic(&self.state_file, &bytes).unwrap(),
            None => remove_optional(&self.state_file).unwrap(),
        }
        self.restart();
    }

    pub(crate) fn write(&self, path: &str, bytes: &[u8]) {
        write_atomic(&self.root.join(path), bytes).unwrap();
    }

    pub(crate) fn read(&self, path: &str) -> Option<Vec<u8>> {
        read_optional(&self.root.join(path)).unwrap()
    }

    pub(crate) fn remove(&self, path: &str) {
        remove_optional(&self.root.join(path)).unwrap();
    }

    /// Every synced file of the working copy.
    pub(crate) fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let paths = crate::local::scan(&self.root).unwrap().hashes.into_keys();
        paths
            .map(|path| (path.clone(), self.read(&path).unwrap()))
            .collect()
    }
}

/// Checks the behaviour every [`Remote`] must show, starting from an empty remote.
pub(crate) fn contract(remote: &mut dyn Remote) {
    let path = page(12);
    let (first, second) = contract_writes(remote, &path);
    let header = remote.put("vault.json", b"{}", &Expect::Absent).unwrap();
    let listed = remote.list().unwrap();
    let entry = |file: &str, rev: &str, size| RemoteEntry {
        path: file.to_owned(),
        rev: rev.to_owned(),
        size,
        unreadable: false,
    };
    assert!(listed.contains(&entry(&path, &second, 3)), "page listed");
    assert!(
        listed.contains(&entry("vault.json", &header, 2)),
        "header listed"
    );
    assert_eq!(listed.len(), 2, "nothing else listed");
    let outdated = remote.delete(&path, &first);
    assert!(
        matches!(outdated, Err(SyncError::Conflict(_))),
        "stale delete conflicts"
    );
    remote.delete(&path, &second).unwrap();
    assert!(
        matches!(remote.get(&path), Err(SyncError::NotFound(_))),
        "deleted"
    );
    let twice = remote.delete(&path, &second);
    assert!(
        matches!(twice, Err(SyncError::NotFound(_))),
        "second delete not found"
    );
    let gone = remote.put(&path, b"three", &Expect::Rev(second));
    assert!(
        matches!(gone, Err(SyncError::Conflict(_))),
        "update of a missing file"
    );
}

/// Creates and updates `path`; returns both revisions.
fn contract_writes(remote: &mut dyn Remote, path: &str) -> (String, String) {
    assert!(remote.list().unwrap().is_empty(), "starts empty");
    assert!(
        matches!(remote.get(path), Err(SyncError::NotFound(_))),
        "missing file"
    );
    let first = remote.put(path, b"one", &Expect::Absent).unwrap();
    let again = remote.put(path, b"two", &Expect::Absent);
    assert!(
        matches!(again, Err(SyncError::Conflict(_))),
        "create never overwrites"
    );
    let stale = remote.put(path, b"two", &Expect::Rev("stale".to_owned()));
    assert!(
        matches!(stale, Err(SyncError::Conflict(_))),
        "stale revision conflicts"
    );
    assert_eq!(
        remote.get(path).unwrap(),
        (b"one".to_vec(), first.clone()),
        "content and rev"
    );
    let second = remote
        .put(path, b"two", &Expect::Rev(first.clone()))
        .unwrap();
    assert_ne!(first, second, "revision changes with the content");
    (first, second)
}
