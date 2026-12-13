//! Forgetting a locked vault from the unlock screen: no passphrase, the sync place untouched.

use wa_api::{CheckForget, ConnectFolder, ForgetVault, LockVault, RemoteKind, SessionState};
use wa_workspace::demo_page_id;

use super::join::write;
use super::{Device, files_under};
use crate::fence::Fence;

#[test]
fn a_locked_vault_is_forgotten_without_its_passphrase() {
    let remote = tempfile::tempdir().unwrap();
    let (device, _words) = Device::created();
    let path = remote.path().to_str().unwrap().to_owned();
    device.ask(&ConnectFolder { path }).unwrap();
    write(&device, demo_page_id("s_arrival"), "Not synced yet.");
    device.ask(&LockVault).unwrap();
    assert_eq!(device.state(), SessionState::Locked);
    let check = device.ask(&CheckForget).unwrap();
    assert_eq!(check.remote, RemoteKind::Folder);
    assert_eq!(check.unsynced, 1, "counted from the encrypted files");
    let before = files_under(remote.path());
    let refused = device.ask(&ForgetVault {
        confirm: "forget".to_owned(),
        lose_unsynced: false,
    });
    assert!(refused.is_err(), "the unsynced change needs consent");
    let status = device
        .ask(&ForgetVault {
            confirm: "forget".to_owned(),
            lose_unsynced: true,
        })
        .unwrap();
    assert_eq!(status.state, SessionState::NoVault);
    assert_eq!(
        files_under(remote.path()),
        before,
        "the sync place is untouched"
    );
    let device = device.restart(Fence::Dev);
    assert_eq!(
        device.state(),
        SessionState::NoVault,
        "a restart opens nothing"
    );
}
