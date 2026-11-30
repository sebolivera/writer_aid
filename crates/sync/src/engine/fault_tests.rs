//! Interrupted rounds: remote conflicts, lost replies, restarts and failing sinks.

use crate::testkit::{Replica, page};
use crate::{ConflictSink, Fault, MemoryRemote, SyncError, SyncReport, sync_once};

fn synced() -> (tempfile::TempDir, Replica, MemoryRemote) {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Replica::new(dir.path(), "a");
    let mut remote = MemoryRemote::new();
    a.write(&page(1), b"v1");
    a.sync(&mut remote).unwrap();
    (dir, a, remote)
}

#[test]
fn a_remote_conflict_is_retried_next_round() {
    let (_dir, mut a, mut remote) = synced();
    a.write(&page(1), b"v2");
    remote.fail_next(Fault::Conflict);
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.skipped, [page(1)], "left for later");
    assert_eq!(remote.content(&page(1)), Some(&b"v1"[..]), "not written");
    assert_eq!(a.sync(&mut remote).unwrap().uploaded, [page(1)], "retried");
}

#[test]
fn a_lost_reply_resumes_without_uploading_twice() {
    let (_dir, mut a, mut remote) = synced();
    a.write(&page(1), b"v2");
    a.write(&page(2), b"new");
    remote.fail_next(Fault::LostReply);
    assert!(
        matches!(a.sync(&mut remote), Err(SyncError::Offline(_))),
        "round aborted"
    );
    a.restart();
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(
        report.uploaded,
        [page(2)],
        "only the unfinished file is uploaded"
    );
    assert_eq!(
        remote.content(&page(1)),
        Some(&b"v2"[..]),
        "first upload kept"
    );
    assert_eq!(
        a.sync(&mut remote).unwrap(),
        SyncReport::default(),
        "settled"
    );
}

#[test]
fn offline_rounds_change_nothing() {
    let (_dir, mut a, mut remote) = synced();
    a.write(&page(1), b"v2");
    remote.fail_next(Fault::Offline);
    assert!(
        matches!(a.sync(&mut remote), Err(SyncError::Offline(_))),
        "offline"
    );
    assert_eq!(
        remote.content(&page(1)),
        Some(&b"v1"[..]),
        "nothing written"
    );
    assert_eq!(
        a.sync(&mut remote).unwrap().uploaded,
        [page(1)],
        "next round works"
    );
}

#[test]
fn theirs_is_handed_over_once_even_when_the_upload_is_retried() {
    let (_dir, mut a, mut remote) = synced();
    a.write(&page(1), b"ours");
    remote.store(&page(1), b"theirs");
    remote.fail_next(Fault::Conflict);
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.conflicts, [page(1)], "handed over");
    assert_eq!(report.skipped, [page(1)], "upload left for later");
    a.restart();
    let retried = a.sync(&mut remote).unwrap();
    assert!(retried.conflicts.is_empty(), "not handed over twice");
    assert_eq!(retried.uploaded, [page(1)], "ours uploaded");
    assert_eq!(a.kept.0.len(), 1, "one conflict copy");
}

#[test]
fn a_restart_between_rounds_keeps_the_base() {
    let (_dir, mut a, mut remote) = synced();
    a.restart();
    assert_eq!(
        a.sync(&mut remote).unwrap(),
        SyncReport::default(),
        "nothing to do"
    );
}

struct Refuse;

impl ConflictSink for Refuse {
    fn on_conflict(&mut self, _path: &str, _theirs: &[u8]) -> Result<(), SyncError> {
        Err(SyncError::Protocol("disk full".to_owned()))
    }
}

#[test]
fn a_failing_sink_stops_before_theirs_is_overwritten() {
    let (_dir, mut a, mut remote) = synced();
    a.write(&page(1), b"ours");
    remote.store(&page(1), b"theirs");
    let result = sync_once(&a.root, &mut remote, &mut a.state, &mut Refuse);
    assert!(
        matches!(result, Err(SyncError::Protocol(_))),
        "sink error returned"
    );
    assert_eq!(
        remote.content(&page(1)),
        Some(&b"theirs"[..]),
        "theirs still there"
    );
    assert_eq!(a.read(&page(1)).unwrap(), b"ours", "ours still there");
}
