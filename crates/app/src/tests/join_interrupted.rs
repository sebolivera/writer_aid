//! Joins cut short: going on, restarting and linking again, disconnecting.

use wa_api::{
    ApiError, Binder, DisconnectRemote, GetSession, RemoteKind, SessionState, SyncNow, SyncPhase,
};
use wa_vault::HEADER_FILE;

use super::join::{body, create, save, unlock};
use super::remote::Cloud;
use super::{Device, PASSPHRASE, files_under};
use crate::fence::Fence;

/// Calls a join makes before its first download: the check, the round's check, the listing.
const BEFORE_FILES: usize = 3;

/// A laptop synced to `cloud`.
fn laptop(cloud: &Cloud) -> Device {
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    laptop
}

/// A device whose join stopped after `calls` remote calls; the remote works again.
fn cut_short(cloud: &Cloud, calls: usize) -> Device {
    let phone = Device::new(Fence::Dev);
    cloud.cut_after(calls);
    let status = cloud.link(&phone).unwrap();
    cloud.heal();
    assert_eq!(status.phase, SyncPhase::Offline, "cut after {calls} calls");
    assert_eq!(phone.state(), SessionState::NoVault, "no vault yet");
    assert!(!phone.vault_dir().join(HEADER_FILE).exists(), "header last");
    let refused = create(&phone);
    assert!(matches!(refused, Err(ApiError::Invalid(_))), "{refused:?}");
    phone
}

/// The joined `phone` opens, equals `laptop`, and made no copies.
fn assert_joined(phone: &Device, laptop: &Device) {
    assert_eq!(phone.state(), SessionState::Locked, "joined");
    unlock(phone, PASSPHRASE).unwrap();
    let status = phone.ask(&SyncNow).unwrap();
    assert_eq!(
        (status.phase, status.conflicts),
        (SyncPhase::Idle, 0),
        "clean"
    );
    let binder = laptop.ask(&Binder).unwrap();
    assert_eq!(phone.ask(&Binder).unwrap(), binder, "same pages");
}

/// Every point worth cutting at, from before the first file to just before the header.
fn cuts(cloud: &Cloud) -> Vec<usize> {
    let files = cloud.files().len();
    let last = BEFORE_FILES + files - 1;
    vec![1, 2, BEFORE_FILES, BEFORE_FILES + 1, files / 2, last]
}

#[test]
fn a_cut_join_goes_on_with_sync_now() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    let there = cloud.files();
    for calls in cuts(&cloud) {
        let phone = cut_short(&cloud, calls);
        phone.ask(&SyncNow).unwrap();
        assert_eq!(cloud.files(), there, "nothing sent or deleted: {calls}");
        assert_joined(&phone, &laptop);
        assert_eq!(cloud.files(), there, "nor after unlocking: {calls}");
    }
}

#[test]
fn a_cut_join_survives_a_restart_and_linking_again() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    let there = cloud.files();
    for calls in cuts(&cloud) {
        let phone = cut_short(&cloud, calls).restart(Fence::Dev);
        let status = phone.ask(&GetSession).unwrap().sync.unwrap();
        assert!(matches!(status.phase, SyncPhase::Error(_)), "{status:?}");
        let stuck = phone.ask(&SyncNow).unwrap();
        assert!(matches!(stuck.phase, SyncPhase::Error(_)), "{stuck:?}");
        assert!(create(&phone).is_err(), "still joining after a restart");
        cloud.link(&phone).unwrap();
        assert_eq!(cloud.files(), there, "nothing sent or deleted: {calls}");
        assert!(!phone.manager.paths.kept().exists(), "nothing set aside");
        assert_joined(&phone, &laptop);
        assert_eq!(cloud.files(), there, "nor after unlocking: {calls}");
    }
}

#[test]
fn pages_edited_elsewhere_during_the_pause_arrive_without_conflict_copies() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    let last = BEFORE_FILES + cloud.files().len() - 1;
    for relink in [false, true] {
        let mut phone = cut_short(&cloud, last);
        let text = format!("Edited during the pause, relink: {relink}");
        save(&laptop, "s_lamp", &text);
        laptop.ask(&SyncNow).unwrap();
        let there = cloud.files();
        if relink {
            phone = phone.restart(Fence::Dev);
            cloud.link(&phone).unwrap();
        } else {
            phone.ask(&SyncNow).unwrap();
        }
        assert!(cloud.files() == there, "the newer page was not replaced");
        assert_joined(&phone, &laptop);
        assert_eq!(body(&phone, "s_lamp"), text, "the newer text");
        let kept = phone.manager.paths.kept();
        let left = kept.exists() && !files_under(&kept).is_empty();
        assert!(!left, "nothing is left aside");
        assert!(cloud.files() == there, "nothing sent back");
    }
}

#[test]
fn an_older_download_set_aside_by_a_relink_needs_no_copy() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    let last = BEFORE_FILES + cloud.files().len() - 1;
    let phone = cut_short(&cloud, last);
    save(&laptop, "s_lamp", "Edited during the pause.");
    laptop.ask(&SyncNow).unwrap();
    let there = cloud.files();
    cloud.link_unverified(&phone).unwrap();
    assert!(cloud.files() == there, "the newer page was not replaced");
    assert_eq!(files_under(&phone.manager.paths.kept()).len(), 1, "aside");
    unlock(&phone, PASSPHRASE).unwrap();
    assert!(files_under(&phone.manager.paths.kept()).is_empty(), "taken");
    let status = phone.ask(&SyncNow).unwrap();
    assert_eq!(status.conflicts, 0, "the newer page is built on it");
    assert_eq!(body(&phone, "s_lamp"), "Edited during the pause.");
}

#[test]
fn disconnecting_keeps_every_file_and_the_join_can_start_over() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    let phone = cut_short(&cloud, BEFORE_FILES + 4);
    let here = files_under(&phone.vault_dir());
    assert_eq!(here.len(), 4, "four files arrived");
    let off = phone.ask(&DisconnectRemote).unwrap();
    assert_eq!(off.remote, RemoteKind::None, "disconnected");
    assert!(phone.manager.lock().token.is_none(), "token forgotten");
    assert_eq!(files_under(&phone.vault_dir()), here, "files kept");
    let refused = create(&phone);
    assert!(
        matches!(&refused, Err(ApiError::Invalid(why)) if why.contains("24 words")),
        "{refused:?}"
    );
    cloud.link(&phone).unwrap();
    assert_joined(&phone, &laptop);
    let fresh = cut_short(&cloud, 2);
    fresh.ask(&DisconnectRemote).unwrap();
    create(&fresh).unwrap();
}

#[test]
fn a_remote_that_lost_its_vault_receives_nothing_from_a_cut_join() {
    let cloud = Cloud::default();
    let _laptop = laptop(&cloud);
    let phone = cut_short(&cloud, BEFORE_FILES + 4);
    for path in cloud.files().into_keys() {
        cloud.discard(&path);
    }
    let status = phone.ask(&SyncNow).unwrap();
    assert!(
        matches!(&status.phase, SyncPhase::Error(why) if why.starts_with("there is no vault")),
        "{status:?}"
    );
    assert!(cloud.files().is_empty(), "nothing uploaded");
    assert_eq!(files_under(&phone.vault_dir()).len(), 4, "nothing deleted");
}

#[test]
fn a_header_that_lands_before_every_page_still_converges() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    let whole = cloud.files();
    let late: Vec<_> = whole
        .iter()
        .filter(|(path, _)| path.starts_with("pages/"))
        .step_by(3)
        .collect();
    for (path, _) in &late {
        cloud.discard(path);
    }
    let phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    phone.ask(&SyncNow).unwrap();
    assert_eq!(cloud.files().len(), whole.len() - late.len(), "none added");
    for (path, bytes) in &late {
        cloud.store(path, bytes);
    }
    let status = phone.ask(&SyncNow).unwrap();
    assert_eq!(status.conflicts, 0, "{status:?}");
    assert_eq!(cloud.files(), whole, "nothing lost or added");
    let binder = laptop.ask(&Binder).unwrap();
    assert_eq!(phone.ask(&Binder).unwrap(), binder, "complete");
}

#[test]
fn a_lost_header_comes_back_and_unsynced_edits_survive() {
    let cloud = Cloud::default();
    let laptop = laptop(&cloud);
    let phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    save(&phone, "s_lamp", "Unsynced on the phone.");
    save(&laptop, "s_lamp", "Synced from the laptop.");
    laptop.ask(&SyncNow).unwrap();
    std::fs::remove_file(phone.vault_dir().join(HEADER_FILE)).unwrap();
    let phone = phone.restart(Fence::Dev);
    assert_eq!(phone.state(), SessionState::NoVault, "the header is gone");
    phone.manager.lock().live = Some(Box::new(cloud.clone()));
    let there = cloud.files();
    phone.ask(&SyncNow).unwrap();
    assert_eq!(
        cloud.files(),
        there,
        "the remote keeps its header and pages"
    );
    assert_eq!(phone.state(), SessionState::Locked, "the header is back");
    phone.manager.lock().live = None;
    unlock(&phone, PASSPHRASE).unwrap();
    assert_eq!(body(&phone, "s_lamp"), "Unsynced on the phone.", "kept");
    let status = cloud.link(&phone).unwrap();
    assert_eq!(status.conflicts, 1, "the other side is a conflict copy");
}
