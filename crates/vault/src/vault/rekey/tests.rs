use std::fs;
use std::path::Path;

use secrecy::SecretString;
use wa_domain::PageId;

use super::{moved_stub, open_previous, read_rekeyed_header, rekey, unlock_rekeyed};
use crate::envelope::ObjectKind;
use crate::error::VaultError;
use crate::format::Format;
use crate::header::v3::Moved;
use crate::header::{Header, Profile};
use crate::kdf::KdfParams;
use crate::vault::Vault;

const OLD: &str = "synthetic passphrase: the old lighthouse";
const NEW: &str = "synthetic passphrase: the new harbour wall";
const FAST: KdfParams = KdfParams::fast_insecure();

fn pass(text: &str) -> SecretString {
    SecretString::from(text)
}

fn page(byte: u8) -> PageId {
    PageId::from_bytes([byte; 16])
}

/// A format 2 vault in `dir/v2` with two pages and a device state.
fn written(dir: &Path) -> Vault {
    let (vault, _) = Vault::create(&dir.join("v2"), &pass(OLD), Profile::Synthetic, FAST).unwrap();
    vault
        .write(ObjectKind::Page, &page(1), b"Synthetic chapter one.")
        .unwrap();
    vault.write(ObjectKind::Page, &page(2), &[7; 5000]).unwrap();
    vault
        .write(ObjectKind::Device, &page(3), b"{\"unknown\":true}")
        .unwrap();
    vault
}

fn read(vault: &Vault, kind: ObjectKind, byte: u8) -> Vec<u8> {
    vault.read(kind, &page(byte)).unwrap().unwrap().to_vec()
}

#[test]
fn a_rekey_copies_every_object_under_a_new_key_and_leaves_the_old_vault() {
    let dir = tempfile::tempdir().unwrap();
    let old = written(dir.path());
    let root = dir.path().join("v3");
    let (new, phrase) = rekey(&old, &root, &pass(NEW), FAST).unwrap();
    assert_eq!(new.format(), Format::V3);
    assert_ne!(new.vault_id(), old.vault_id(), "a vault of its own");
    assert_ne!(
        phrase.to_master_key().as_bytes(),
        old.master.as_bytes(),
        "new words"
    );
    for (kind, byte) in [
        (ObjectKind::Page, 1),
        (ObjectKind::Page, 2),
        (ObjectKind::Device, 3),
    ] {
        assert_eq!(
            read(&new, kind, byte),
            read(&old, kind, byte),
            "copied exactly"
        );
    }
    let file = new
        .objects_dir
        .join("pages")
        .join(format!("{}.wa", page(1)));
    assert!(fs::read(file).unwrap().starts_with(b"WAV3"), "in format 3");
    let unlocked = unlock_rekeyed(&root, &pass(NEW)).unwrap();
    assert_eq!(
        read(&unlocked, ObjectKind::Page, 1),
        b"Synthetic chapter one."
    );
    assert!(matches!(
        unlock_rekeyed(&root, &pass(OLD)),
        Err(VaultError::BadSecret)
    ));
    let again = Vault::unlock(&dir.path().join("v2"), &pass(OLD)).unwrap();
    assert_eq!(
        read(&again, ObjectKind::Page, 1),
        b"Synthetic chapter one.",
        "old untouched"
    );
}

#[test]
fn the_stub_tells_where_the_vault_went() {
    let dir = tempfile::tempdir().unwrap();
    let old = written(dir.path());
    let root = dir.path().join("v3");
    rekey(&old, &root, &pass(NEW), FAST).unwrap();
    let stub = moved_stub(&old).unwrap();
    assert!(
        matches!(Header::parse(&stub), Err(VaultError::Moved)),
        "never a header"
    );
    let moved = Moved::parse(&stub).unwrap();
    assert_eq!(moved.vault_id(), old.vault_id());
    assert!(
        moved.leads_to(&read_rekeyed_header(&root).unwrap()),
        "followed"
    );
    let other = written(&dir.path().join("other"));
    assert!(
        !Moved::parse(&moved_stub(&other).unwrap())
            .unwrap()
            .leads_to(&read_rekeyed_header(&root).unwrap())
    );
    assert!(
        Moved::parse(b"{\"format\": 2}").is_none(),
        "a header is no stub"
    );
}

#[test]
fn every_older_generation_stays_readable_and_never_written() {
    let dir = tempfile::tempdir().unwrap();
    let first = written(dir.path());
    let root = dir.path().join("v3");
    let (second, _) = rekey(&first, &root, &pass(NEW), FAST).unwrap();
    first
        .write(ObjectKind::Page, &page(9), b"A stale device's late line.")
        .unwrap();
    let (third, _) = rekey(&second, &root, &pass(OLD), FAST).unwrap();
    let stale = open_previous(&third, &dir.path().join("v2"), first.vault_id()).unwrap();
    assert_eq!(
        read(&stale, ObjectKind::Page, 9),
        b"A stale device's late line."
    );
    let middle = open_previous(&third, &root, second.vault_id()).unwrap();
    assert_eq!(read(&middle, ObjectKind::Page, 2), vec![7; 5000]);
    assert!(matches!(
        stale.write(ObjectKind::Page, &page(9), b"x"),
        Err(VaultError::Retired)
    ));
    assert!(matches!(
        rekey(&stale, &root, &pass(NEW), FAST),
        Err(VaultError::Retired)
    ));
    let header = read_rekeyed_header(&root).unwrap();
    assert!(
        header.follows(first.vault_id(), first.header.key_check()),
        "two steps back"
    );
    assert!(matches!(
        open_previous(&first, &root, third.vault_id()),
        Err(VaultError::BadSecret)
    ));
}

#[test]
fn a_damaged_object_stops_the_rekey_before_the_switch() {
    let dir = tempfile::tempdir().unwrap();
    let old = written(dir.path());
    let file = old
        .objects_dir
        .join("pages")
        .join(format!("{}.wa", page(2)));
    let mut bytes = fs::read(&file).unwrap();
    if let Some(last) = bytes.last_mut() {
        *last ^= 1;
    }
    crate::fsx::write_atomic(&file, &bytes).unwrap();
    let root = dir.path().join("v3");
    assert!(matches!(
        rekey(&old, &root, &pass(NEW), FAST),
        Err(VaultError::Damaged)
    ));
    assert!(!Vault::exists(&root), "nothing switched");
}

#[test]
fn of_two_rekeys_of_one_generation_only_the_first_switches() {
    let dir = tempfile::tempdir().unwrap();
    let old = written(dir.path());
    assert!(matches!(
        rekey(&old, &dir.path().join("v2"), &pass(NEW), FAST),
        Err(VaultError::RekeyPlace)
    ));
    let root = dir.path().join("v3");
    let (middle, _) = rekey(&old, &root, &pass(NEW), FAST).unwrap();
    assert!(matches!(
        rekey(&old, &root, &pass(NEW), FAST),
        Err(VaultError::AlreadyExists)
    ));
    rekey(&middle, &root, &pass(OLD), FAST).unwrap();
    assert!(matches!(
        rekey(&middle, &root, &pass(NEW), FAST),
        Err(VaultError::AlreadyExists)
    ));
    assert!(
        unlock_rekeyed(&root, &pass(OLD)).is_ok(),
        "the winner stays"
    );
}
