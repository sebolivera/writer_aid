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
    testkit::contract(&mut crate::Versioned::new(connect(&fake)));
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
            .insert(format!("/v2/{}", page(n)), (vec![1, 2], format!("r{n}")));
    }
    let entries = connect(&fake).list().unwrap();
    let paths: Vec<String> = entries.iter().map(|entry| entry.path.clone()).collect();
    assert_eq!(
        paths,
        (0..5)
            .map(|n| format!("v2/{}", page(n)))
            .collect::<Vec<_>>(),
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
    fake.server().statuses.push_back(400);
    let refused = remote.get(&page(3));
    assert!(
        matches!(&refused, Err(SyncError::Unreadable { path, reason })
            if *path == page(3) && reason.starts_with("HTTP 400")),
        "a download refused for one file names it and why: {refused:?}"
    );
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
    fake.server().files.insert(
        format!("/v2/{shadow}"),
        (b"theirs".to_vec(), "r1".to_owned()),
    );
    let mut remote = crate::Versioned::new(connect(&fake));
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
    let connected = |server| crate::Versioned::new(connect(server));
    let (mut laptop, mut phone) = (connected(&fake), connected(&fake));
    let mut a = Replica::new(dir.path(), "a");
    let mut b = Replica::joining(dir.path(), "b");
    a.edit(&page(1), "chapter one");
    a.sync(&mut laptop).unwrap();
    b.sync(&mut phone).unwrap();
    assert!(b.files() == a.files(), "phone got everything");
    a.edit(&page(1), "laptop edit");
    b.edit(&page(1), "phone edit");
    a.sync(&mut laptop).unwrap();
    b.settle(&mut phone);
    let kept = [(page(1), "laptop edit".to_owned())];
    assert_eq!(b.kept.versions, kept, "laptop version kept");
    a.settle(&mut laptop);
    assert_eq!(a.text(&page(1)).unwrap(), "phone edit", "converged");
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
        {".tag": "file", "path_lower": "/pages/norev.wa", "size": 3},
        {".tag": "file", "path_display": "/nowhere.wa", "rev": "r2", "size": 3},
    ]))
    .unwrap();
    let files = super::api::files(entries);
    assert_eq!(files.len(), 2, "folders and unplaceable files are skipped");
    assert_eq!(files[0].path, "pages/abc.wa", "the lowercase path");
    assert!(!files[0].unreadable);
    assert_eq!(
        files[1].path, "pages/norev.wa",
        "one bad entry spoils nothing"
    );
    assert!(files[1].unreadable, "and is never taken as missing");
}

#[test]
fn a_format_keeps_to_its_own_folder_of_the_app_folder() {
    let fake = Fake::new();
    fake.server().files.insert(
        "/vault.json".to_owned(),
        (b"format 1".to_vec(), "r0".to_owned()),
    );
    let mut dropbox = connect(&fake);
    let mut ours = crate::Versioned::new(&mut dropbox);
    ours.put(&page(1), b"sealed", &Expect::Absent).unwrap();
    let listed: Vec<String> = ours.list().unwrap().into_iter().map(|e| e.path).collect();
    assert_eq!(listed, [page(1)], "only ours, without the folder");
    assert!(ours.others(), "the older vault is noticed");
    let server = fake.server();
    let stored: Vec<&str> = server.files.keys().map(String::as_str).collect();
    let placed = format!("/v2/{}", page(1));
    assert_eq!(
        stored,
        [placed.as_str(), "/vault.json"],
        "in its folder, the other untouched"
    );
}

#[test]
fn only_this_formats_folder_is_listed_and_other_headers_are_only_looked_for() {
    let fake = Fake::new();
    for (path, there) in [
        ("/vault.json", true),
        ("/pages/x.wa", false),
        ("/V4/vault.json", true),
        ("/V4/pages/y.wa", false),
        ("/v2x/vault.json", false),
        ("/v02/vault.json", false),
        ("/v4/notes/vault.json", false),
    ] {
        fake.server().files.clear();
        fake.server().lists.clear();
        fake.server().probes.clear();
        fake.server()
            .files
            .insert(path.to_owned(), (b"x".to_vec(), "r0".to_owned()));
        let mut ours = crate::Versioned::new(connect(&fake));
        assert_eq!(ours.list().unwrap(), [], "{path}: nothing of ours");
        assert_eq!(ours.others(), there, "{path}");
        let server = fake.server();
        let lists = [
            ("/v2".to_owned(), true),
            ("/v3".to_owned(), true),
            (String::new(), false),
        ];
        assert_eq!(
            server.lists, lists,
            "{path}: our folders, and the root's names"
        );
        let headers = ["/v4/vault.json", "/v5/vault.json"];
        let probed = server
            .probes
            .iter()
            .all(|probe| headers.contains(&probe.as_str()));
        assert!(probed, "{path}: {:?}", server.probes);
    }
}
