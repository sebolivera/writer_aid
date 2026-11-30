//! Folder sync between two devices, conflicts, refusals and crash recovery.

use std::fs;

use tempfile::TempDir;
use wa_api::{
    ApiError, Binder, ConnectFolder, DisconnectRemote, GetPage, GetSession, LockVault, PageView,
    RecoverVault, RemoteKind, SaveBody, SessionState, SyncNow, SyncPhase, TreeNode, UnlockVault,
    Wiki,
};
use wa_domain::PageId;
use wa_sync::SyncError;
use wa_workspace::demo_page_id;

use super::{Device, PASSPHRASE, contains, files_under};
use crate::error::AppError;
use crate::fence::Fence;
use crate::session::Event;
use crate::sync::failed_phase;

fn connect(device: &Device, remote: &TempDir) -> Result<wa_api::SyncStatus, ApiError> {
    device.ask(&ConnectFolder {
        path: remote.path().to_str().unwrap().to_owned(),
    })
}

fn save(device: &Device, id: PageId, body: &str) {
    device
        .ask(&SaveBody {
            id,
            body: body.to_owned(),
        })
        .unwrap();
}

fn conflict_copy(nodes: &[TreeNode]) -> Option<PageId> {
    nodes.iter().find_map(|node| {
        if node.page.title.ends_with("(conflict copy)") {
            Some(node.page.id)
        } else {
            conflict_copy(&node.children)
        }
    })
}

/// A synced pair: a laptop that created the vault and a phone that joined it.
fn pair(remote: &TempDir) -> (Device, Device) {
    let (laptop, _words) = Device::created();
    let first = connect(&laptop, remote).unwrap();
    assert_eq!(first.phase, SyncPhase::Idle, "uploaded: {first:?}");
    assert_eq!(first.pending, 0, "nothing waits after the first round");
    let phone = Device::new(Fence::Dev);
    connect(&phone, remote).unwrap();
    assert_eq!(phone.state(), SessionState::Locked, "the vault arrived");
    phone
        .ask(&UnlockVault {
            passphrase: PASSPHRASE.to_owned(),
        })
        .unwrap();
    (laptop, phone)
}

/// Both sides of the clash on `id` are on `device`: the phone's in place, the laptop's as a copy.
fn assert_both_sides_kept(device: &Device, id: PageId) {
    let page: PageView = device.ask(&GetPage { id }).unwrap();
    assert_eq!(
        page.page.body, "Version from the phone",
        "the later sync's side won"
    );
    let copy = conflict_copy(&device.ask(&Binder).unwrap()).unwrap();
    let kept = device.ask(&GetPage { id: copy }).unwrap().page;
    assert_eq!(
        kept.body, "Version from the laptop",
        "the other side is kept"
    );
    assert!(kept.meta.tags.iter().any(|tag| tag == "conflict"), "tagged");
}

#[test]
fn two_devices_converge_and_keep_both_sides_of_a_conflict() {
    let remote = tempfile::tempdir().unwrap();
    let (laptop, phone) = pair(&remote);
    let joined = laptop.ask(&Binder).unwrap();
    assert_eq!(joined, phone.ask(&Binder).unwrap(), "joined");
    let id = demo_page_id("s_arrival");
    save(&laptop, id, "Version from the laptop");
    save(&phone, id, "Version from the phone");
    laptop.ask(&SyncNow).unwrap();
    let after = phone.ask(&SyncNow).unwrap();
    assert_eq!(after.conflicts, 1, "one conflict copy: {after:?}");
    assert_eq!(after.phase, SyncPhase::Idle, "{after:?}");
    laptop.ask(&SyncNow).unwrap();
    assert_both_sides_kept(&laptop, id);
    assert_both_sides_kept(&phone, id);
    let binder = laptop.ask(&Binder).unwrap();
    assert_eq!(binder, phone.ask(&Binder).unwrap(), "same binder");
    let wiki = laptop.ask(&Wiki).unwrap();
    assert_eq!(wiki, phone.ask(&Wiki).unwrap(), "same wiki");
    for (path, bytes) in files_under(remote.path()) {
        let plain = contains(&bytes, b"Version from");
        assert!(!plain, "plaintext in {}", path.display());
    }
    let events = phone.events.lock().unwrap();
    let heard = events.iter().any(|event| matches!(event, Event::Sync(_)));
    assert!(heard, "sync events");
}

#[test]
fn a_file_deleted_on_the_remote_leaves_the_workspace() {
    let remote = tempfile::tempdir().unwrap();
    let (_laptop, phone) = pair(&remote);
    let id = demo_page_id("s_lamp");
    let file = remote.path().join("pages").join(format!("{id}.wa"));
    fs::remove_file(file).unwrap();
    phone.ask(&SyncNow).unwrap();
    let gone = phone.ask(&GetPage { id });
    assert!(matches!(gone, Err(ApiError::NotFound)), "{gone:?}");
}

#[test]
fn a_remote_holding_another_vault_is_refused() {
    let remote = tempfile::tempdir().unwrap();
    let (laptop, _words) = Device::created();
    connect(&laptop, &remote).unwrap();
    let (other, _other_words) = Device::created();
    let refused = connect(&other, &remote);
    assert!(matches!(refused, Err(ApiError::Invalid(_))), "{refused:?}");
    assert_eq!(other.ask(&GetSession).unwrap().sync, None, "not connected");
}

#[test]
fn disconnecting_forgets_the_remote() {
    let remote = tempfile::tempdir().unwrap();
    let (laptop, _words) = Device::created();
    let status = connect(&laptop, &remote).unwrap();
    assert_eq!(status.remote, RemoteKind::Folder, "connected");
    assert!(
        laptop.manager.paths.sync_state().is_file(),
        "a sync base exists"
    );
    let after = laptop.ask(&DisconnectRemote).unwrap();
    assert_eq!(after.remote, RemoteKind::None, "disconnected");
    assert!(
        !laptop.manager.paths.sync_state().exists(),
        "its base is gone"
    );
    let idle = laptop.ask(&SyncNow).unwrap();
    assert_eq!(
        idle.remote,
        RemoteKind::None,
        "sync.now without a remote does nothing"
    );
}

#[test]
fn offline_is_a_phase_not_an_error() {
    let offline = AppError::Sync(SyncError::Offline("no network".to_owned()));
    assert_eq!(failed_phase(&offline), SyncPhase::Offline, "offline");
    let auth = failed_phase(&AppError::Sync(SyncError::Auth));
    assert!(
        matches!(auth, SyncPhase::Error(reason) if reason.contains("connect")),
        "auth"
    );
}

#[test]
fn a_passphrase_changed_on_another_device_reaches_the_open_vault() {
    let remote = tempfile::tempdir().unwrap();
    let (laptop, words) = Device::created();
    connect(&laptop, &remote).unwrap();
    let phone = Device::new(Fence::Dev);
    connect(&phone, &remote).unwrap();
    let chosen = "a passphrase chosen on the phone".to_owned();
    let recover = RecoverVault {
        phrase: words,
        new_passphrase: chosen.clone(),
    };
    phone.ask(&recover).unwrap();
    phone.ask(&SyncNow).unwrap();
    laptop.events.lock().unwrap().clear();
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(laptop.state(), SessionState::Unlocked, "still open");
    assert!(!laptop.ask(&Binder).unwrap().is_empty(), "and working");
    let events = laptop.events.lock().unwrap().clone();
    let told = events
        .iter()
        .any(|event| matches!(event, Event::Session(_)));
    assert!(told, "the UI hears about it");
    laptop.ask(&LockVault).unwrap();
    let old = laptop.ask(&UnlockVault {
        passphrase: PASSPHRASE.to_owned(),
    });
    assert!(matches!(old, Err(ApiError::BadSecret)), "{old:?}");
    laptop.ask(&UnlockVault { passphrase: chosen }).unwrap();
}
