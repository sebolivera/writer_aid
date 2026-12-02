//! A missing file, folder or header is never taken for a deletion.

use std::fs;

use wa_api::{
    ConnectFolder, DisconnectRemote, GetPage, LockVault, PurgePage, SessionState, SyncNow,
    SyncPhase, SyncProblem, SyncStatus, TakeSnapshot, TrashPage,
};
use wa_vault::HEADER_FILE;
use wa_workspace::demo_page_id;

use super::join::{save, unlock};
use super::remote::Cloud;
use super::{Device, PASSPHRASE, files_under};
use crate::fence::Fence;

fn assert_stopped(status: &SyncStatus) {
    assert!(matches!(status.phase, SyncPhase::Error(_)), "{status:?}");
    let paused = Some(SyncProblem::LocationMissing);
    assert_eq!(status.problem, paused, "typed: {status:?}");
}

fn laptop(cloud: &Cloud) -> Device {
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    laptop
}

#[test]
fn a_wiped_remote_stops_the_round_until_it_is_connected_afresh() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    let here = files_under(&laptop.vault_dir());
    for path in cloud.files().into_keys() {
        cloud.discard(&path);
    }
    assert_stopped(&laptop.ask(&SyncNow).unwrap());
    fs::remove_file(laptop.manager.paths.sync_state()).unwrap();
    assert_stopped(&laptop.ask(&SyncNow).unwrap());
    assert!(
        cloud.link(&laptop).is_err(),
        "relinking is not a fresh start"
    );
    assert!(cloud.files().is_empty(), "nothing uploaded");
    assert!(files_under(&laptop.vault_dir()) == here, "nothing changed");
    laptop.ask(&DisconnectRemote).unwrap();
    assert_eq!(cloud.link(&laptop).unwrap().phase, SyncPhase::Idle);
    assert_eq!(cloud.files().len(), here.len(), "a deliberate upload");
}

#[test]
fn a_lost_remote_header_alone_stops_the_round() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    save(&laptop, "s_lamp", "Not uploaded yet.");
    cloud.discard(HEADER_FILE);
    let (here, there) = (files_under(&laptop.vault_dir()), cloud.files());
    assert_stopped(&laptop.ask(&SyncNow).unwrap());
    assert!(files_under(&laptop.vault_dir()) == here, "local untouched");
    assert!(cloud.files() == there, "remote untouched");
    laptop.ask(&LockVault).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
}

#[test]
fn an_unmounted_or_replaced_folder_stops_the_round() {
    let top = tempfile::tempdir().unwrap();
    let stick = top.path().join("usb");
    fs::create_dir_all(&stick).unwrap();
    let path = stick.to_str().unwrap().to_owned();
    let (laptop, _words) = Device::created();
    laptop.ask(&ConnectFolder { path: path.clone() }).unwrap();
    let here = files_under(&laptop.vault_dir());
    fs::rename(&stick, top.path().join("unplugged")).unwrap();
    assert_stopped(&laptop.ask(&SyncNow).unwrap());
    assert!(!stick.exists(), "the root is never created");
    assert!(laptop.ask(&ConnectFolder { path }).is_err(), "nor here");
    assert!(!stick.exists(), "still not created");
    fs::create_dir_all(&stick).unwrap();
    assert_stopped(&laptop.ask(&SyncNow).unwrap());
    assert!(files_under(&stick).is_empty(), "nothing uploaded");
    assert!(files_under(&laptop.vault_dir()) == here, "nothing changed");
    fs::remove_dir(&stick).unwrap();
    fs::rename(top.path().join("unplugged"), &stick).unwrap();
    let back = laptop.ask(&SyncNow).unwrap();
    assert_eq!((back.phase, back.problem), (SyncPhase::Idle, None), "over");
}

#[test]
fn a_lost_local_header_with_an_old_base_deletes_nothing() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    let (here, there) = (files_under(&laptop.vault_dir()), cloud.files());
    fs::remove_file(laptop.vault_dir().join(HEADER_FILE)).unwrap();
    for path in there.keys().filter(|path| *path != HEADER_FILE) {
        cloud.discard(path);
    }
    let laptop = laptop.restart(Fence::Dev);
    laptop.manager.lock().live = Some(Box::new(cloud.clone()));
    let status = laptop.ask(&SyncNow).unwrap();
    assert_eq!(status.phase, SyncPhase::Idle, "{status:?}");
    assert_eq!(laptop.state(), SessionState::Locked, "the header is back");
    assert_eq!(files_under(&laptop.vault_dir()).len(), here.len(), "kept");
    assert!(cloud.files() == there, "the remote is whole again");
    unlock(&laptop, PASSPHRASE).unwrap();
}

#[test]
fn a_file_missing_on_either_side_is_restored_from_the_other() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    let id = demo_page_id("s_lamp");
    let path = format!("pages/{id}.wa");
    let there = cloud.files();
    cloud.discard(&path);
    laptop.ask(&SyncNow).unwrap();
    assert!(cloud.files() == there, "restored there");
    fs::remove_file(laptop.vault_dir().join(&path)).unwrap();
    laptop.ask(&SyncNow).unwrap();
    assert!(cloud.files() == there, "the remote keeps it");
    assert!(laptop.vault_dir().join(&path).is_file(), "restored here");
    assert!(laptop.ask(&GetPage { id }).is_ok(), "still open");
}

#[test]
fn using_the_app_never_removes_a_vault_file() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    let names = |device: &Device| -> std::collections::BTreeSet<_> {
        let files = files_under(&device.vault_dir());
        files.into_iter().map(|(path, _bytes)| path).collect()
    };
    let before = names(&laptop);
    let id = demo_page_id("s_lamp");
    let label = "before".to_owned();
    laptop.ask(&TakeSnapshot { id, label }).unwrap();
    laptop.ask(&TrashPage { id }).unwrap();
    laptop.ask(&PurgePage { id }).unwrap();
    laptop.ask(&SyncNow).unwrap();
    laptop.ask(&LockVault).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    assert!(names(&laptop).is_superset(&before), "only added or changed");
}
