//! Following a re-key (ADR 0020) through whole apps sharing one remote: the stale device
//! locks, opens only with the new passphrase, moves into `v3/` and gets back what it never
//! sent as copies; an unfinished re-key changes nothing for anyone.

use std::fs;

use secrecy::SecretString;
use wa_api::{GetSession, SessionState, SyncNow, SyncPhase};
use wa_sync::FORMAT3_DIR;
use wa_vault::{Format, HEADER_FILE, KdfParams, Vault, moved_stub, rekey};

use super::Device;
use super::join::{body, save, unlock};
use super::lineage::{PAGE, count, pair, settle};
use super::remote::Cloud;
use crate::fence::Fence;
use crate::sync::rekeyed::generation;
use crate::tests::PASSPHRASE;

/// The passphrase the re-key sets.
pub(super) const NEW: &str = "synthetic passphrase after the re-key";

const UNSENT: &str = "A synthetic line the phone wrote and never sent.";

/// Re-keys `device`'s open vault into the place as the re-keying device will: every
/// object under `v3/<new id>/`, `v3/vault.json`, then the stub in `v2/`. With `switch`
/// false it stops before `v3/vault.json`, as an interrupted re-key does.
pub(super) fn rekey_place(cloud: &Cloud, device: &Device, switch: bool) {
    let staging = tempfile::tempdir().unwrap();
    let root = staging.path().join("v3");
    let mut inner = device.manager.lock();
    let old = inner.session.unlocked_mut().unwrap().vault();
    let new = rekey(
        old,
        &root,
        &SecretString::from(NEW),
        KdfParams::fast_insecure(),
    );
    let (new, _words) = new.unwrap();
    let place = format!("{FORMAT3_DIR}/{}", generation(new.vault_id()));
    for entry in walk(&root) {
        let path = entry
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if path != HEADER_FILE {
            cloud.store_raw(&format!("{place}/{path}"), &fs::read(&entry).unwrap());
        }
    }
    if switch {
        let header = fs::read(root.join(HEADER_FILE)).unwrap();
        cloud.store_raw(&format!("{FORMAT3_DIR}/{HEADER_FILE}"), &header);
        cloud.store("vault.json", &moved_stub(old).unwrap());
    }
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(walk(&path));
        } else {
            files.push(path);
        }
    }
    files
}

/// Sends a sync and puts the remote back, which a lock dropped.
fn sync(device: &Device, cloud: &Cloud) -> wa_api::SyncStatus {
    device.manager.lock().live = Some(Box::new(cloud.clone()));
    device.ask(&SyncNow).unwrap()
}

#[test]
fn a_stale_device_follows_with_the_new_passphrase_and_keeps_what_it_never_sent() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    cloud.cut_after(0);
    save(&phone, PAGE, UNSENT);
    cloud.heal();
    rekey_place(&cloud, &laptop, true);
    let before = cloud.raw();
    let status = phone.ask(&SyncNow).unwrap();
    assert!(matches!(status.phase, SyncPhase::Error(_)), "{status:?}");
    assert_eq!(
        cloud.raw(),
        before,
        "the stale device changed nothing there"
    );
    assert_eq!(phone.state(), SessionState::Locked, "it locked");
    let session = phone.ask(&GetSession).unwrap();
    assert!(session.rekeyed.is_some(), "and says why");
    let old = unlock(&phone, PASSPHRASE).unwrap_err().to_string();
    assert!(old.contains("re-keyed"), "{old}");
    unlock(&phone, NEW).unwrap();
    assert_eq!(phone.manager.paths.active(), Format::V3, "moved");
    for _ in 0..3 {
        sync(&phone, &cloud);
    }
    assert_eq!(
        count(&phone, UNSENT),
        1,
        "its unsent line came back as a copy"
    );
    assert_ne!(body(&phone, PAGE), UNSENT, "next to the synced text");
    let v2 = phone.manager.paths.of(Format::V2).vault();
    assert!(Vault::read_header(&v2).is_ok(), "the old copy stays");
    sync(&laptop, &cloud);
    unlock(&laptop, NEW).unwrap();
    for device in [&laptop, &phone, &laptop] {
        sync(device, &cloud);
    }
    assert_eq!(
        count(&laptop, UNSENT),
        1,
        "the copy reached the other device"
    );
}

#[test]
fn a_crash_while_following_is_taken_up_again() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    cloud.cut_after(0);
    save(&phone, PAGE, UNSENT);
    cloud.heal();
    rekey_place(&cloud, &laptop, true);
    phone.ask(&SyncNow).unwrap();
    let local = phone.manager.paths.of(Format::V3).local();
    fs::create_dir_all(&local).unwrap();
    wa_vault::fsx::write_atomic(&local.join("stale.json"), b"half written").unwrap();
    let phone = phone.restart(Fence::Dev);
    assert_eq!(
        phone.manager.paths.active(),
        Format::V2,
        "not moved before the end"
    );
    unlock(&phone, NEW).unwrap();
    let phone = phone.restart(Fence::Dev);
    assert_eq!(phone.manager.paths.active(), Format::V3, "moved for good");
    unlock(&phone, NEW).unwrap();
    for _ in 0..3 {
        sync(&phone, &cloud);
    }
    assert_eq!(count(&phone, UNSENT), 1, "the import ran after the restart");
}

#[test]
fn an_unfinished_rekey_changes_nothing_for_anyone() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    rekey_place(&cloud, &laptop, false);
    save(&phone, PAGE, "Written while another device re-keys.");
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        let status = device.ask(&SyncNow).unwrap();
        assert_eq!(status.phase, SyncPhase::Idle, "{status:?}");
        assert!(!status.other_versions, "nothing to tell yet");
        assert_eq!(device.state(), SessionState::Unlocked);
        assert!(device.ask(&GetSession).unwrap().rekeyed.is_none());
    }
    assert_eq!(body(&laptop, PAGE), "Written while another device re-keys.");
    let folder = phone.manager.paths.of(Format::V3).vault();
    assert!(!folder.exists(), "nothing staged");
}

#[test]
fn a_new_device_joins_a_rekeyed_vault() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    save(&laptop, PAGE, "Synced before the re-key.");
    settle(&[&laptop, &phone]);
    rekey_place(&cloud, &laptop, true);
    let tablet = Device::new(Fence::Dev);
    cloud.link(&tablet).unwrap();
    assert_eq!(tablet.manager.paths.active(), Format::V3, "joined format 3");
    let old = unlock(&tablet, PASSPHRASE).unwrap_err();
    assert!(matches!(old, wa_api::ApiError::BadSecret), "{old:?}");
    unlock(&tablet, NEW).unwrap();
    sync(&tablet, &cloud);
    assert_eq!(body(&tablet, PAGE), "Synced before the re-key.");
}
