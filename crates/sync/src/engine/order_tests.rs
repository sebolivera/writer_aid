//! What has to be on the remote, and saved here, before the next step.

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

use crate::testkit::{Replica, built, page, text};
use crate::{ConflictSink as _, Expect, Fault, MemoryRemote, Remote, RemoteEntry, RemoteError};

/// Another device replaces the conflict copies right after the round listed the remote.
struct Late<'a> {
    remote: &'a mut MemoryRemote,
    with: Vec<u8>,
}

impl Remote for Late<'_> {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        let listed = self.remote.list()?;
        for entry in &listed {
            if entry.path.starts_with("pages/") && entry.path != page(1) {
                self.remote.store(&entry.path, &self.with);
            }
        }
        Ok(listed)
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.remote.get(path)
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        self.remote.put(path, bytes, expect)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        self.remote.delete(path, rev)
    }
}

/// `a` edited a page offline that holds "theirs" on the remote.
fn conflict(dir: &std::path::Path) -> (MemoryRemote, Replica) {
    let mut remote = MemoryRemote::new();
    let mut a = Replica::new(dir, "a");
    a.write(&page(1), &built("first", None));
    a.settle(&mut remote);
    a.edit(&page(1), "ours");
    remote.store(&page(1), &built("theirs", None));
    (remote, a)
}

fn has(remote: &MemoryRemote, wanted: &str) -> bool {
    let files = remote.snapshot();
    let mut objects = files.iter().filter(|(path, _)| path.starts_with("pages/"));
    objects.any(|(_, bytes)| text(bytes) == wanted)
}

#[test]
fn a_copy_changed_after_the_listing_does_not_count() {
    for with in [built("scratch", None), built("gone", None)] {
        let dir = tempfile::tempdir().unwrap();
        let (mut remote, mut a) = conflict(dir.path());
        a.sync(&mut remote).unwrap();
        let path = a
            .files()
            .into_keys()
            .find(|it| text(&a.read(it).unwrap()) == "theirs");
        let path = path.unwrap();
        remote
            .put(&path, &a.read(&path).unwrap(), &Expect::Absent)
            .unwrap();
        let mut late = Late {
            remote: &mut remote,
            with,
        };
        a.sync(&mut late).unwrap();
        assert!(has(&remote, "theirs"), "replaced without a copy");
        a.settle(&mut remote);
        for owed in ["ours", "theirs"] {
            assert!(has(&remote, owed), "{owed}");
        }
    }
}

#[test]
fn a_copy_arrives_before_the_version_it_protects_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = MemoryRemote::new();
    let (mut a, mut b) = (Replica::new(dir.path(), "a"), Replica::new(dir.path(), "b"));
    a.write(&page(1), &built("theirs", None));
    a.settle(&mut remote);
    b.settle(&mut remote);
    a.write(&page(1), &built("not built on it", None));
    a.settle(&mut remote);
    b.sync(&mut remote).unwrap();
    assert!(b.kept.versions.is_empty(), "b used the copy a had made");
    assert!(b.files() == remote.snapshot(), "one round is enough");
}

#[test]
fn a_conflict_file_stays_while_its_successor_is_only_here() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = MemoryRemote::new();
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "old");
    a.settle(&mut remote);
    let shadow = page(1).replace(".wa", " (conflicted copy).wa");
    a.edit(&page(1), "middle");
    remote.store(&shadow, &a.read(&page(1)).unwrap());
    a.edit(&page(1), "new");
    remote.fail_next(Fault::Conflict);
    a.sync(&mut remote).unwrap();
    assert!(!has(&remote, "new"), "the upload was refused");
    assert!(has(&remote, "middle"), "so the conflict file stays");
    a.settle(&mut remote);
    assert!(has(&remote, "new"), "uploaded");
    assert_eq!(remote.content(&shadow), None, "and only then taken in");
}

#[cfg(unix)]
#[test]
fn the_base_never_names_a_version_that_was_not_installed() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = MemoryRemote::new();
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "old");
    a.settle(&mut remote);
    let newer = built("newer", a.read(&page(1)).as_deref());
    remote.store(&page(1), &newer);
    let base = a.base();
    let pages = a.root.join("pages");
    fs::set_permissions(&pages, fs::Permissions::from_mode(0o500)).unwrap();
    let refused = a.sync(&mut remote);
    fs::set_permissions(&pages, fs::Permissions::from_mode(0o700)).unwrap();
    let failed = refused.map(|report| report.failed);
    assert_eq!(failed.unwrap(), [page(1)], "the disk refused that file");
    assert!(a.base() == base, "nothing was agreed on");
    a.settle(&mut remote);
    assert_eq!(a.text(&page(1)).as_deref(), Some("newer"));
}

#[test]
fn a_copy_edited_on_the_remote_never_lets_ours_go() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = MemoryRemote::new();
    let (mut a, mut b) = (Replica::new(dir.path(), "a"), Replica::new(dir.path(), "b"));
    a.write(&page(1), &built("ours", None));
    a.settle(&mut remote);
    b.settle(&mut remote);
    let (ours, theirs) = (b.read(&page(1)).unwrap(), built("theirs", None));
    let copy = b.kept.keep(&page(1), &ours, &theirs).unwrap().unwrap();
    let held = b.read(&copy).unwrap();
    remote.store(&page(1), &theirs);
    remote.store(&copy, &built("scratch", Some(&held)));
    b.settle(&mut remote);
    for owed in ["ours", "theirs", "scratch"] {
        assert!(has(&remote, owed), "{owed}");
    }
}
