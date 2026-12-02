//! Adds a fixture written by this version. Run it once per release that changes what is
//! stored: `WA_NEW_GOLDEN=<name> cargo test -p wa-app --lib golden::add -- --ignored`, with
//! `WA_GOLDEN_REAL=1` for a vault of the real profile. Then pin it in `RELEASED`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use wa_domain::Id;
use wa_vault::{
    HEADER_FILE, HeaderMerge, KdfParams, ObjectKind, Profile, SecretString, Vault, fsx,
    merge_headers,
};

use super::cases::{fill, id};
use super::{Expected, hashes, manifest, root};
use crate::load::Object;

const PASSPHRASES: [&str; 2] = [
    "TEST ONLY golden fixture passphrase",
    "TEST ONLY second golden passphrase",
];
const SECRET: &str = "TEST ONLY sealed secret";

/// A vault opening with both test passphrases: two keyslots, merged as sync merges them.
fn two_keyslots(folder: &Path, profile: Profile) -> (Arc<Vault>, Vec<String>) {
    let kdf = match profile {
        Profile::Real => KdfParams::default(),
        Profile::Synthetic => KdfParams::fast_insecure(),
    };
    let [first, second] = PASSPHRASES.map(SecretString::from);
    let (mut vault, words) = Vault::create(folder, &first, profile, kdf).unwrap();
    let header = folder.join(HEADER_FILE);
    let one = std::fs::read(&header).unwrap();
    vault.change_passphrase(&second, kdf).unwrap();
    let other = std::fs::read(&header).unwrap();
    let HeaderMerge::Both(merged) = merge_headers(&one, &other).unwrap() else {
        panic!("two different keyslots merge into both");
    };
    fsx::write_atomic(&header, &merged).unwrap();
    let opened = Vault::unlock(folder, &first).unwrap();
    let words = words.words().split(' ').map(str::to_owned).collect();
    (Arc::new(opened), words)
}

#[test]
#[ignore = "adds a fixture; see the guide"]
fn add() {
    let name = std::env::var("WA_NEW_GOLDEN").unwrap();
    let real = std::env::var("WA_GOLDEN_REAL").is_ok_and(|it| it == "1");
    let profile = if real {
        Profile::Real
    } else {
        Profile::Synthetic
    };
    let folder = root().join(&name);
    assert!(!folder.exists(), "fixtures are only ever added");
    assert_eq!(hashes(), manifest(), "earlier fixtures changed");
    let (vault, words) = two_keyslots(&folder.join(wa_sync::FORMAT_DIR), profile);
    fill(&vault);
    let sealed = vault.seal(SECRET.as_bytes()).unwrap();
    fsx::write_atomic(&folder.join("secret.sealed"), &sealed).unwrap();
    let mut records = BTreeMap::new();
    for kind in ObjectKind::SYNCED {
        for id in vault.list(kind).unwrap() {
            let (inside, file) = Object { kind, id }.parts();
            let plain = vault.read(kind, &Id::<()>::from_bytes(id)).unwrap();
            let record = serde_json::from_slice(&plain.unwrap()).unwrap();
            records.insert(format!("{inside}/{file}"), record);
        }
    }
    let expected = Expected {
        test_only_passphrases: PASSPHRASES.map(str::to_owned).to_vec(),
        test_only_recovery_words: words,
        secret: SECRET.to_owned(),
        edit: id(1).parse().unwrap(),
        records,
    };
    let json = serde_json::to_vec_pretty(&expected).unwrap();
    fsx::write_atomic(&folder.join("expected.json"), &json).unwrap();
    let mut lines = String::new();
    for (file, hash) in hashes() {
        writeln!(lines, "{hash}  {file}").unwrap();
    }
    fsx::write_atomic(&root().join("MANIFEST.sha256"), lines.as_bytes()).unwrap();
}
