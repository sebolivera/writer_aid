//! Golden fixtures: vaults written by earlier releases, which every release must open.
//!
//! Fixtures are only ever added, never changed or removed: see
//! `docs/guides/change-the-vault-format.md`. Their passphrases and words are test-only.
//! Each vault fixture (`format-*`) holds a sync place (`v2/`, or `v3/` after a re-key), its
//! sealed secret and what it must decode to; each export fixture (`export-*`) a plain-text backup
//! every release must import (`export.rs`). The hash of its manifest lines is pinned in
//! [`RELEASED`].

mod add;
mod cases;
mod export;
mod export_meta;
mod open;
mod rekey;
mod relations;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wa_domain::PageId;
use wa_sync::content_hash;
use wa_sync::lineage::Lineage;
use wa_vault::{Format, HEADER_FILE, ObjectKind, Profile, Vault, fsx};

use super::{Device, files_under};
use crate::fence::Fence;
use crate::load::Object;
use crate::sync::rekeyed::generation;

/// Every released fixture, and the SHA-256 of its lines of `MANIFEST.sha256` (each line
/// with its newline, in order). Changing a fixture and its lines needs a change here too.
const RELEASED: [(&str, &str); 11] = [
    (
        "export-1-a",
        "ea55be56baed732301784920c1afaf611d5f0f63f8d34cf7ee163cc7c8406b59",
    ),
    (
        "export-1-b",
        "63c23389aa1b55682c96d87cc1c2fd58f7cd508a08fd18a7023025836aafeacb",
    ),
    (
        "format-2-a",
        "95dc1ad286fd05fa6f10ee8488ae4429581946b750de1bf0ea6947a622c16d21",
    ),
    (
        "format-2-b",
        "7e384ad966974700c8a1ed09c0aa4d73277a1fc97d7104128c59787d8e506d72",
    ),
    (
        "format-2-c",
        "7914a6bbdb942e99863a69e6826ba3b83b79bd4b18861f3a74f26bec78e53cca",
    ),
    (
        "format-2-d",
        "9a84ac88951c57979a76eda2eaa4ad2190de32ff7875919a58b0914eaeb94184",
    ),
    (
        "format-2-e",
        "aa840cee44326b4be8d5fa70d385f2e12f847d47d84445740e041952b3e5e2b8",
    ),
    (
        "format-2-f",
        "a0372474f28fa28afe29c453de2bac2198342777c8a6485de99f5879720a0759",
    ),
    (
        "format-2-moved",
        "ff9aac3b903f662b5b9836cd8d435d61cac0c4fe9b94b31ea8a1c47f4d448b15",
    ),
    (
        "format-2-real",
        "bd867db0a63958fa6adc16a0a501b86a143da026f5ddadd52888fb90ebef62cd",
    ),
    (
        "format-3-a",
        "5b6c925af9f8587e69d0314e693461a2aa4faab749c8a60bf0504fb50a706c5f",
    ),
];

/// What a fixture must decode to, and its test-only secrets.
#[derive(Serialize, Deserialize)]
struct Expected {
    /// Each opens the vault: one keyslot each.
    test_only_passphrases: Vec<String>,
    test_only_recovery_words: Vec<String>,
    /// The text sealed in `secret.sealed`.
    secret: String,
    /// The page to edit.
    edit: PageId,
    /// Every record by vault path, stamp included.
    records: BTreeMap<String, Value>,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden")
}

/// The hash of every fixture file, as the manifest lists them.
fn hashes() -> BTreeMap<String, String> {
    let root = root();
    let files = files_under(&root).into_iter().filter_map(|(path, bytes)| {
        let name = super::slashed(&path, &root);
        name.contains('/').then(|| (name, content_hash(&bytes)))
    });
    files.collect()
}

fn manifest_text() -> String {
    fs::read_to_string(root().join("MANIFEST.sha256")).unwrap()
}

fn manifest() -> BTreeMap<String, String> {
    let text = manifest_text();
    let lines = text.lines().map(|line| {
        let (hash, name) = line.split_once("  ").unwrap();
        (name.to_owned(), hash.to_owned())
    });
    lines.collect()
}

/// The vault fixtures (`format-*`); export fixtures (`export-*`) are plain-text backups.
fn vaults() -> BTreeSet<String> {
    let names = fixtures().into_iter();
    names.filter(|name| name.starts_with("format-")).collect()
}

fn fixtures() -> BTreeSet<String> {
    let names = manifest().into_keys();
    names
        .map(|name| name.split('/').next().unwrap().to_owned())
        .collect()
}

/// Files by path, with their bytes.
type Files = Vec<(PathBuf, Vec<u8>)>;

/// The vault of fixture `name` as a device holds it: its format, and each file by its
/// path in the vault folder. A re-keyed place keeps its objects in `v3/<vault id>/`.
fn local(name: &str) -> (Format, Files) {
    let v3 = root().join(name).join(wa_sync::FORMAT3_DIR);
    let Ok(header) = Vault::read_header(&v3) else {
        let v2 = root().join(name).join(wa_sync::FORMAT_DIR);
        let files = files_under(&v2).into_iter();
        return (
            Format::V2,
            files
                .map(|(path, bytes)| (inside(&path, &v2), bytes))
                .collect(),
        );
    };
    let objects = v3.join(generation(header.vault_id()));
    let mut files: Vec<_> = files_under(&objects)
        .into_iter()
        .map(|(path, bytes)| (inside(&path, &objects), bytes))
        .collect();
    files.push((HEADER_FILE.into(), fs::read(v3.join(HEADER_FILE)).unwrap()));
    (Format::V3, files)
}

fn inside(path: &Path, dir: &Path) -> PathBuf {
    path.strip_prefix(dir).unwrap().to_path_buf()
}

/// Writes the vault of fixture `name` into the folder `dir`.
fn write_local(name: &str, dir: &Path) {
    for (path, bytes) in local(name).1 {
        fsx::write_atomic(&dir.join(path), &bytes).unwrap();
    }
}

/// The fence that opens fixture `name`: a release build for a real vault.
fn fence_for(name: &str) -> Fence {
    let scratch = tempfile::tempdir().unwrap();
    write_local(name, scratch.path());
    match Vault::read_header(scratch.path()).unwrap().profile() {
        Profile::Real => Fence::Release,
        Profile::Synthetic => Fence::Dev,
    }
}

fn expected(name: &str) -> Expected {
    let bytes = fs::read(root().join(name).join("expected.json")).unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

/// A device behind `fence` that holds a copy of fixture `name` as its working copy.
fn copied(name: &str, fence: Fence) -> Device {
    let device = Device::new(fence);
    let format = local(name).0;
    write_local(name, &device.manager.paths.of(format).vault());
    if format == Format::V3 {
        fsx::write_atomic(&device.manager.paths.active_marker(), b"").unwrap();
    }
    device.restart(fence)
}

#[test]
fn fixtures_are_only_ever_added() {
    assert!(!manifest().is_empty(), "there are fixtures");
    assert_eq!(hashes(), manifest(), "changed, removed or not listed");
}

#[test]
fn every_released_fixture_is_pinned_in_code() {
    let text = manifest_text();
    let mut found = BTreeMap::new();
    for name in fixtures() {
        let lines = text
            .lines()
            .filter(|line| line.contains(&format!("  {name}/")));
        let joined = lines.fold(String::new(), |mut all, line| {
            all.push_str(line);
            all.push('\n');
            all
        });
        found.insert(name, content_hash(joined.as_bytes()));
    }
    let pinned = RELEASED.map(|(name, hash)| (name.to_owned(), hash.to_owned()));
    assert_eq!(
        found,
        BTreeMap::from(pinned),
        "a fixture changed, or is not pinned"
    );
}

#[test]
fn copy_ids_are_the_same_on_every_device() {
    let version = Lineage::of(&json!({"text": "Call me Ishmael."}));
    let object = Object {
        kind: ObjectKind::Page,
        id: core::array::from_fn(|n| u8::try_from(n).unwrap()),
    };
    let ids = [0, 1].map(|attempt| object.copy_id::<()>(&version, attempt).unwrap().to_string());
    let pinned = ["20pckwmngxe8d236fb2qfer5hj", "6mkm6kbnt0pg9sd8kmpsasqcmz"];
    assert_eq!(
        ids, pinned,
        "the vector, also computed with Python's hashlib"
    );
}
