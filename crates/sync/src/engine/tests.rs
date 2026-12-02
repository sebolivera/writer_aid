//! The decision table, one case per test, over a memory remote.

use tempfile::TempDir;

use crate::testkit::{DAMAGED, Replica, built, page, text};
use crate::{MemoryRemote, SyncReport};

fn setup() -> (TempDir, Replica, MemoryRemote) {
    let dir = tempfile::tempdir().unwrap();
    let mut replica = Replica::new(dir.path(), "a");
    let mut remote = MemoryRemote::new();
    replica.sync(&mut remote).unwrap();
    (dir, replica, remote)
}

/// A replica and remote that agree on `page(1)` = `v1` and `vault.json` = `h`.
fn synced() -> (TempDir, Replica, MemoryRemote) {
    let (dir, mut a, mut remote) = setup();
    a.edit(&page(1), "v1");
    a.sync(&mut remote).unwrap();
    (dir, a, remote)
}

fn quiet(a: &mut Replica, remote: &mut MemoryRemote) {
    assert_eq!(a.sync(remote).unwrap(), SyncReport::default(), "quiet");
}

/// What the remote says on `page(1)`.
fn there(remote: &MemoryRemote) -> String {
    text(remote.content(&page(1)).unwrap())
}

/// Another device changes `page(1)` on the remote, built on what is there.
fn change_there(remote: &mut MemoryRemote, to: &str) {
    let current = remote.content(&page(1)).unwrap().to_vec();
    remote.store(&page(1), &built(to, Some(&current)));
}

#[test]
fn new_files_travel_both_ways() {
    let (_dir, mut a, mut remote) = setup();
    a.edit(&page(1), "mine");
    remote.store(&page(2), b"theirs");
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.uploaded, [page(1)], "local file went up");
    assert_eq!(report.downloaded, [page(2)], "remote file came down");
    assert_eq!(there(&remote), "mine", "remote has it");
    assert_eq!(a.read(&page(2)).unwrap(), b"theirs", "working copy has it");
    quiet(&mut a, &mut remote);
}

#[test]
fn proven_edits_travel_without_copies() {
    let (_dir, mut a, mut remote) = synced();
    a.edit(&page(1), "v2");
    assert_eq!(a.sync(&mut remote).unwrap().uploaded, [page(1)], "up");
    change_there(&mut remote, "v3");
    assert_eq!(a.sync(&mut remote).unwrap().downloaded, [page(1)], "down");
    assert_eq!(a.text(&page(1)).unwrap(), "v3", "edit applied");
    assert!(a.kept.versions.is_empty(), "no copies");
    quiet(&mut a, &mut remote);
}

#[test]
fn a_missing_file_is_restored_and_never_deleted() {
    let (_dir, mut a, mut remote) = synced();
    a.remove(&page(1));
    assert_eq!(a.sync(&mut remote).unwrap().downloaded, [page(1)], "here");
    assert_eq!(a.text(&page(1)).unwrap(), "v1", "back here");
    remote.discard(&page(1));
    assert_eq!(a.sync(&mut remote).unwrap().uploaded, [page(1)], "there");
    assert_eq!(there(&remote), "v1", "back there");
    quiet(&mut a, &mut remote);
}

#[test]
fn two_edits_keep_both_and_ours_stays_in_place() {
    let (_dir, mut a, mut remote) = synced();
    change_there(&mut remote, "theirs");
    a.edit(&page(1), "ours");
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.conflicts, [page(1)], "conflict reported");
    assert_eq!(
        there(&remote),
        "theirs",
        "not replaced before the copy is up"
    );
    a.settle(&mut remote);
    assert_eq!(a.kept.versions, [(page(1), "theirs".to_owned())], "kept");
    assert_eq!(there(&remote), "ours", "then ours");
    let all = remote.snapshot();
    assert!(
        all.values().any(|it| text(it) == "theirs"),
        "the copy is up"
    );
}

#[test]
fn a_change_that_is_not_proven_keeps_the_old_text_even_if_untouched() {
    let (_dir, mut a, mut remote) = synced();
    remote.store(&page(1), b"without a stamp");
    a.settle(&mut remote);
    assert_eq!(a.text(&page(1)).unwrap(), "without a stamp", "in place");
    assert_eq!(a.kept.versions, [(page(1), "v1".to_owned())], "kept");
}

#[test]
fn a_local_change_that_is_not_proven_never_replaces_the_remote_silently() {
    let (_dir, mut a, mut remote) = synced();
    let backup = a.read(&page(1)).unwrap();
    a.edit(&page(1), "v2");
    a.sync(&mut remote).unwrap();
    a.write(&page(1), &backup);
    a.settle(&mut remote);
    assert_eq!(a.text(&page(1)).unwrap(), "v2", "the remote builds on it");
    a.write(&page(1), b"not built on v2");
    a.settle(&mut remote);
    assert_eq!(a.kept.versions, [(page(1), "v2".to_owned())], "kept");
}

#[test]
fn two_versions_saying_the_same_make_no_copy() {
    let (_dir, mut a, mut remote) = synced();
    a.edit(&page(1), "same");
    change_there(&mut remote, "same");
    a.settle(&mut remote);
    assert!(a.kept.versions.is_empty(), "no copy");
    assert_eq!(there(&remote), "same", "the same");
}

#[test]
fn a_tombstone_replaces_a_page_and_never_the_other_way_round() {
    let (_dir, mut a, mut remote) = synced();
    let stale = remote.content(&page(1)).unwrap().to_vec();
    change_there(&mut remote, "gone there");
    a.edit(&page(1), "edited here");
    a.settle(&mut remote);
    assert_eq!(a.text(&page(1)).unwrap(), "gone there", "purged");
    let edit = [(page(1), "edited here".to_owned())];
    assert_eq!(a.kept.versions, edit, "the edit is kept");
    remote.store(&page(1), &stale);
    a.settle(&mut remote);
    assert_eq!(there(&remote), "gone there", "stays purged");
    assert_eq!(a.kept.versions, edit, "the purge covers the stale page");
}

#[test]
fn a_purge_never_drops_a_concurrent_edit() {
    let (_dir, mut a, mut remote) = synced();
    change_there(&mut remote, "edited there");
    a.edit(&page(1), "gone here");
    a.settle(&mut remote);
    assert_eq!(there(&remote), "gone here", "purged");
    let kept = [(page(1), "edited there".to_owned())];
    assert_eq!(a.kept.versions, kept, "the edit is kept");
}

#[test]
fn a_damaged_version_never_replaces_a_readable_one() {
    let (_dir, mut a, mut remote) = synced();
    a.write(&page(1), DAMAGED);
    a.settle(&mut remote);
    assert_eq!(a.text(&page(1)).unwrap(), "v1", "repaired from the remote");
    remote.store(&page(1), DAMAGED);
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.skipped, [page(1)], "left alone");
    assert_eq!(a.text(&page(1)).unwrap(), "v1", "ours stays");
}

#[test]
fn both_losing_a_file_just_forgets_the_path() {
    let (_dir, mut a, mut remote) = synced();
    a.remove(&page(1));
    remote.discard(&page(1));
    quiet(&mut a, &mut remote);
    remote.store(&page(1), b"new");
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.downloaded, [page(1)], "a new file later is new");
}

#[test]
fn files_outside_the_layout_are_ignored() {
    let (_dir, mut a, mut remote) = setup();
    let id = "0123456789abcdefghjkmnpqrs";
    for path in [
        "notes.txt",
        "pages/x.wa",
        "other/a.wa",
        &format!("pages/{id}.wa.tmp-write"),
    ] {
        a.write(path, b"local junk");
    }
    remote.store("junk/file", b"remote junk");
    remote.store(&format!("pages/{id}.txt"), b"remote junk");
    quiet(&mut a, &mut remote);
    assert_eq!(remote.snapshot().len(), 3, "remote untouched");
    assert_eq!(a.read("junk/file"), None, "nothing downloaded");
}

#[test]
fn a_stale_copy_put_back_never_replaces_a_newer_one() {
    for edited in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let mut remote = MemoryRemote::new();
        let mut a = Replica::new(dir.path(), "a");
        let mut b = Replica::new(dir.path(), "b");
        a.edit(&page(1), "v1");
        a.sync(&mut remote).unwrap();
        b.sync(&mut remote).unwrap();
        a.edit(&page(1), "v2");
        a.sync(&mut remote).unwrap();
        remote.discard(&page(1));
        b.sync(&mut remote).unwrap();
        assert_eq!(there(&remote), "v1", "the stale copy is back");
        if edited {
            b.edit(&page(1), "v1, edited");
            b.sync(&mut remote).unwrap();
        }
        for _ in 0..2 {
            a.settle(&mut remote);
            b.settle(&mut remote);
        }
        assert!(a.files() == b.files(), "converged");
        let texts: Vec<String> = a.files().values().map(|it| text(it)).collect();
        assert!(texts.contains(&"v2".to_owned()), "the newer one");
        assert_eq!(texts.contains(&"v1, edited".to_owned()), edited, "the edit");
    }
}
