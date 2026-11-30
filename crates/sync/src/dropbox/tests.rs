//! Contract tests of [`DropboxRemote`] against the in-process fake server.

use super::api::{LIST_CONTINUE, TOKEN, UPLOAD};
use super::fake::{APP_KEY, Fake};
use super::{DropboxRemote, RefreshToken};
use crate::testkit::{self, Replica, page};
use crate::{Expect, Remote, SyncError};

fn connect(fake: &Fake) -> DropboxRemote<Fake> {
    DropboxRemote::new(
        fake.clone(),
        APP_KEY,
        RefreshToken::new("refresh-0".to_owned()),
    )
}

#[test]
fn follows_the_remote_contract() {
    let fake = Fake::new();
    testkit::contract(&mut connect(&fake));
    let server = fake.server();
    let (_, upload) = server
        .requests
        .iter()
        .find(|(url, _)| url == UPLOAD)
        .unwrap();
    assert_eq!(
        upload["authorization"], "Bearer access-1",
        "bearer token sent"
    );
    assert_eq!(server.grants, 1, "one token for the whole run");
}

#[test]
fn follows_listing_cursors_and_skips_folders() {
    let fake = Fake::new();
    for n in 0..5 {
        fake.server()
            .files
            .insert(format!("/{}", page(n)), (vec![1, 2], format!("r{n}")));
    }
    let entries = connect(&fake).list().unwrap();
    let paths: Vec<String> = entries.iter().map(|entry| entry.path.clone()).collect();
    assert_eq!(
        paths,
        (0..5).map(page).collect::<Vec<_>>(),
        "every file, no folder"
    );
    assert!(entries.iter().all(|entry| entry.size == 2), "sizes");
    let continued = fake
        .server()
        .requests
        .iter()
        .filter(|(url, _)| url == LIST_CONTINUE)
        .count();
    assert_eq!(continued, 2, "three pages of two entries");
}

#[test]
fn refreshes_an_expired_token_once() {
    let fake = Fake::new();
    let mut remote = connect(&fake);
    remote.list().unwrap();
    fake.server().access.clear();
    remote.list().unwrap();
    assert_eq!(fake.server().grants, 2, "refreshed after the 401");
    fake.server().refuse_access = true;
    assert!(
        matches!(remote.list(), Err(SyncError::Auth)),
        "a refused fresh token is auth"
    );
    assert_eq!(fake.server().grants, 3, "refreshed only once more");
    fake.server().refresh = "other".to_owned();
    fake.server().refuse_access = false;
    fake.server().access.clear();
    assert!(
        matches!(remote.list(), Err(SyncError::Auth)),
        "revoked refresh token is auth"
    );
    assert!(
        !format!("{remote:?}").contains("access-"),
        "debug hides tokens"
    );
}

#[test]
fn maps_statuses_to_errors() {
    let fake = Fake::new();
    let mut remote = connect(&fake);
    remote.list().unwrap();
    for (status, offline) in [(429, true), (500, true), (503, true), (400, false)] {
        fake.server().statuses.push_back(status);
        match remote.list() {
            Err(SyncError::Offline(_)) => assert!(offline, "{status} is offline"),
            Err(SyncError::Protocol(_)) => assert!(!offline, "{status} is a protocol error"),
            other => panic!("unexpected {other:?} for {status}"),
        }
    }
    fake.server().statuses.push_back(403);
    assert!(matches!(remote.list(), Err(SyncError::Auth)), "403 is auth");
    fake.server().statuses.push_back(409);
    assert!(
        matches!(remote.list(), Err(SyncError::Offline(_))),
        "too many requests"
    );
}

#[test]
fn escapes_non_ascii_paths_in_header_arguments() {
    let fake = Fake::new();
    let shadow = format!("pages/{:026} (Zoë’s conflicted copy).wa", 1);
    fake.server()
        .files
        .insert(format!("/{shadow}"), (b"theirs".to_vec(), "r1".to_owned()));
    let mut remote = connect(&fake);
    assert_eq!(
        remote.get(&shadow).unwrap(),
        (b"theirs".to_vec(), "r1".to_owned()),
        "found"
    );
    remote.delete(&shadow, "r1").unwrap();
    let created = remote.put(&shadow, b"x", &Expect::Absent).unwrap();
    assert_eq!(
        remote.list().unwrap()[0].rev,
        created,
        "listed under its real name"
    );
}

#[test]
fn syncs_two_devices_through_dropbox() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::new();
    let (mut laptop, mut phone) = (connect(&fake), connect(&fake));
    let mut a = Replica::new(dir.path(), "a");
    let mut b = Replica::new(dir.path(), "b");
    a.write(&page(1), b"chapter one");
    a.write("vault.json", b"header");
    a.sync(&mut laptop).unwrap();
    b.sync(&mut phone).unwrap();
    assert_eq!(b.files(), a.files(), "phone got everything");
    a.write(&page(1), b"laptop edit");
    b.write(&page(1), b"phone edit");
    a.sync(&mut laptop).unwrap();
    let report = b.sync(&mut phone).unwrap();
    assert_eq!(report.conflicts, [page(1)], "both edited");
    assert_eq!(
        b.kept.0,
        [(page(1), b"laptop edit".to_vec())],
        "laptop version kept"
    );
    a.sync(&mut laptop).unwrap();
    assert_eq!(
        a.read(&page(1)).unwrap(),
        b"phone edit",
        "converged on the phone edit"
    );
    let tokens = fake
        .server()
        .requests
        .iter()
        .filter(|(url, _)| url == TOKEN)
        .count();
    assert_eq!(tokens, 2, "one token per device");
}

#[test]
fn listed_paths_ignore_case_changes_made_on_dropbox() {
    let entries = serde_json::from_value(serde_json::json!([
        {".tag": "file", "path_display": "/Pages/ABC.wa", "path_lower": "/pages/abc.wa", "rev": "r1", "size": 3},
        {".tag": "folder", "path_display": "/Pages", "path_lower": "/pages"},
    ]))
    .unwrap();
    let files = super::api::files(entries).unwrap();
    assert_eq!(files.len(), 1, "folders are skipped");
    assert_eq!(files[0].path, "pages/abc.wa", "the lowercase path");
}
