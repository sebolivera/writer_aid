//! Files that cannot be read, on either side, and rounds that run out of time.

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(unix)]
use std::path::Path;
use std::time::Instant;

#[cfg(unix)]
use wa_vault::fsx::write_atomic;

#[cfg(unix)]
use crate::testkit::built;
use crate::testkit::{Replica, page, text};
use crate::{Expect, MemoryRemote, Remote, RemoteEntry, SyncError, sync_until};
#[cfg(unix)]
use crate::{FolderRemote, Versioned};

#[cfg(unix)]
fn mode(file: &Path, bits: u32) {
    fs::set_permissions(file, fs::Permissions::from_mode(bits)).unwrap();
}

#[cfg(unix)]
#[test]
fn an_unreadable_remote_file_is_skipped_named_and_never_taken_as_missing() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("place");
    fs::create_dir_all(&root).unwrap();
    let mut remote = Versioned::new(FolderRemote::new(&root));
    let place = root.join("v2");
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "one");
    a.edit(&page(2), "two");
    a.sync(&mut remote).unwrap();
    let bad = place.join(page(1));
    mode(&bad, 0o000);
    a.edit(&page(2), "two more");
    a.edit(&page(3), "three");
    write_atomic(&place.join(page(4)), &built("four", None)).unwrap();
    let report = a.sync(&mut remote);
    a.remove(&page(1));
    let again = a.sync(&mut remote);
    mode(&bad, 0o600);
    let report = report.unwrap();
    assert_eq!(report.failed, [page(1)], "named by its vault path");
    assert_eq!(report.uploaded, [page(3), page(2)], "the rest went up");
    assert_eq!(report.downloaded, [page(4)], "and came down");
    let shown = format!("{report:?} {again:?}");
    assert!(!shown.contains(dir.path().to_str().unwrap()), "{shown}");
    assert_eq!(again.unwrap().failed, [page(1)], "still named");
    assert!(a.state.base(&page(1)).is_some(), "never taken as gone");
    assert_eq!(text(&fs::read(&bad).unwrap()), "one", "untouched there");
    a.settle(&mut remote);
    assert_eq!(a.text(&page(1)).unwrap(), "one", "back once readable");
}

#[cfg(unix)]
#[test]
fn an_unreadable_local_file_is_skipped_and_the_rest_syncs() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = MemoryRemote::new();
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "one");
    a.edit(&page(2), "two");
    a.sync(&mut remote).unwrap();
    let bad = a.root.join(page(1));
    mode(&bad, 0o000);
    a.edit(&page(2), "two more");
    remote.store(&page(3), b"theirs");
    let report = a.sync(&mut remote);
    mode(&bad, 0o600);
    let report = report.unwrap();
    assert_eq!(report.failed, [page(1)]);
    assert_eq!(report.uploaded, [page(2)]);
    assert_eq!(report.downloaded, [page(3)]);
    assert_eq!(text(remote.content(&page(1)).unwrap()), "one", "kept there");
}

/// A remote where one object cannot be downloaded, as a Dropbox file can be restricted.
struct OneBroken(MemoryRemote);

impl Remote for OneBroken {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, SyncError> {
        self.0.list()
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), SyncError> {
        if path == page(1) {
            return Err(SyncError::unreadable(path, "restricted"));
        }
        self.0.get(path)
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, SyncError> {
        self.0.put(path, bytes, expect)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), SyncError> {
        self.0.delete(path, rev)
    }
}

#[test]
fn one_object_the_remote_cannot_give_is_skipped_and_named() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = OneBroken(MemoryRemote::new());
    let mut a = Replica::new(dir.path(), "a");
    a.sync(&mut remote).unwrap();
    remote.0.store(&page(1), b"restricted");
    remote.0.store(&page(2), b"fine");
    a.edit(&page(3), "mine");
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.failed, [page(1)]);
    assert_eq!(report.downloaded, [page(2)]);
    assert_eq!(report.uploaded, [page(3)]);
    assert_eq!(a.read(&page(1)), None, "nothing written here");
    assert!(a.state.base(&page(1)).is_none());
}

#[test]
fn a_round_past_its_deadline_leaves_every_path_for_later() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = MemoryRemote::new();
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "v1");
    a.sync(&mut remote).unwrap();
    a.edit(&page(1), "v2");
    remote.store(&page(2), b"theirs");
    let before = (a.base(), remote.snapshot());
    let late = Instant::now();
    let report = sync_until(&a.root, &mut remote, &mut a.state, &mut a.kept, late).unwrap();
    assert!(
        report.uploaded.is_empty() && report.downloaded.is_empty(),
        "{report:?}"
    );
    assert_eq!(report.skipped, [page(2), page(1)], "left for later");
    assert_eq!(
        (a.base(), remote.snapshot()),
        before,
        "nothing counts as done"
    );
    assert_eq!(a.read(&page(2)), None);
    a.settle(&mut remote);
    assert_eq!(
        text(remote.content(&page(1)).unwrap()),
        "v2",
        "done next round"
    );
}
