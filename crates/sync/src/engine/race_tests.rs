//! Something changes while a round waits for the remote. The app hands its lock back
//! around every remote call, so the writer can type then.

use std::path::PathBuf;

use crate::testkit::{Replica, built, page, text};
use crate::{Expect, MemoryRemote, Remote, RemoteEntry, RemoteError};

/// Writes a file of the working copy whenever a path is downloaded.
struct Typing<'a> {
    remote: &'a mut MemoryRemote,
    /// The path downloaded; `None` for any page that is not `page(1)`.
    during: Option<String>,
    /// The file written then, and its bytes.
    file: Option<String>,
    bytes: Vec<u8>,
    root: PathBuf,
    happened: usize,
}

impl Typing<'_> {
    fn type_now(&mut self, path: &str) {
        let here = self.during.as_deref().map_or_else(
            || path.starts_with("pages/") && path != page(1),
            |it| it == path,
        );
        if here && self.happened == 0 {
            let file = self.file.as_deref().unwrap_or(path);
            wa_vault::fsx::write_atomic(&self.root.join(file), &self.bytes).unwrap();
            self.happened += 1;
        }
    }
}

impl Remote for Typing<'_> {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.remote.list()
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        let found = self.remote.get(path);
        self.type_now(path);
        found
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        self.remote.put(path, bytes, expect)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        self.remote.delete(path, rev)
    }
}

/// Two synced devices; `a` then replaced the page with a version not built on `b`'s.
fn diverged(dir: &std::path::Path) -> (MemoryRemote, Replica, Replica) {
    let mut remote = MemoryRemote::new();
    let (mut a, mut b) = (Replica::new(dir, "a"), Replica::new(dir, "b"));
    a.write(&page(1), &built("ours", None));
    a.settle(&mut remote);
    b.settle(&mut remote);
    remote.store(&page(1), &built("theirs", None));
    (remote, a, b)
}

/// Every text on a device.
fn texts(device: &Replica) -> Vec<String> {
    let files = device.files();
    let objects = files.iter().filter(|(path, _)| path.starts_with("pages/"));
    objects.map(|(_, bytes)| text(bytes)).collect()
}

#[test]
fn typing_while_the_copy_is_looked_up_is_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let (mut remote, _, mut b) = diverged(dir.path());
    let typed = built("typed meanwhile", b.read(&page(1)).as_deref());
    let mut typing = Typing {
        remote: &mut remote,
        during: None,
        file: Some(page(1)),
        bytes: typed,
        root: b.root.clone(),
        happened: 0,
    };
    b.sync(&mut typing).unwrap();
    assert_eq!(typing.happened, 1, "the copy was looked up");
    assert!(texts(&b).contains(&"typed meanwhile".to_owned()), "lost");
}

#[test]
fn a_copy_edited_while_it_is_looked_up_does_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let (mut remote, _, mut b) = diverged(dir.path());
    let mut typing = Typing {
        remote: &mut remote,
        during: None,
        file: None,
        bytes: built("scratch", None),
        root: b.root.clone(),
        happened: 0,
    };
    b.sync(&mut typing).unwrap();
    assert_eq!(typing.happened, 1, "the copy was looked up");
    assert!(texts(&b).contains(&"ours".to_owned()), "lost");
}

#[test]
fn a_file_written_during_its_download_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let (mut remote, _, mut b) = diverged(dir.path());
    b.remove(&page(1));
    let mut typing = Typing {
        remote: &mut remote,
        during: Some(page(1)),
        file: None,
        bytes: built("written meanwhile", None),
        root: b.root.clone(),
        happened: 0,
    };
    let report = b.sync(&mut typing).unwrap();
    assert_eq!(report.skipped, [page(1)], "left for later");
    assert_eq!(b.text(&page(1)).as_deref(), Some("written meanwhile"));
}

#[test]
fn a_file_changed_during_the_download_of_theirs_waits() {
    let dir = tempfile::tempdir().unwrap();
    let (mut remote, _, mut b) = diverged(dir.path());
    let mut typing = Typing {
        remote: &mut remote,
        during: Some(page(1)),
        file: None,
        bytes: built("typed meanwhile", None),
        root: b.root.clone(),
        happened: 0,
    };
    let report = b.sync(&mut typing).unwrap();
    assert_eq!(report.skipped, [page(1)], "left for later");
    assert_eq!(b.text(&page(1)).as_deref(), Some("typed meanwhile"));
    b.settle(&mut remote);
    for owed in ["typed meanwhile", "theirs"] {
        assert!(texts(&b).contains(&owed.to_owned()), "{owed}");
    }
}

#[test]
fn an_edit_during_the_download_is_not_sent_before_the_next_scan() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = MemoryRemote::new();
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "one");
    a.settle(&mut remote);
    a.edit(&page(1), "two");
    let mut typing = Typing {
        remote: &mut remote,
        during: Some(page(1)),
        file: None,
        bytes: built("three", a.read(&page(1)).as_deref()),
        root: a.root.clone(),
        happened: 0,
    };
    let report = a.sync(&mut typing).unwrap();
    assert_eq!(report.skipped, [page(1)], "changed since the scan");
    assert_eq!(text(remote.content(&page(1)).unwrap()), "one", "not sent");
    a.settle(&mut remote);
    assert_eq!(text(remote.content(&page(1)).unwrap()), "three", "sent");
}

#[test]
fn a_copy_edited_during_the_look_never_lets_the_remote_version_go() {
    let dir = tempfile::tempdir().unwrap();
    let (mut remote, mut a, _) = diverged(dir.path());
    a.edit(&page(1), "edited here");
    a.sync(&mut remote).unwrap();
    let files = a.files();
    let copy = files.iter().find(|(_, bytes)| text(bytes) == "theirs");
    let (copy, bytes) = copy.unwrap();
    remote.put(copy, bytes, &Expect::Absent).unwrap();
    let mut typing = Typing {
        remote: &mut remote,
        during: None,
        file: None,
        bytes: built("scratch", Some(bytes)),
        root: a.root.clone(),
        happened: 0,
    };
    a.sync(&mut typing).unwrap();
    assert!(typing.happened > 0, "the copy was looked up");
    let there = text(remote.content(&page(1)).unwrap());
    assert_eq!(there, "theirs", "its new copy is not on the remote yet");
    a.settle(&mut remote);
    let files_there = remote.snapshot();
    let found = |wanted: &str| files_there.values().any(|it| text(it) == wanted);
    assert!(found("theirs") && found("edited here") && found("scratch"));
}
