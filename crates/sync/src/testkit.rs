//! Shared test helpers: a recording sink, a device replica and the remote contract.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use wa_vault::fsx::{read_optional, remove_optional, write_atomic};

use crate::{
    ConflictSink, Expect, Remote, RemoteEntry, SyncError, SyncReport, SyncState, sync_once,
};

/// The vault path of test page `n`.
pub(crate) fn page(n: usize) -> String {
    format!("pages/{n:026}.wa")
}

/// A sink that keeps every version it is handed.
#[derive(Debug, Default)]
pub(crate) struct Kept(pub(crate) Vec<(String, Vec<u8>)>);

impl ConflictSink for Kept {
    fn on_conflict(&mut self, path: &str, theirs: &[u8]) -> Result<(), SyncError> {
        self.0.push((path.to_owned(), theirs.to_vec()));
        Ok(())
    }
}

/// One device: working copy, sync state file and sink.
#[derive(Debug)]
pub(crate) struct Replica {
    pub(crate) root: PathBuf,
    pub(crate) state_file: PathBuf,
    pub(crate) state: SyncState,
    pub(crate) kept: Kept,
}

impl Replica {
    pub(crate) fn new(dir: &Path, name: &str) -> Self {
        let state_file = dir.join(format!("{name}.state.json"));
        let state = SyncState::load(&state_file).unwrap();
        Self {
            root: dir.join(name),
            state_file,
            state,
            kept: Kept::default(),
        }
    }

    pub(crate) fn sync(&mut self, remote: &mut dyn Remote) -> Result<SyncReport, SyncError> {
        sync_once(&self.root, remote, &mut self.state, &mut self.kept)
    }

    /// Loads the state again from disk, as after a restart.
    pub(crate) fn restart(&mut self) {
        self.state = SyncState::load(&self.state_file).unwrap();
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
        let paths = crate::local::scan(&self.root).unwrap().into_keys();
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
