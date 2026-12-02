//! Joining an existing vault from a second device: what is refused, and the way through.

use wa_api::{
    ApiError, Binder, ConnectFolder, CreateVault, DisconnectRemote, GetPage, GetSession, LockVault,
    RemoteKind, SaveBody, SessionState, SyncNow, SyncPhase, UnlockVault,
};
use wa_domain::PageId;
use wa_workspace::demo_page_id;

use super::remote::{Cloud, TOKEN};
use super::{Device, PASSPHRASE, contains, files_under};
use crate::error::AppError;
use crate::fence::Fence;

/// Unlocks with `passphrase`.
pub(super) fn unlock(device: &Device, passphrase: &str) -> Result<(), ApiError> {
    device.ask(&UnlockVault {
        passphrase: passphrase.to_owned(),
    })
}

/// Creates a vault.
pub(super) fn create(device: &Device) -> Result<(), ApiError> {
    let passphrase = PASSPHRASE.to_owned();
    device.ask(&CreateVault { passphrase }).map(|_created| ())
}

/// Replaces the body of the demo page `page`.
pub(super) fn save(device: &Device, page: &str, body: &str) {
    write(device, demo_page_id(page), body);
}

/// Replaces the body of a page, as a writer who sees what it holds now.
pub(crate) fn write(device: &Device, id: PageId, body: &str) {
    let base = device.ask(&GetPage { id }).unwrap().page.body;
    let body = body.to_owned();
    device.ask(&SaveBody { id, body, base }).unwrap();
}

/// The body of the demo page `page`.
pub(super) fn body(device: &Device, page: &str) -> String {
    let id = demo_page_id(page);
    device.ask(&GetPage { id }).unwrap().page.body
}

/// Whether `device` is as if it had never connected.
fn assert_nothing_saved(device: &Device) {
    let paths = &device.manager.paths;
    for file in [
        paths.remote(),
        paths.sync_state(),
        paths.dropbox_secret(),
        paths.join_marker(),
    ] {
        assert!(!file.exists(), "{} was written", file.display());
    }
    assert!(!paths.vault().exists(), "nothing downloaded");
    let inner = device.manager.lock();
    assert!(
        inner.token.is_none() && inner.live.is_none(),
        "nothing kept"
    );
    assert_eq!(inner.remote.kind, RemoteKind::None, "not connected");
}

/// The sealed token of an open vault, read back from disk.
fn sealed_token(device: &Device) -> String {
    let mut inner = device.manager.lock();
    let unlocked = inner.session.unlocked_mut().unwrap();
    let sealed = std::fs::read(device.manager.paths.dropbox_secret()).unwrap();
    let plain = unlocked.vault().open(&sealed).unwrap();
    String::from_utf8(plain.to_vec()).unwrap()
}

/// Locking drops the token and the remote; unlocking opens the sealed token again.
fn assert_lock_keeps_the_token_sealed(device: &Device) {
    for (path, bytes) in files_under(device.dir.path()) {
        let plain = contains(&bytes, TOKEN.as_bytes());
        assert!(!plain, "token in {}", path.display());
    }
    device.ask(&LockVault).unwrap();
    let inner = device.manager.lock();
    assert!(
        inner.token.is_none() && inner.live.is_none(),
        "dropped at lock"
    );
    drop(inner);
    unlock(device, PASSPHRASE).unwrap();
    assert!(device.manager.lock().token.is_some(), "opened again");
}

#[test]
fn a_remote_without_a_usable_vault_is_refused_and_nothing_is_saved() {
    let cloud = Cloud::default();
    let phone = Device::new(Fence::Dev);
    let empty = cloud.link(&phone).unwrap_err();
    assert!(empty.to_string().contains("no vault there yet"), "{empty}");
    assert_nothing_saved(&phone);
    cloud.store("vault.json", b"{\"not\": \"a header\"}");
    let damaged = cloud.link(&phone).unwrap_err();
    assert!(damaged.to_string().contains("damaged"), "{damaged}");
    assert_nothing_saved(&phone);
    cloud.cut_after(0);
    let offline = cloud.link(&phone).unwrap_err();
    assert!(matches!(offline, AppError::Sync(_)), "{offline}");
    assert_nothing_saved(&phone);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().to_str().unwrap().to_owned();
    let refused = phone.ask(&ConnectFolder { path });
    assert!(matches!(refused, Err(ApiError::Invalid(_))), "{refused:?}");
    assert_nothing_saved(&phone);
    create(&phone).unwrap();
}

#[test]
fn a_vault_of_the_other_build_profile_is_refused_before_anything_is_saved() {
    let cloud = Cloud::default();
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    let phone = Device::new(Fence::Release);
    let refused = cloud.link(&phone).unwrap_err();
    assert!(
        matches!(refused, AppError::Api(ApiError::Unsupported(_))),
        "{refused}"
    );
    assert_nothing_saved(&phone);
}

#[test]
fn a_second_device_joins_unlocks_and_writes_back() {
    let cloud = Cloud::default();
    let (laptop, _words) = Device::created();
    save(&laptop, "s_lamp", "Written on the laptop.");
    cloud.link(&laptop).unwrap();
    let phone = Device::new(Fence::Dev);
    let joined = cloud.link(&phone).unwrap();
    assert_eq!(joined.phase, SyncPhase::Idle, "{joined:?}");
    assert_eq!(phone.state(), SessionState::Locked, "the vault arrived");
    assert_eq!(sealed_on_disk(&phone), None, "no key to seal it with yet");
    let wrong = unlock(&phone, "not the passphrase at all");
    assert!(matches!(wrong, Err(ApiError::BadSecret)), "{wrong:?}");
    assert_eq!(sealed_on_disk(&phone), None, "still not sealed");
    unlock(&phone, PASSPHRASE).unwrap();
    assert!(!phone.manager.paths.join_marker().exists(), "join is over");
    assert_eq!(sealed_token(&phone), TOKEN, "sealed");
    assert_eq!(
        laptop.ask(&Binder).unwrap(),
        phone.ask(&Binder).unwrap(),
        "same pages"
    );
    assert_eq!(
        body(&phone, "s_lamp"),
        "Written on the laptop.",
        "same text"
    );
    save(&phone, "s_lamp", "Continued on the phone.");
    let sent = phone.ask(&SyncNow).unwrap();
    assert_eq!((sent.phase, sent.pending), (SyncPhase::Idle, 0), "sent");
    assert_eq!(laptop.ask(&SyncNow).unwrap().conflicts, 0, "no conflict");
    assert_eq!(body(&laptop, "s_lamp"), "Continued on the phone.", "back");
    assert_lock_keeps_the_token_sealed(&phone);
}

fn sealed_on_disk(device: &Device) -> Option<Vec<u8>> {
    std::fs::read(device.manager.paths.dropbox_secret()).ok()
}

#[test]
fn dying_between_join_and_unlock_asks_to_connect_dropbox_again() {
    for proven in [true, false] {
        let cloud = Cloud::default();
        let (laptop, _words) = Device::created();
        cloud.link(&laptop).unwrap();
        let phone = Device::new(Fence::Dev);
        cloud.link(&phone).unwrap();
        let phone = phone.restart(Fence::Dev);
        unlock(&phone, PASSPHRASE).unwrap();
        let status = phone.ask(&GetSession).unwrap().sync.unwrap();
        assert!(
            matches!(&status.phase, SyncPhase::Error(why) if why.contains("connected again")),
            "{status:?}"
        );
        save(&phone, "s_lamp", "Written while Dropbox was unlinked.");
        let before = cloud.files().len();
        let again = if proven {
            cloud.link(&phone).unwrap()
        } else {
            cloud.link_unverified(&phone).unwrap()
        };
        assert_eq!(again.phase, SyncPhase::Idle, "{again:?}");
        assert_eq!(again.conflicts, 0, "ours is built on theirs, base or not");
        assert_eq!(sealed_token(&phone), TOKEN, "sealed now");
        assert!(cloud.files().len() >= before, "nothing was deleted");
        laptop.ask(&SyncNow).unwrap();
        let text = body(&laptop, "s_lamp");
        assert_eq!(text, "Written while Dropbox was unlinked.", "arrives");
    }
}

#[test]
fn files_of_another_vault_are_kept_and_never_mixed_in() {
    let cloud = Cloud::default();
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    let (other, _other_words) = Device::created();
    std::fs::remove_file(other.vault_dir().join("vault.json")).unwrap();
    let other = other.restart(Fence::Dev);
    let (here, there) = (files_under(&other.vault_dir()), cloud.files());
    let refused = cloud.link(&other).unwrap_err();
    assert!(refused.to_string().contains("another vault"), "{refused}");
    let blocked = create(&other);
    assert!(
        matches!(&blocked, Err(ApiError::Invalid(why)) if why.contains("24 words")),
        "{blocked:?}"
    );
    other.ask(&DisconnectRemote).unwrap();
    assert_eq!(files_under(&other.vault_dir()), here, "kept");
    assert_eq!(cloud.files(), there, "nothing uploaded");
}

#[test]
fn a_create_and_a_join_at_the_same_time_never_mix() {
    let cloud = Cloud::default();
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    let there = cloud.files();
    for _ in 0..8 {
        let device = Device::new(Fence::Dev);
        let (made, joined) = std::thread::scope(|scope| {
            let making = scope.spawn(|| create(&device).is_ok());
            let joining = scope.spawn(|| cloud.link(&device).is_ok());
            (making.join().unwrap(), joining.join().unwrap())
        });
        assert!(made != joined, "exactly one wins: {made} {joined}");
        assert_eq!(cloud.files(), there, "the remote is untouched");
        if joined {
            assert_eq!(device.state(), SessionState::Locked, "joined");
        }
    }
}
