use std::fs;

use wa_domain::{DeviceId, PageId, SnapshotId};

use super::{CANARY, FAST, PASS, pass, read, synthetic, tempdir};
use crate::envelope::ObjectKind;
use crate::error::VaultError;
use crate::header::Profile;
use crate::kdf::KdfParams;
use crate::recovery::RecoveryPhrase;
use crate::vault::Vault;

#[test]
fn recovery_replaces_a_forgotten_passphrase() {
    let dir = tempfile::tempdir().unwrap();
    let (vault, phrase) = synthetic(dir.path());
    let page = PageId::from_bytes([3; 16]);
    vault.write(ObjectKind::Page, &page, CANARY).unwrap();
    let typed = RecoveryPhrase::parse(&phrase.words()).unwrap();
    let recovered = Vault::recover(dir.path(), &typed, &pass("after"), FAST).unwrap();
    assert_eq!(recovered.profile(), Profile::Synthetic, "profile kept");
    assert_eq!(
        read(&recovered, ObjectKind::Page, &page),
        CANARY,
        "same key"
    );
    let old = Vault::unlock(dir.path(), &pass(PASS));
    assert!(
        matches!(old, Err(VaultError::BadSecret)),
        "old passphrase replaced"
    );
    assert_eq!(
        Vault::unlock(dir.path(), &pass("after"))
            .unwrap()
            .vault_id(),
        vault.vault_id(),
        "new"
    );
}

#[test]
fn recovery_rebuilds_a_deleted_header() {
    let dir = tempfile::tempdir().unwrap();
    let (vault, phrase) = synthetic(dir.path());
    let snapshot = SnapshotId::from_bytes([4; 16]);
    vault
        .write(ObjectKind::Snapshot, &snapshot, CANARY)
        .unwrap();
    fs::remove_file(dir.path().join(crate::HEADER_FILE)).unwrap();
    let recovered = Vault::recover(dir.path(), &phrase, &pass("rebuilt"), KdfParams::default());
    let recovered = recovered.unwrap();
    assert_eq!(
        recovered.vault_id(),
        vault.vault_id(),
        "id taken from the objects"
    );
    assert_eq!(
        recovered.profile(),
        Profile::Synthetic,
        "rebuilt headers keep their profile"
    );
    let bytes = recovered
        .read(ObjectKind::Snapshot, &snapshot)
        .unwrap()
        .unwrap();
    assert_eq!(bytes.as_slice(), CANARY, "objects readable");
    let unlocked = Vault::unlock(dir.path(), &pass("rebuilt")).unwrap();
    assert_eq!(
        unlocked.vault_id(),
        vault.vault_id(),
        "the new header unlocks"
    );
}

#[test]
fn recovery_refuses_other_vaults_and_empty_folders() {
    let (dir, other, empty) = (tempdir(), tempdir(), tempdir());
    let (_, phrase) = synthetic(dir.path());
    let (stranger, stranger_phrase) = synthetic(other.path());
    stranger
        .write(ObjectKind::Device, &DeviceId::from_bytes([5; 16]), CANARY)
        .unwrap();
    let wrong = Vault::recover(other.path(), &phrase, &pass("x"), FAST);
    assert!(
        matches!(wrong, Err(VaultError::BadSecret)),
        "key check refuses the phrase"
    );
    fs::remove_file(other.path().join(crate::HEADER_FILE)).unwrap();
    let headerless = Vault::recover(other.path(), &phrase, &pass("x"), FAST);
    assert!(
        matches!(headerless, Err(VaultError::BadSecret)),
        "objects refuse the phrase"
    );
    let nothing = Vault::recover(empty.path(), &stranger_phrase, &pass("x"), FAST);
    assert!(
        matches!(nothing, Err(VaultError::NotFound)),
        "nothing to recover"
    );
}

#[test]
fn reread_header_follows_a_passphrase_changed_elsewhere() {
    let dir = tempdir();
    let (here, _phrase) = synthetic(dir.path());
    let mut there = Vault::unlock(dir.path(), &pass(PASS)).unwrap();
    there
        .change_passphrase(&pass("a new synthetic passphrase"), FAST)
        .unwrap();
    let fresh = here.reread_header().unwrap();
    assert_eq!(fresh.vault_id(), here.vault_id(), "same vault");
    let other = tempdir();
    let _stranger = synthetic(other.path());
    fs::copy(
        other.path().join("vault.json"),
        dir.path().join("vault.json"),
    )
    .unwrap();
    assert!(
        matches!(here.reread_header(), Err(VaultError::BadSecret)),
        "another vault's header is refused"
    );
}
