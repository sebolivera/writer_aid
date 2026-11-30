use std::fs;
use std::path::Path;

use secrecy::SecretString;
use wa_domain::PageId;

use super::Vault;
use crate::envelope::ObjectKind;
use crate::error::VaultError;
use crate::fsx::write_atomic;
use crate::header::Profile;
use crate::kdf::KdfParams;
use crate::recovery::RecoveryPhrase;

mod disk;
mod recovery;

const PASS: &str = "synthetic passphrase: seven ravens over the mill";
const CANARY: &[u8] = b"CANARY-PLAINTEXT-7f3a Call me Ishmael.";
const FAST: KdfParams = KdfParams::fast_insecure();

fn pass(text: &str) -> SecretString {
    SecretString::from(text)
}

fn synthetic(dir: &Path) -> (Vault, RecoveryPhrase) {
    Vault::create(dir, &pass(PASS), Profile::Synthetic, FAST).unwrap()
}

fn read(vault: &Vault, kind: ObjectKind, id: &PageId) -> Vec<u8> {
    vault.read(kind, id).unwrap().unwrap().to_vec()
}

fn tempdir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn objects_round_trip_list_and_delete() {
    let dir = tempfile::tempdir().unwrap();
    let (vault, _) = synthetic(dir.path());
    let page = PageId::from_bytes([1; 16]);
    assert!(
        vault.read(ObjectKind::Page, &page).unwrap().is_none(),
        "nothing written yet"
    );
    vault.write(ObjectKind::Page, &page, CANARY).unwrap();
    assert_eq!(read(&vault, ObjectKind::Page, &page), CANARY, "round trip");
    assert_eq!(
        vault.list(ObjectKind::Page).unwrap(),
        vec![*page.as_bytes()],
        "listed"
    );
    vault.delete(ObjectKind::Page, &page).unwrap();
    vault.delete(ObjectKind::Page, &page).unwrap();
    assert!(
        vault.list(ObjectKind::Page).unwrap().is_empty(),
        "deleted twice, still fine"
    );
    let secret = vault.write(ObjectKind::Secret, &page, CANARY);
    assert!(
        matches!(secret, Err(VaultError::NotStored)),
        "secrets never enter the folder"
    );
}

#[test]
fn unlock_with_passphrase_and_read_header_first() {
    let dir = tempfile::tempdir().unwrap();
    assert!(!Vault::exists(dir.path()), "empty folder");
    let (vault, _) = synthetic(dir.path());
    let page = PageId::from_bytes([2; 16]);
    vault.write(ObjectKind::Page, &page, CANARY).unwrap();
    let id = vault.vault_id();
    drop(vault);
    assert!(Vault::exists(dir.path()), "header written");
    let header = Vault::read_header(dir.path()).unwrap();
    assert_eq!(
        (header.vault_id(), header.profile()),
        (id, Profile::Synthetic),
        "plain header"
    );
    let unlocked = Vault::unlock(dir.path(), &pass(PASS)).unwrap();
    assert_eq!(
        read(&unlocked, ObjectKind::Page, &page),
        CANARY,
        "same key after unlock"
    );
    let wrong = Vault::unlock(dir.path(), &pass("seven ravens"));
    assert!(
        matches!(wrong, Err(VaultError::BadSecret)),
        "wrong passphrase"
    );
    let none = Vault::unlock(&dir.path().join("elsewhere"), &pass(PASS));
    assert!(matches!(none, Err(VaultError::NotFound)), "no vault there");
}

#[test]
fn flipping_the_profile_breaks_unlock() {
    let dir = tempfile::tempdir().unwrap();
    drop(synthetic(dir.path()));
    let path = dir.path().join(crate::HEADER_FILE);
    let text = fs::read_to_string(&path)
        .unwrap()
        .replace("\"synthetic\"", "\"real\"");
    write_atomic(&path, text.as_bytes()).unwrap();
    assert_eq!(
        Vault::read_header(dir.path()).unwrap().profile(),
        Profile::Real,
        "edit parses"
    );
    let unlocked = Vault::unlock(dir.path(), &pass(PASS));
    assert!(
        matches!(unlocked, Err(VaultError::BadSecret)),
        "the fence is authenticated"
    );
}

#[test]
fn real_vaults_refuse_fast_kdf_and_vaults_are_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let weak = Vault::create(dir.path(), &pass(PASS), Profile::Real, FAST);
    assert!(
        matches!(weak, Err(VaultError::KdfSettings)),
        "fast_insecure is for synthetic vaults"
    );
    assert!(!Vault::exists(dir.path()), "nothing written");
    drop(synthetic(dir.path()));
    let again = Vault::create(dir.path(), &pass(PASS), Profile::Synthetic, FAST);
    assert!(
        matches!(again, Err(VaultError::AlreadyExists)),
        "existing vault kept"
    );
}

#[test]
fn change_passphrase_replaces_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, _) = synthetic(dir.path());
    vault.change_passphrase(&pass("new words"), FAST).unwrap();
    let old = Vault::unlock(dir.path(), &pass(PASS));
    assert!(
        matches!(old, Err(VaultError::BadSecret)),
        "old passphrase gone"
    );
    let new = Vault::unlock(dir.path(), &pass("new words")).unwrap();
    assert_eq!(new.vault_id(), vault.vault_id(), "new passphrase works");
}

#[test]
fn concurrent_creates_leave_one_vault_matching_its_phrase() {
    let dir = tempdir();
    let results: Vec<_> = std::thread::scope(|scope| {
        let workers: [_; 4] = std::array::from_fn(|_| {
            scope.spawn(|| Vault::create(dir.path(), &pass(PASS), Profile::Synthetic, FAST))
        });
        workers
            .map(|worker| worker.join().unwrap())
            .into_iter()
            .collect()
    });
    let mut made = results.into_iter().filter_map(Result::ok);
    let (_vault, phrase) = made.next().expect("one create succeeds");
    assert!(made.next().is_none(), "the others are refused");
    let fresh = pass("another synthetic passphrase for this test");
    Vault::recover(dir.path(), &phrase, &fresh, FAST).expect("the phrase opens the vault on disk");
}
