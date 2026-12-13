use std::path::Path;

use secrecy::SecretString;
use wa_domain::PageId;

use super::{DeviceSecret, SEALED_LEN, device_slot, header_stamp, unlock_with_device};
use crate::envelope::ObjectKind;
use crate::error::VaultError;
use crate::header::Profile;
use crate::kdf::KdfParams;
use crate::vault::Vault;

const FAST: KdfParams = KdfParams::fast_insecure();

fn pass(text: &str) -> SecretString {
    SecretString::from(text)
}

fn synthetic(dir: &Path) -> (Vault, crate::recovery::RecoveryPhrase) {
    let first = pass("synthetic passphrase: device slot one");
    Vault::create(dir, &first, Profile::Synthetic, FAST).unwrap()
}

fn refused(dir: &Path, secret: &DeviceSecret, sealed: &[u8]) -> bool {
    matches!(
        unlock_with_device(dir, secret, sealed),
        Err(VaultError::BadSecret)
    )
}

#[test]
fn a_slot_opens_the_same_vault() {
    let dir = tempfile::tempdir().unwrap();
    let (vault, _) = synthetic(dir.path());
    let page = PageId::from_bytes([4; 16]);
    vault
        .write(ObjectKind::Page, &page, b"synthetic text")
        .unwrap();
    let slot = device_slot(&vault).unwrap();
    assert_eq!(slot.sealed.len(), SEALED_LEN);
    assert_eq!(header_stamp(dir.path()).unwrap(), slot.stamp, "fresh");
    let opened = unlock_with_device(dir.path(), &slot.secret, &slot.sealed).unwrap();
    assert_eq!(opened.vault_id(), vault.vault_id());
    let text = opened.read(ObjectKind::Page, &page).unwrap().unwrap();
    assert_eq!(text.as_slice(), b"synthetic text", "same key");
    assert_eq!(format!("{:?}", slot.secret), "DeviceSecret(..)", "redacted");
}

#[test]
fn a_wrong_secret_or_altered_bytes_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (vault, _) = synthetic(dir.path());
    let slot = device_slot(&vault).unwrap();
    let other = device_slot(&vault).unwrap();
    assert_ne!(
        slot.sealed, other.sealed,
        "fresh secret and nonce each time"
    );
    assert!(
        refused(dir.path(), &other.secret, &slot.sealed),
        "wrong secret"
    );
    for index in [0, 30, SEALED_LEN - 1] {
        let mut altered = slot.sealed.clone();
        if let Some(byte) = altered.get_mut(index) {
            *byte ^= 1;
        }
        assert!(refused(dir.path(), &slot.secret, &altered), "byte {index}");
    }
    let short = &slot.sealed[..40];
    assert!(refused(dir.path(), &slot.secret, short), "truncated");
    assert!(DeviceSecret::from_bytes(&[1; 31]).is_err(), "length");
}

#[test]
fn a_new_passphrase_retires_the_slot() {
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, _) = synthetic(dir.path());
    let slot = device_slot(&vault).unwrap();
    vault
        .change_passphrase(&pass("synthetic passphrase: device slot two"), FAST)
        .unwrap();
    assert_ne!(header_stamp(dir.path()).unwrap(), slot.stamp, "stamp moved");
    assert!(refused(dir.path(), &slot.secret, &slot.sealed), "retired");
}

#[test]
fn a_recovery_retires_the_slot() {
    let dir = tempfile::tempdir().unwrap();
    let (vault, phrase) = synthetic(dir.path());
    let slot = device_slot(&vault).unwrap();
    drop(vault);
    let new = pass("synthetic passphrase: after recovery");
    Vault::recover(dir.path(), &phrase, &new, FAST).unwrap();
    assert!(refused(dir.path(), &slot.secret, &slot.sealed), "retired");
}

#[test]
fn a_slot_of_another_vault_is_refused() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let (vault, _) = synthetic(first.path());
    synthetic(second.path());
    let slot = device_slot(&vault).unwrap();
    assert!(
        refused(second.path(), &slot.secret, &slot.sealed),
        "other vault"
    );
}
