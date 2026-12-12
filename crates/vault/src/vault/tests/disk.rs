use std::fs;
use std::path::{Path, PathBuf};

use wa_domain::PageId;

use super::{CANARY, FAST, PASS, pass, synthetic, tempdir};
use crate::envelope::ObjectKind;
use crate::error::VaultError;
use crate::fsx::write_atomic;
use crate::hex;

fn object_file(dir: &Path, folder: &str, id: &PageId) -> PathBuf {
    dir.join(folder).join(format!("{id}.wa"))
}

#[test]
fn moved_or_foreign_files_fail_closed() {
    let (dir, other) = (tempdir(), tempdir());
    let (vault, _) = synthetic(dir.path());
    let (stranger, _) = synthetic(other.path());
    let (first, second) = (PageId::from_bytes([6; 16]), PageId::from_bytes([7; 16]));
    vault.write(ObjectKind::Page, &first, CANARY).unwrap();
    stranger.write(ObjectKind::Page, &second, CANARY).unwrap();
    let source = object_file(dir.path(), "pages", &first);
    fs::copy(&source, object_file(dir.path(), "pages", &second)).unwrap();
    let renamed = vault.read(ObjectKind::Page, &second);
    assert!(
        matches!(renamed, Err(VaultError::Damaged)),
        "a renamed file is refused"
    );
    fs::create_dir_all(dir.path().join("snapshots")).unwrap();
    fs::copy(&source, object_file(dir.path(), "snapshots", &first)).unwrap();
    let rekinded = vault.read(ObjectKind::Snapshot, &first);
    assert!(
        matches!(rekinded, Err(VaultError::Damaged)),
        "a page is not a snapshot"
    );
    let foreign = object_file(other.path(), "pages", &second);
    fs::copy(foreign, object_file(dir.path(), "pages", &second)).unwrap();
    let alien = vault.read(ObjectKind::Page, &second);
    assert!(
        matches!(alien, Err(VaultError::Damaged)),
        "a file from another vault is refused"
    );
}

#[test]
fn secrets_seal_and_open() {
    let (dir, other) = (tempdir(), tempdir());
    let (vault, _) = synthetic(dir.path());
    let (stranger, _) = synthetic(other.path());
    let sealed = vault.seal(CANARY).unwrap();
    assert_eq!(
        vault.open(&sealed).unwrap().as_slice(),
        CANARY,
        "round trip"
    );
    assert!(
        matches!(stranger.open(&sealed), Err(VaultError::Damaged)),
        "other vault"
    );
    let page = PageId::from_bytes([8; 16]);
    vault.write(ObjectKind::Page, &page, CANARY).unwrap();
    let page_bytes = fs::read(object_file(dir.path(), "pages", &page)).unwrap();
    assert!(
        matches!(vault.open(&page_bytes), Err(VaultError::Damaged)),
        "a page is no secret"
    );
}

#[test]
fn no_secret_or_plaintext_reaches_the_disk() {
    let dir = tempdir();
    let (mut vault, phrase) = synthetic(dir.path());
    for (kind, byte) in [
        (ObjectKind::Page, 1),
        (ObjectKind::Snapshot, 2),
        (ObjectKind::Device, 3),
        (ObjectKind::Relation, 4),
    ] {
        vault
            .write(kind, &PageId::from_bytes([byte; 16]), CANARY)
            .unwrap();
    }
    write_atomic(
        &dir.path().join("token.sealed"),
        &vault.seal(CANARY).unwrap(),
    )
    .unwrap();
    vault
        .change_passphrase(&pass("second synthetic passphrase"), FAST)
        .unwrap();
    let (words, key_hex) = (phrase.words(), hex::encode(vault.master.as_bytes()));
    let secrets: [&[u8]; 6] = [
        CANARY,
        PASS.as_bytes(),
        b"second synthetic passphrase",
        words.as_bytes(),
        vault.master.as_bytes(),
        key_hex.as_bytes(),
    ];
    let files = files_under(dir.path());
    assert_eq!(files.len(), 6, "header, four objects and the sealed token");
    for file in files {
        let bytes = fs::read(&file).unwrap();
        for secret in secrets {
            let leaked = bytes.windows(secret.len()).any(|window| window == secret);
            assert!(!leaked, "{} contains a secret", file.display());
        }
    }
    assert!(
        !format!("{vault:?}").contains(&key_hex),
        "Debug hides the key"
    );
}

fn files_under(root: &Path) -> Vec<PathBuf> {
    let (mut files, mut folders) = (Vec::new(), vec![root.to_path_buf()]);
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files
}
