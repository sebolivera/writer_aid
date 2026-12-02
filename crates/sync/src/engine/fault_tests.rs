//! Interrupted rounds: remote conflicts, lost replies, restarts, failing sinks, no key.

use wa_vault::HeaderMerge;

use crate::lineage::Relation;
use crate::testkit::{Key, Replica, built, page, text};
use crate::{ConflictSink, Content, Fault, MemoryRemote, SyncError, SyncReport, sync_once};

fn synced() -> (tempfile::TempDir, Replica, MemoryRemote) {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Replica::new(dir.path(), "a");
    let mut remote = MemoryRemote::new();
    a.edit(&page(1), "v1");
    a.sync(&mut remote).unwrap();
    (dir, a, remote)
}

fn there(remote: &MemoryRemote) -> String {
    text(remote.content(&page(1)).unwrap())
}

#[test]
fn a_remote_conflict_is_retried_next_round() {
    let (_dir, mut a, mut remote) = synced();
    a.edit(&page(1), "v2");
    remote.fail_next(Fault::Conflict);
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.skipped, [page(1)], "left for later");
    assert_eq!(there(&remote), "v1", "not written");
    assert_eq!(a.sync(&mut remote).unwrap().uploaded, [page(1)], "retried");
}

#[test]
fn a_lost_reply_resumes_without_uploading_twice() {
    let (_dir, mut a, mut remote) = synced();
    a.edit(&page(1), "v2");
    remote.fail_next(Fault::LostReply);
    let aborted = a.sync(&mut remote);
    assert!(matches!(aborted, Err(SyncError::Offline(_))), "{aborted:?}");
    assert_eq!(there(&remote), "v2", "the upload happened");
    a.restart();
    assert_eq!(a.sync(&mut remote).unwrap(), SyncReport::default(), "done");
}

#[test]
fn offline_rounds_change_nothing() {
    let (_dir, mut a, mut remote) = synced();
    a.edit(&page(1), "v2");
    remote.fail_next(Fault::Offline);
    let offline = a.sync(&mut remote);
    assert!(matches!(offline, Err(SyncError::Offline(_))), "{offline:?}");
    assert_eq!(there(&remote), "v1", "nothing written");
    assert_eq!(a.sync(&mut remote).unwrap().uploaded, [page(1)], "works");
}

#[test]
fn theirs_is_only_replaced_once_its_copy_is_on_the_remote() {
    let (_dir, mut a, mut remote) = synced();
    a.edit(&page(1), "ours");
    remote.store(&page(1), b"theirs");
    a.sync(&mut remote).unwrap();
    a.restart();
    remote.fail_next(Fault::Conflict);
    a.sync(&mut remote).unwrap();
    assert_eq!(there(&remote), "theirs", "its copy could not be uploaded");
    a.settle(&mut remote);
    assert_eq!(there(&remote), "ours", "now it could");
    assert_eq!(a.kept.versions.len(), 1, "one conflict copy");
}

#[test]
fn a_restart_between_rounds_keeps_the_base() {
    let (_dir, mut a, mut remote) = synced();
    a.restart();
    assert_eq!(a.sync(&mut remote).unwrap(), SyncReport::default(), "quiet");
}

/// A sink that cannot keep anything.
struct Refuse;

impl ConflictSink for Refuse {
    fn may_start_empty(&self) -> bool {
        false
    }

    fn check(&mut self, _path: &str, _theirs: &[u8]) -> Result<(), SyncError> {
        Ok(())
    }

    fn inspect(&self, _path: &str, _version: &[u8]) -> Content {
        Content::Live
    }

    fn relation(&self, _path: &str, _ours: &[u8], _theirs: &[u8]) -> Relation {
        Relation::Unproven
    }

    fn keep(&mut self, _path: &str, _: &[u8], _: &[u8]) -> Result<Option<String>, SyncError> {
        Err(SyncError::Protocol("disk full".to_owned()))
    }

    fn merge_header(&self, _ours: &[u8], _theirs: &[u8]) -> Result<HeaderMerge, SyncError> {
        Err(SyncError::Refused)
    }
}

#[test]
fn a_failing_sink_stops_before_anything_is_replaced() {
    let (_dir, mut a, mut remote) = synced();
    a.edit(&page(1), "ours");
    remote.store(&page(1), b"theirs");
    let result = sync_once(&a.root, &mut remote, &mut a.state, &mut Refuse);
    assert!(matches!(result, Err(SyncError::Protocol(_))), "{result:?}");
    assert_eq!(there(&remote), "theirs", "theirs still there");
    assert_eq!(a.text(&page(1)).unwrap(), "ours", "ours still there");
}

#[test]
fn without_a_key_differing_versions_and_conflict_files_wait() {
    let (_dir, mut a, mut remote) = synced();
    let shadow = page(1).replace(".wa", " (conflicted copy).wa");
    remote.store(&shadow, b"shadow");
    a.edit(&page(1), "ours");
    a.kept.key = Key::Locked;
    for proven in [true, false] {
        let base = remote.content(&page(1)).unwrap().to_vec();
        let parent = proven.then_some(base.as_slice());
        remote.store(&page(1), &built("theirs", parent));
        let before = (a.files(), remote.snapshot());
        let report = a.sync(&mut remote).unwrap();
        assert_eq!(report.skipped, [page(1), shadow.clone()], "both wait");
        assert!(before == (a.files(), remote.snapshot()), "nothing changed");
    }
    a.kept.key = Key::Open;
    a.settle(&mut remote);
    assert_eq!(a.kept.versions.len(), 2, "both are kept once it is open");
}
