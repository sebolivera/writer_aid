//! Conflict files of sync tools.

use crate::testkit::{Replica, built, page, text};
use crate::{Fault, MemoryRemote};

fn synced() -> (tempfile::TempDir, Replica, MemoryRemote) {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Replica::new(dir.path(), "a");
    let mut remote = MemoryRemote::new();
    a.edit(&page(1), "v1");
    a.sync(&mut remote).unwrap();
    (dir, a, remote)
}

fn shadow() -> String {
    page(1).replace(".wa", " (conflicted copy).wa")
}

#[test]
fn sync_tool_conflict_files_become_conflict_copies() {
    let (_dir, mut a, mut remote) = synced();
    let syncthing = format!("pages/{:026}.sync-conflict-20260102-030405-ABCDEFG.wa", 1);
    let dropbox = format!("pages/{:026} (Ann's conflicted copy 2026-01-02).wa", 1);
    let header = "vault.sync-conflict-20260102-030405-ABCDEFG.json";
    remote.store(&syncthing, b"from syncthing");
    remote.store(&dropbox, b"from dropbox");
    remote.store(header, b"other header");
    remote.store(&shadow(), &a.read(&page(1)).unwrap());
    a.settle(&mut remote);
    let kept = ["from dropbox", "from syncthing"].map(|it| (page(1), it.to_owned()));
    assert_eq!(a.kept.versions, kept, "both are kept");
    let left = remote.snapshot();
    for gone in [&syncthing, &dropbox, &shadow()] {
        assert!(!left.contains_key(gone), "{gone} is taken in");
    }
    assert!(left.contains_key(header), "left for a human");
    assert_eq!(text(&left[&page(1)]), "v1", "the page stays");
}

#[test]
fn a_conflict_file_is_only_deleted_once_its_copy_is_on_the_remote() {
    let (_dir, mut a, mut remote) = synced();
    remote.store(&shadow(), b"only here");
    a.sync(&mut remote).unwrap();
    assert!(remote.content(&shadow()).is_some(), "stored here only");
    remote.fail_next(Fault::Conflict);
    a.sync(&mut remote).unwrap();
    assert!(remote.content(&shadow()).is_some(), "the copy is not up");
    a.settle(&mut remote);
    assert_eq!(remote.content(&shadow()), None, "taken in");
    let all = remote.snapshot();
    assert!(all.values().any(|it| text(it) == "only here"), "as a copy");
}

#[test]
fn a_conflict_file_our_page_is_built_on_is_just_deleted() {
    let (_dir, mut a, mut remote) = synced();
    remote.store(&shadow(), &a.read(&page(1)).unwrap());
    a.edit(&page(1), "v2");
    a.settle(&mut remote);
    assert!(a.kept.versions.is_empty(), "nothing new in it");
    assert_eq!(remote.content(&shadow()), None, "deleted");
}

#[test]
fn a_tombstone_in_a_conflict_file_still_wins() {
    for proven in [true, false] {
        let (_dir, mut a, mut remote) = synced();
        let current = a.read(&page(1)).unwrap();
        let parent = proven.then_some(current.as_slice());
        remote.store(&shadow(), &built("gone in the shadow", parent));
        a.settle(&mut remote);
        let there = text(remote.content(&page(1)).unwrap());
        assert_eq!(there, "gone in the shadow", "purged");
        assert_eq!(a.kept.versions.is_empty(), proven, "{proven}");
        assert_eq!(remote.content(&shadow()), None, "taken in");
    }
}

#[test]
fn a_conflict_file_of_another_vault_is_left_alone() {
    let (_dir, mut a, mut remote) = synced();
    remote.store(&shadow(), b"foreign");
    assert_eq!(a.sync(&mut remote).unwrap().skipped, [shadow()], "skipped");
    assert!(remote.content(&shadow()).is_some(), "still there");
    assert!(a.kept.versions.is_empty(), "not taken in");
}
