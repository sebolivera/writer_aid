//! The folder remote: contract, missing roots, listing, paths, sync-tool conflict files.

use super::FolderRemote;
use crate::encode::content_hash;
use crate::testkit::{self, Replica, page};
use crate::{Expect, Remote, SyncError};
use wa_vault::fsx::write_atomic;

#[test]
fn follows_the_remote_contract() {
    let dir = tempfile::tempdir().unwrap();
    testkit::contract(&mut FolderRemote::new(dir.path()));
}

#[test]
fn a_missing_root_is_reported_and_never_created() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("unplugged");
    let mut remote = FolderRemote::new(&root);
    let results = [
        remote.list().map(|_| ()),
        remote.get("vault.json").map(|_| ()),
        remote.put(&page(1), b"x", &Expect::Absent).map(|_| ()),
        remote.delete(&page(1), "rev"),
    ];
    for result in results {
        assert!(matches!(result, Err(SyncError::Vanished)), "{result:?}");
    }
    assert!(!root.exists(), "not created");
}

#[test]
fn uses_content_hashes_and_skips_hidden_and_deep_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = FolderRemote::new(dir.path());
    let rev = remote.put(&page(1), b"sealed", &Expect::Absent).unwrap();
    assert_eq!(rev, content_hash(b"sealed"), "revision is the content hash");
    for junk in [
        ".stignore",
        "pages/.syncthing.x.tmp",
        "pages/deep/x.wa",
        ".stfolder/x",
    ] {
        write_atomic(&dir.path().join(junk), b"junk").unwrap();
    }
    write_atomic(&dir.path().join("notes.txt"), b"other").unwrap();
    let mut paths: Vec<String> = remote.list().unwrap().into_iter().map(|e| e.path).collect();
    paths.sort();
    assert_eq!(paths, ["notes.txt".to_owned(), page(1)], "listed files");
}

#[test]
fn makes_the_format_folder_inside_the_root_and_lists_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = FolderRemote::new(dir.path());
    let deep = format!("v2/{}", page(1));
    remote.put(&deep, b"sealed", &Expect::Absent).unwrap();
    remote
        .put("v2/vault.json", b"header", &Expect::Absent)
        .unwrap();
    write_atomic(&dir.path().join("v2/pages/deep/x.wa"), b"junk").unwrap();
    let mut paths: Vec<String> = remote.list().unwrap().into_iter().map(|e| e.path).collect();
    paths.sort();
    assert_eq!(paths, [deep, "v2/vault.json".to_owned()], "listed");
}

#[test]
fn refuses_paths_that_leave_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = FolderRemote::new(dir.path());
    for path in [
        "../escape.wa",
        "/etc/passwd",
        "pages//x.wa",
        "pages\\x.wa",
        "",
    ] {
        let refused = remote.put(path, b"x", &Expect::Absent);
        assert!(
            matches!(refused, Err(SyncError::Protocol(_))),
            "{path:?} refused"
        );
    }
}

#[test]
fn turns_syncthing_conflict_files_into_conflict_copies() {
    let dir = tempfile::tempdir().unwrap();
    let shared = dir.path().join("shared");
    std::fs::create_dir_all(&shared).unwrap();
    let mut remote = FolderRemote::new(&shared);
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "ours");
    a.sync(&mut remote).unwrap();
    let shadow = format!("pages/{:026}.sync-conflict-20260102-030405-ABCDEFG.wa", 1);
    write_atomic(&shared.join(&shadow), b"theirs").unwrap();
    a.settle(&mut remote);
    let kept = [(page(1), "theirs".to_owned())];
    assert_eq!(a.kept.versions, kept, "theirs handed over");
    assert!(!shared.join(&shadow).exists(), "conflict file removed");
    assert!(
        a.sync(&mut remote).unwrap().is_empty(),
        "nothing left to do"
    );
}

#[test]
fn notices_vaults_of_other_formats_without_touching_them() {
    use std::os::unix::fs::PermissionsExt as _;
    for header in [
        "vault.json",
        "v1/vault.json",
        "v3/vault.json",
        "v10/vault.json",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(header);
        write_atomic(&file, b"other").unwrap();
        write_atomic(&dir.path().join("v3/pages/x.wa"), b"theirs").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
        let mut ours = crate::Versioned::new(FolderRemote::new(dir.path()));
        let listed = ours.list();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(listed.unwrap(), [], "{header}: nothing of ours");
        assert!(ours.others(), "{header}");
        assert_eq!(std::fs::read(&file).unwrap(), b"other", "{header}");
    }
    let dir = tempfile::tempdir().unwrap();
    write_atomic(&dir.path().join("V2/vault.json"), b"x").unwrap();
    write_atomic(&dir.path().join("vx/vault.json"), b"x").unwrap();
    let mut ours = crate::Versioned::new(FolderRemote::new(dir.path()));
    ours.list().unwrap();
    assert!(!ours.others(), "not a format folder");
}
