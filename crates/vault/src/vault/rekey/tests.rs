use std::fs;
use std::path::Path;

use secrecy::SecretString;
use wa_domain::PageId;

use super::{moved_stub, open_previous, rekey};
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
    let pages = [(1, b"Synthetic chapter one.".to_vec()), (2, vec![7; 5000])];
    for (byte, body) in pages {
        vault.write(ObjectKind::Page, &page(byte), &body).unwrap();
    }
    let device = b"{\"unknown\":true}";
    vault.write(ObjectKind::Device, &page(3), device).unwrap();
    vault
}

fn read(vault: &Vault, kind: ObjectKind, byte: u8) -> Vec<u8> {
    vault.read(kind, &page(byte)).unwrap().unwrap().to_vec()
}

fn file(vault: &Vault, byte: u8) -> std::path::PathBuf {
    vault.dir().join("pages").join(format!("{}.wa", page(byte)))
}

#[test]
fn a_rekey_copies_every_object_under_a_new_key_and_leaves_the_old_vault() {
    let dir = tempfile::tempdir().unwrap();
    let old = written(dir.path());
    let root = dir.path().join("v3");
    let (new, phrase) = rekey(&old, &root, &pass(NEW), FAST).unwrap();
    assert_eq!(new.format(), Format::V3);
    assert_ne!(new.vault_id(), old.vault_id(), "a vault of its own");
    let words = phrase.to_master_key();
    assert_ne!(words.as_bytes(), old.master.as_bytes(), "new words");
    let all = [
        (ObjectKind::Page, 1),
        (ObjectKind::Page, 2),
        (ObjectKind::Device, 3),
    ];
    for (kind, byte) in all {
        assert_eq!(
            read(&new, kind, byte),
            read(&old, kind, byte),
            "copied exactly"
        );
    }
    assert!(
        fs::read(file(&new, 1)).unwrap().starts_with(b"WAV3"),
        "format 3"
    );
    let unlocked = Vault::unlock(&root, &pass(NEW)).unwrap();
    assert_eq!(
        read(&unlocked, ObjectKind::Page, 1),
        b"Synthetic chapter one."
    );
    let refused = Vault::unlock(&root, &pass(OLD));
    assert!(
        matches!(refused, Err(VaultError::BadSecret)),
        "old passphrase"
    );
    let again = Vault::unlock(&dir.path().join("v2"), &pass(OLD)).unwrap();
    assert_eq!(
        read(&again, ObjectKind::Page, 1),
        b"Synthetic chapter one.",
        "kept"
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
    let header = Vault::read_header(&root).unwrap();
    assert!(moved.leads_to(&header), "followed");
    let other = written(&dir.path().join("other"));
    let theirs = Moved::parse(&moved_stub(&other).unwrap()).unwrap();
    assert!(!theirs.leads_to(&header), "another vault's stub");
    assert!(
        Moved::parse(b"{\"format\": 2}").is_none(),
        "a header is no stub"
    );
}

#[test]
fn every_older_generation_stays_readable_and_never_written() {
    let dir = tempfile::tempdir().unwrap();
    let first = written(dir.path());
    let (second, _) = rekey(&first, &dir.path().join("b"), &pass(NEW), FAST).unwrap();
    first
        .write(ObjectKind::Page, &page(9), b"A stale device's late line.")
        .unwrap();
    let (third, _) = rekey(&second, &dir.path().join("c"), &pass(OLD), FAST).unwrap();
    let stale = open_previous(&third, &dir.path().join("v2"), first.vault_id()).unwrap();
    assert_eq!(
        read(&stale, ObjectKind::Page, 9),
        b"A stale device's late line."
    );
    let middle = open_previous(&third, &dir.path().join("b"), second.vault_id()).unwrap();
    assert_eq!(read(&middle, ObjectKind::Page, 2), vec![7; 5000]);
    let write = stale.write(ObjectKind::Page, &page(9), b"x");
    assert!(matches!(write, Err(VaultError::Retired)), "never written");
    let again = rekey(&stale, &dir.path().join("d"), &pass(NEW), FAST);
    assert!(matches!(again, Err(VaultError::Retired)), "nor re-keyed");
    let header = third.header.clone();
    assert!(
        header.follows(first.vault_id(), first.header.key_check()),
        "two back"
    );
    let backwards = open_previous(&first, &dir.path().join("c"), third.vault_id());
    assert!(
        matches!(backwards, Err(VaultError::BadSecret)),
        "never forwards"
    );
}

#[test]
fn a_damaged_object_stops_the_rekey_before_vault_json() {
    let dir = tempfile::tempdir().unwrap();
    let old = written(dir.path());
    let mut bytes = fs::read(file(&old, 2)).unwrap();
    if let Some(last) = bytes.last_mut() {
        *last ^= 1;
    }
    crate::fsx::write_atomic(&file(&old, 2), &bytes).unwrap();
    let root = dir.path().join("v3");
    let stopped = rekey(&old, &root, &pass(NEW), FAST);
    assert!(matches!(stopped, Err(VaultError::Damaged)), "stopped");
    assert!(!Vault::exists(&root), "no vault there");
}

#[test]
fn a_rekey_needs_a_folder_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let old = written(dir.path());
    let own = rekey(&old, &dir.path().join("v2"), &pass(NEW), FAST);
    assert!(matches!(own, Err(VaultError::RekeyPlace)), "never in place");
    let root = dir.path().join("v3");
    rekey(&old, &root, &pass(NEW), FAST).unwrap();
    let twice = rekey(&old, &root, &pass(NEW), FAST);
    assert!(
        matches!(twice, Err(VaultError::AlreadyExists)),
        "never over one"
    );
    assert!(Vault::unlock(&root, &pass(NEW)).is_ok(), "the first stays");
}
