//! `vault.json`: a lost, swapped or damaged header, and two changes at once.

use std::collections::BTreeMap;

use crate::layout::HEADER;
use crate::testkit::{Replica, Starts, page};
use crate::{Expect, MemoryRemote, Remote, RemoteEntry, RemoteError, SyncError, SyncReport};

fn synced() -> (tempfile::TempDir, Replica, MemoryRemote) {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Replica::new(dir.path(), "a");
    let mut remote = MemoryRemote::new();
    a.edit(&page(1), "v1");
    a.sync(&mut remote).unwrap();
    (dir, a, remote)
}

#[test]
fn a_lost_remote_header_stops_the_round_before_any_change() {
    for (wiped, lost_base) in [(false, false), (true, false), (true, true)] {
        let (_dir, mut a, mut remote) = synced();
        a.edit(&page(1), "v2");
        a.edit(&page(2), "new");
        remote.discard(HEADER);
        if wiped {
            remote.discard(&page(1));
        }
        if lost_base {
            std::fs::remove_file(&a.state_file).unwrap();
            a.restart();
        }
        a.kept.starts = Starts::Never;
        let (here, there) = (a.files(), remote.snapshot());
        let stopped = a.sync(&mut remote);
        assert!(matches!(stopped, Err(SyncError::Vanished)), "{stopped:?}");
        assert_eq!(a.files(), here, "local untouched");
        assert_eq!(remote.snapshot(), there, "remote untouched");
    }
}

#[test]
fn a_lost_local_header_is_restored() {
    let (_dir, mut a, mut remote) = synced();
    a.remove(HEADER);
    remote.discard(&page(1));
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(a.read(HEADER).unwrap(), b"h", "installed again");
    assert_eq!(report.uploaded, [page(1)], "and the page restored there");
}

#[test]
fn a_one_sided_header_change_travels() {
    let (_dir, mut a, mut remote) = synced();
    remote.store(HEADER, b"new there");
    assert!(a.sync(&mut remote).unwrap().header_changed, "installed");
    assert_eq!(a.read(HEADER).unwrap(), b"new there", "theirs");
    a.write(HEADER, b"new here");
    assert!(!a.sync(&mut remote).unwrap().header_changed, "only sent");
    assert_eq!(remote.content(HEADER), Some(&b"new here"[..]), "ours");
    assert_eq!(a.sync(&mut remote).unwrap(), SyncReport::default());
}

#[test]
fn two_header_changes_keep_both_passphrases() {
    let (_dir, mut a, mut remote) = synced();
    a.write(HEADER, b"ours");
    remote.store(HEADER, b"theirs");
    remote.fail_next(crate::Fault::Conflict);
    a.sync(&mut remote).unwrap();
    assert_eq!(a.read(HEADER).unwrap(), b"ours,theirs", "both, at once");
    a.restart();
    a.sync(&mut remote).unwrap();
    assert_eq!(remote.content(HEADER), Some(&b"ours,theirs"[..]), "sent");
    assert_eq!(a.sync(&mut remote).unwrap(), SyncReport::default());
    assert!(
        a.kept.versions.is_empty(),
        "the sink never keeps the header"
    );
}

#[test]
fn a_damaged_local_header_is_repaired_and_never_sent() {
    let (_dir, mut a, mut remote) = synced();
    a.write(HEADER, b"damaged");
    a.sync(&mut remote).unwrap();
    assert_eq!(a.read(HEADER).unwrap(), b"h", "repaired");
    assert_eq!(remote.content(HEADER), Some(&b"h"[..]), "untouched");
}

#[test]
fn objects_of_another_vault_stop_the_round() {
    let (_dir, mut a, mut remote) = synced();
    remote.store(&page(1), b"foreign");
    let stopped = a.sync(&mut remote);
    assert!(matches!(stopped, Err(SyncError::Refused)), "{stopped:?}");
    assert_eq!(a.text(&page(1)).unwrap(), "v1", "ours stays");
}

/// Swaps or removes the header after `calls` more calls.
struct Swap {
    inner: MemoryRemote,
    calls: usize,
    header: Option<&'static [u8]>,
    deleted: bool,
}

impl Swap {
    fn tick(&mut self) {
        if self.calls == 0 {
            match self.header {
                Some(header) if self.inner.content(HEADER) != Some(header) => {
                    self.inner.store(HEADER, header);
                },
                Some(_) => {},
                None => {
                    self.inner.discard(HEADER);
                },
            }
        } else {
            self.calls -= 1;
        }
    }
}

impl Remote for Swap {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.tick();
        self.inner.list()
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.tick();
        self.inner.get(path)
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        self.tick();
        self.inner.put(path, bytes, expect)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        self.deleted = true;
        self.inner.delete(path, rev)
    }
}

#[test]
fn a_header_swapped_at_any_call_is_noticed_and_never_installed() {
    for header in [Some(&b"foreign"[..]), Some(b"damaged"), None] {
        for calls in 0..5 {
            let (_dir, mut a, remote) = synced();
            a.edit(&page(1), "v2");
            let mut swap = Swap {
                inner: remote,
                calls,
                header,
                deleted: false,
            };
            swap.inner.store(&page(2), b"new");
            let before: BTreeMap<_, _> = a.files();
            let result = a.sync(&mut swap);
            assert!(result.is_err(), "{header:?} at {calls}: {result:?}");
            assert!(!swap.deleted, "nothing is deleted");
            let after = a.files();
            assert_eq!(after.get(HEADER), before.get(HEADER), "header kept");
            assert_eq!(after.get(&page(1)), before.get(&page(1)), "text kept");
        }
    }
}
