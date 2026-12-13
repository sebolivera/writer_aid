//! The folder remote: contract, missing roots, listing, paths, sync-tool conflict files.

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

use super::FolderRemote;
use crate::encode::content_hash;
use crate::testkit::{self, Replica, page};
use crate::{Expect, Remote, SyncError, Versioned};
use wa_vault::fsx::write_atomic;

#[test]
fn follows_the_remote_contract() {
    let dir = tempfile::tempdir().unwrap();
    testkit::contract(&mut Versioned::new(FolderRemote::new(dir.path())));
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
    let ours = format!("v2/{}", page(1));
    let rev = remote.put(&ours, b"sealed", &Expect::Absent).unwrap();
    assert_eq!(rev, content_hash(b"sealed"), "revision is the content hash");
    for junk in [
        "v2/.stignore",
        "v2/pages/.syncthing.x.tmp",
        "v2/pages/deep/x.wa",
        "v2/.stfolder/x",
    ] {
        write_atomic(&dir.path().join(junk), b"junk").unwrap();
    }
    write_atomic(&dir.path().join("v2/notes.txt"), b"other").unwrap();
    write_atomic(&dir.path().join("notes.txt"), b"not ours").unwrap();
    let mut paths: Vec<String> = remote.list().unwrap().into_iter().map(|e| e.path).collect();
    paths.sort();
    assert_eq!(paths, ["v2/notes.txt".to_owned(), ours], "listed files");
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
    fs::create_dir_all(&shared).unwrap();
    let mut remote = Versioned::new(FolderRemote::new(&shared));
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "ours");
    a.sync(&mut remote).unwrap();
    let shadow = format!(
        "v2/pages/{:026}.sync-conflict-20260102-030405-ABCDEFG.wa",
        1
    );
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

#[cfg(unix)]
#[test]
fn notices_vaults_of_other_formats_without_touching_them() {
    for header in [
        "vault.json",
        "v1/vault.json",
        "v4/vault.json",
        "V4/vault.json",
        "v10/vault.json",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(header);
        write_atomic(&file, b"other").unwrap();
        write_atomic(&dir.path().join("v4/pages/x.wa"), b"theirs").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        let mut ours = Versioned::new(FolderRemote::new(dir.path()));
        let listed = ours.list();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(listed.unwrap(), [], "{header}: nothing of ours");
        assert!(ours.others(), "{header}");
        assert_eq!(fs::read(&file).unwrap(), b"other", "{header}");
    }
    let dir = tempfile::tempdir().unwrap();
    for not in ["V2", "vx", "v2x", "v02", "v4/v5", "v5/pages"] {
        write_atomic(&dir.path().join(not).join("vault.json"), b"x").unwrap();
    }
    write_atomic(&dir.path().join("v6/elsewhere.json"), b"x").unwrap();
    std::os::unix::fs::symlink(
        dir.path().join("v6/elsewhere.json"),
        dir.path().join("v6/vault.json"),
    )
    .unwrap();
    std::os::unix::fs::symlink(dir.path().join("v5"), dir.path().join("v7")).unwrap();
    let mut ours = Versioned::new(FolderRemote::new(dir.path()));
    ours.list().unwrap();
    assert!(!ours.others(), "not a format folder, or a link");
}

#[cfg(unix)]
#[test]
fn only_this_formats_folder_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_atomic(&root.join("v2/vault.json"), b"ours").unwrap();
    write_atomic(&root.join("vault.json"), b"format 1").unwrap();
    for folder in ["pages", "v4/pages"] {
        write_atomic(&root.join(folder).join("x.wa"), b"theirs").unwrap();
        fs::set_permissions(root.join(folder), fs::Permissions::from_mode(0o000)).unwrap();
    }
    write_atomic(&root.join("v4/vault.json"), b"format 3").unwrap();
    let mut ours = Versioned::new(FolderRemote::new(root));
    let listed = ours.list();
    for folder in ["pages", "v4/pages"] {
        fs::set_permissions(root.join(folder), fs::Permissions::from_mode(0o700)).unwrap();
    }
    let paths: Vec<String> = listed.unwrap().into_iter().map(|e| e.path).collect();
    assert_eq!(
        paths,
        ["vault.json"],
        "ours alone, though theirs cannot be read"
    );
    assert!(ours.others(), "and theirs noticed");
}

#[cfg(unix)]
#[test]
fn a_linked_format_folder_is_refused_and_nothing_changes() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    fs::create_dir_all(elsewhere.path().join("pages")).unwrap();
    write_atomic(&elsewhere.path().join("pages").join(page(1)), b"x").unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), dir.path().join("v2")).unwrap();
    let mut remote = FolderRemote::new(dir.path());
    let ours = format!("v2/{}", page(2));
    let results = [
        remote.list().map(|_| ()),
        remote.get(&ours).map(|_| ()),
        remote.put(&ours, b"y", &Expect::Absent).map(|_| ()),
        remote.delete(&ours, "rev"),
    ];
    for result in results {
        assert!(matches!(result, Err(SyncError::Protocol(_))), "{result:?}");
    }
    assert!(!elsewhere.path().join("pages").join(page(2)).exists());
    assert!(elsewhere.path().join("pages").join(page(1)).exists());
}

#[cfg(unix)]
#[test]
fn a_header_that_cannot_be_looked_at_counts_as_there() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("v4");
    write_atomic(&folder.join("vault.json"), b"format 3").unwrap();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o000)).unwrap();
    let mut ours = Versioned::new(FolderRemote::new(dir.path()));
    let listed = ours.list();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(listed.unwrap(), [], "nothing of ours");
    assert!(ours.others(), "may hide a newer format");
}

#[test]
fn of_racing_creates_exactly_one_wins() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("v3")).unwrap();
    let won: Vec<bool> = std::thread::scope(|scope| {
        let mut racers = Vec::new();
        for n in 0..8_u8 {
            let root = dir.path().to_path_buf();
            racers.push(scope.spawn(move || {
                let mut remote = FolderRemote::new(&root);
                remote.put("v3/vault.json", &[n], &Expect::Absent).is_ok()
            }));
        }
        racers
            .into_iter()
            .map(|racer| racer.join().unwrap())
            .collect()
    });
    assert_eq!(won.iter().filter(|won| **won).count(), 1, "{won:?}");
}
