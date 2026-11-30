//! The decision table, one case per test, over a memory remote.

use tempfile::TempDir;

use crate::testkit::{Replica, page};
use crate::{MemoryRemote, SyncReport};

fn setup() -> (TempDir, Replica, MemoryRemote) {
    let dir = tempfile::tempdir().unwrap();
    let replica = Replica::new(dir.path(), "a");
    (dir, replica, MemoryRemote::new())
}

/// A replica and remote that agree on `page(1)` = `v1` and `vault.json` = `h1`.
fn synced() -> (TempDir, Replica, MemoryRemote) {
    let (dir, mut a, mut remote) = setup();
    a.write(&page(1), b"v1");
    a.write("vault.json", b"h1");
    a.sync(&mut remote).unwrap();
    (dir, a, remote)
}

fn quiet(a: &mut Replica, remote: &mut MemoryRemote) {
    assert_eq!(
        a.sync(remote).unwrap(),
        SyncReport::default(),
        "next round is quiet"
    );
}

#[test]
fn new_files_travel_both_ways() {
    let (_dir, mut a, mut remote) = setup();
    a.write(&page(1), b"mine");
    remote.store(&page(2), b"theirs");
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.uploaded, [page(1)], "local file went up");
    assert_eq!(report.downloaded, [page(2)], "remote file came down");
    assert_eq!(
        remote.content(&page(1)),
        Some(&b"mine"[..]),
        "remote has it"
    );
    assert_eq!(a.read(&page(2)).unwrap(), b"theirs", "working copy has it");
    quiet(&mut a, &mut remote);
}

#[test]
fn one_sided_edits_and_deletes_propagate() {
    let (_dir, mut a, mut remote) = synced();
    a.write(&page(1), b"v2");
    assert_eq!(
        a.sync(&mut remote).unwrap().uploaded,
        [page(1)],
        "local edit up"
    );
    remote.store(&page(1), b"v3");
    assert_eq!(
        a.sync(&mut remote).unwrap().downloaded,
        [page(1)],
        "remote edit down"
    );
    assert_eq!(a.read(&page(1)).unwrap(), b"v3", "edit applied");
    a.remove(&page(1));
    assert_eq!(
        a.sync(&mut remote).unwrap().deleted_remote,
        [page(1)],
        "local delete"
    );
    assert_eq!(remote.content(&page(1)), None, "gone remotely");
    remote.discard("vault.json");
    assert_eq!(
        a.sync(&mut remote).unwrap().deleted_local,
        ["vault.json"],
        "remote delete"
    );
    assert_eq!(a.read("vault.json"), None, "gone locally");
    quiet(&mut a, &mut remote);
}

#[test]
fn two_edits_keep_theirs_in_the_sink_and_ours_on_the_remote() {
    let (_dir, mut a, mut remote) = synced();
    a.write(&page(1), b"ours");
    remote.store(&page(1), b"theirs");
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.conflicts, [page(1)], "conflict reported");
    assert_eq!(report.uploaded, [page(1)], "ours uploaded");
    assert_eq!(
        a.kept.0,
        [(page(1), b"theirs".to_vec())],
        "theirs handed over"
    );
    assert_eq!(
        remote.content(&page(1)),
        Some(&b"ours"[..]),
        "ours on the remote"
    );
    quiet(&mut a, &mut remote);
}

#[test]
fn two_equal_edits_only_move_the_base() {
    let (_dir, mut a, mut remote) = synced();
    a.write(&page(1), b"same");
    remote.store(&page(1), b"same");
    assert_eq!(
        a.sync(&mut remote).unwrap(),
        SyncReport::default(),
        "nothing transferred"
    );
    assert!(a.kept.0.is_empty(), "no conflict");
    quiet(&mut a, &mut remote);
}

#[test]
fn a_remote_edit_beats_a_local_delete() {
    let (_dir, mut a, mut remote) = synced();
    a.remove(&page(1));
    remote.store(&page(1), b"edited elsewhere");
    assert_eq!(
        a.sync(&mut remote).unwrap().downloaded,
        [page(1)],
        "remote kept"
    );
    assert_eq!(
        a.read(&page(1)).unwrap(),
        b"edited elsewhere",
        "restored locally"
    );
    quiet(&mut a, &mut remote);
}

#[test]
fn a_local_edit_survives_a_remote_delete() {
    let (_dir, mut a, mut remote) = synced();
    a.write(&page(1), b"edited here");
    remote.discard(&page(1));
    assert_eq!(
        a.sync(&mut remote).unwrap().uploaded,
        [page(1)],
        "re-uploaded"
    );
    assert_eq!(
        remote.content(&page(1)),
        Some(&b"edited here"[..]),
        "back on the remote"
    );
    quiet(&mut a, &mut remote);
}

#[test]
fn both_deleting_just_forgets_the_path() {
    let (_dir, mut a, mut remote) = synced();
    a.remove(&page(1));
    remote.discard(&page(1));
    assert_eq!(
        a.sync(&mut remote).unwrap(),
        SyncReport::default(),
        "nothing to do"
    );
    remote.store(&page(1), b"new");
    assert_eq!(
        a.sync(&mut remote).unwrap().downloaded,
        [page(1)],
        "a new file later is new"
    );
}

#[test]
fn the_remote_header_wins_and_never_reaches_the_sink() {
    let (_dir, mut a, mut remote) = synced();
    a.write("vault.json", b"h-local");
    remote.store("vault.json", b"h-remote");
    let report = a.sync(&mut remote).unwrap();
    assert!(report.header_overwritten, "reported");
    assert_eq!(report.downloaded, ["vault.json"], "downloaded");
    assert_eq!(
        a.read("vault.json").unwrap(),
        b"h-remote",
        "remote version kept"
    );
    assert!(a.kept.0.is_empty(), "the sink never sees the header");
    quiet(&mut a, &mut remote);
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
    assert_eq!(
        a.sync(&mut remote).unwrap(),
        SyncReport::default(),
        "nothing synced"
    );
    assert_eq!(remote.snapshot().len(), 2, "remote untouched");
    assert_eq!(a.read("junk/file"), None, "nothing downloaded");
}

#[test]
fn sync_tool_conflict_files_become_conflict_copies() {
    let (_dir, mut a, mut remote) = synced();
    let syncthing = format!("pages/{:026}.sync-conflict-20260102-030405-ABCDEFG.wa", 1);
    let dropbox = format!("pages/{:026} (Ann's conflicted copy 2026-01-02).wa", 1);
    let header = "vault.sync-conflict-20260102-030405-ABCDEFG.json";
    let same = format!("pages/{:026} (conflicted copy).wa", 1);
    remote.store(&syncthing, b"from syncthing");
    remote.store(&dropbox, b"from dropbox");
    remote.store(header, b"other header");
    remote.store(&same, b"v1");
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.conflicts, [page(1), page(1)], "two copies kept");
    let kept: Vec<&[u8]> = a
        .kept
        .0
        .iter()
        .map(|(_, theirs)| theirs.as_slice())
        .collect();
    assert_eq!(
        kept,
        [&b"from dropbox"[..], b"from syncthing"],
        "contents handed over"
    );
    assert!(
        a.kept.0.iter().all(|(path, _)| *path == page(1)),
        "as theirs for the page"
    );
    let left: Vec<String> = remote.snapshot().into_keys().collect();
    assert_eq!(
        left,
        [page(1), "vault.json".to_owned(), header.to_owned()],
        "copies removed"
    );
    quiet(&mut a, &mut remote);
}
