//! Files that fail alone: conflict copies of an original that fails, copies that cannot be
//! checked, and remote files that are damaged. The round goes on and names each once.

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(unix)]
use std::path::Path;

use crate::layout::HEADER;
use crate::testkit::{DAMAGED, Replica, built, page, text};
use crate::{Expect, MemoryRemote, Remote, RemoteEntry, SyncError};

#[cfg(unix)]
fn mode(file: &Path, bits: u32) {
    fs::set_permissions(file, fs::Permissions::from_mode(bits)).unwrap();
}

fn conflicted(n: usize) -> String {
    page(n).replace(".wa", " (conflicted copy).wa")
}

/// A remote that refuses to give every file but the `open` ones, as Dropbox does for a
/// file it restricts.
struct Restricted {
    inner: MemoryRemote,
    open: Vec<String>,
}

impl Remote for Restricted {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, SyncError> {
        self.inner.list()
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), SyncError> {
        if self.open.iter().any(|open| open == path) {
            self.inner.get(path)
        } else {
            Err(SyncError::unreadable(path, "restricted"))
        }
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, SyncError> {
        self.inner.put(path, bytes, expect)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), SyncError> {
        self.inner.delete(path, rev)
    }
}

#[cfg(unix)]
#[test]
fn a_copy_of_an_unreadable_original_waits_and_the_rounds_settle() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = MemoryRemote::new();
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "one");
    a.edit(&page(2), "two");
    a.sync(&mut remote).unwrap();
    let bad = a.root.join(page(1));
    mode(&bad, 0o000);
    remote.store(&conflicted(1), &built("other", None));
    a.edit(&page(2), "two more");
    a.write(HEADER, b"h,second");
    let first = a.sync(&mut remote);
    let second = a.sync(&mut remote);
    mode(&bad, 0o600);
    let first = first.expect("one unreadable page never stops the round");
    assert_eq!(first.failed, [page(1)], "named once: {first:?}");
    assert_eq!(first.uploaded, [page(2), HEADER.to_owned()]);
    assert_eq!(
        remote.content(HEADER).unwrap(),
        b"h,second",
        "the header settles"
    );
    assert!(
        remote.content(&conflicted(1)).is_some(),
        "its copy is never deleted"
    );
    let second = second.unwrap();
    assert_eq!(second.failed, [page(1)]);
    assert!(
        second.uploaded.is_empty() && second.downloaded.is_empty(),
        "{second:?}"
    );
    assert!(
        !second.header_changed && second.conflicts.is_empty(),
        "{second:?}"
    );
    a.settle(&mut remote);
    assert_eq!(
        remote.content(&conflicted(1)),
        None,
        "absorbed once readable"
    );
    let kept = a.kept.versions.iter().any(|(_, kept)| kept == "other");
    assert!(
        kept || a.text(&page(1)).unwrap() == "other",
        "its text is kept"
    );
}

#[test]
fn a_copy_of_an_original_the_remote_refuses_waits() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = MemoryRemote::new();
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "one");
    a.edit(&page(2), "two");
    a.sync(&mut remote).unwrap();
    let same = remote.content(&page(1)).unwrap().to_vec();
    remote.store(&conflicted(1), &same);
    let open = [HEADER.to_owned(), page(2), conflicted(1)].to_vec();
    let mut refusing = Restricted {
        inner: remote,
        open,
    };
    a.edit(&page(2), "two more");
    let report = a.sync(&mut refusing).expect("only that page fails");
    assert_eq!(
        report.failed,
        [page(1)],
        "the original is named: {report:?}"
    );
    assert_eq!(report.uploaded, [page(2)]);
    assert!(
        refusing.inner.content(&conflicted(1)).is_some(),
        "never deleted"
    );
}

#[test]
fn a_copy_the_remote_refuses_leaves_only_its_page_waiting() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = MemoryRemote::new();
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "one");
    a.edit(&page(2), "two");
    a.sync(&mut remote).unwrap();
    remote.store(&page(1), &built("theirs", None));
    a.edit(&page(1), "ours");
    a.edit(&page(2), "two more");
    let open = [HEADER.to_owned(), page(1), page(2)].to_vec();
    let mut refusing = Restricted {
        inner: remote,
        open,
    };
    let report = a.sync(&mut refusing).expect("only that page waits");
    assert_eq!(report.failed.len(), 1, "the copy is named: {report:?}");
    assert!(report.skipped.contains(&page(1)), "{report:?}");
    assert!(report.uploaded.contains(&page(2)), "{report:?}");
    assert_eq!(text(refusing.inner.content(&page(1)).unwrap()), "theirs");
    assert_eq!(a.text(&page(1)).unwrap(), "ours");
}

#[test]
fn a_damaged_remote_file_is_named_and_never_installed() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = MemoryRemote::new();
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "one");
    a.sync(&mut remote).unwrap();
    remote.store(&page(1), DAMAGED);
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(a.text(&page(1)).unwrap(), "one");
    assert_eq!(report.failed, [page(1)], "{report:?}");
    assert_eq!(remote.content(&page(1)).unwrap(), DAMAGED, "left as it is");
}
