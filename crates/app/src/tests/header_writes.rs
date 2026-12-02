//! When `vault.json` cannot be written, the vault opens as before, or is not there at all.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use wa_api::{LockVault, RecoverVault, SessionState, SyncNow};
use wa_vault::HEADER_FILE;

use super::join::{create, unlock};
use super::remote::Cloud;
use super::{Device, PASSPHRASE, files_under};
use crate::fence::Fence;

const FRESH: &str = "a brand new recovery passphrase";

fn writable(folder: &Path, yes: bool) {
    let mode = if yes { 0o700 } else { 0o500 };
    fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn a_create_that_cannot_write_its_header_saves_nothing_and_can_be_repeated() {
    let device = Device::new(Fence::Dev);
    let vault = device.vault_dir();
    fs::create_dir_all(&vault).unwrap();
    writable(&vault, false);
    let refused = create(&device);
    writable(&vault, true);
    assert!(refused.is_err(), "refused");
    assert!(files_under(&vault).is_empty(), "nothing saved");
    assert_eq!(device.state(), SessionState::NoVault, "still no vault");
    create(&device).unwrap();
}

#[test]
fn a_recovery_that_cannot_write_its_header_keeps_the_old_passphrase() {
    let (device, phrase) = Device::created();
    device.ask(&LockVault).unwrap();
    let header = fs::read(device.vault_dir().join(HEADER_FILE)).unwrap();
    writable(&device.vault_dir(), false);
    let refused = device.ask(&RecoverVault {
        phrase,
        new_passphrase: FRESH.to_owned(),
    });
    writable(&device.vault_dir(), true);
    assert!(refused.is_err(), "refused");
    let now = fs::read(device.vault_dir().join(HEADER_FILE)).unwrap();
    assert!(now == header, "untouched");
    unlock(&device, PASSPHRASE).unwrap();
}

#[test]
fn a_synced_header_that_cannot_be_written_arrives_later() {
    let cloud = Cloud::default();
    let (laptop, phrase) = Device::created();
    cloud.link(&laptop).unwrap();
    let phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    laptop
        .ask(&RecoverVault {
            phrase,
            new_passphrase: FRESH.to_owned(),
        })
        .unwrap();
    laptop.manager.lock().live = Some(Box::new(cloud));
    laptop.ask(&SyncNow).unwrap();
    writable(&phone.vault_dir(), false);
    phone.ask(&SyncNow).unwrap();
    writable(&phone.vault_dir(), true);
    unlock(&phone, PASSPHRASE).unwrap();
    phone.ask(&SyncNow).unwrap();
    phone.ask(&LockVault).unwrap();
    unlock(&phone, FRESH).unwrap();
}
