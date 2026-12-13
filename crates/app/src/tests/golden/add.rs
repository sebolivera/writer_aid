//! Adds a fixture written by this version. Run it once per release that changes what is
//! stored: `WA_NEW_GOLDEN=<name> cargo test -p wa-app --lib golden::add -- --ignored`, with
//! `WA_GOLDEN_REAL=1` for a vault of the real profile, `WA_GOLDEN_REKEYS=1` for the place
//! after a re-key (its moved `v2/` included), `=2` for the `v3/` of a vault re-keyed
//! twice. Then pin it in `RELEASED`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::Arc;

use wa_domain::Id;
use wa_vault::{
    HEADER_FILE, HeaderMerge, KdfParams, ObjectKind, Profile, RecoveryPhrase, SecretString, Vault,
    fsx, merge_headers, moved_stub, rekey,
};

use super::super::files_under;
use super::cases::{fill, id};
use super::{Expected, hashes, manifest, root};
use crate::load::Object;
use crate::sync::rekeyed::generation;

const PASSPHRASES: [&str; 2] = [
    "TEST ONLY golden fixture passphrase",
    "TEST ONLY second golden passphrase",
];
const REKEYED: [&str; 2] = [
    "TEST ONLY re-keyed golden passphrase",
    "TEST ONLY second re-keyed golden passphrase",
];
const SECRET: &str = "TEST ONLY sealed secret";

/// A vault opening with both `passphrases`: two keyslots, merged as sync merges them.
fn second_keyslot(mut vault: Vault, passphrases: [&str; 2], kdf: KdfParams) -> Arc<Vault> {
    let [first, second] = passphrases.map(SecretString::from);
    let header = vault.dir().join(HEADER_FILE);
    let one = std::fs::read(&header).unwrap();
    vault.change_passphrase(&second, kdf).unwrap();
    let other = std::fs::read(&header).unwrap();
    let HeaderMerge::Both(merged) = merge_headers(&one, &other).unwrap() else {
        panic!("two different keyslots merge into both");
    };
    fsx::write_atomic(&header, &merged).unwrap();
    Arc::new(Vault::unlock(vault.dir(), &first).unwrap())
}

fn words(phrase: &RecoveryPhrase) -> Vec<String> {
    phrase.words().split(' ').map(str::to_owned).collect()
}

/// Writes the place of a vault re-keyed `rekeys` times from `old`, filled, in `folder`.
/// The vault answered lives in `scratch`.
fn rekeyed(
    old: &Arc<Vault>,
    folder: &Path,
    rekeys: u8,
    (kdf, scratch): (KdfParams, &Path),
) -> (Arc<Vault>, Vec<String>) {
    let (mut vault, mut phrase) = (Arc::clone(old), None);
    for round in 0..rekeys {
        let dir = scratch.join(round.to_string());
        let (new, new_phrase) = rekey(&vault, &dir, &SecretString::from(REKEYED[0]), kdf).unwrap();
        vault = second_keyslot(new, REKEYED, kdf);
        phrase = Some(new_phrase);
    }
    let v3 = folder.join(wa_sync::FORMAT3_DIR);
    let objects = v3.join(generation(vault.vault_id()));
    for (path, bytes) in files_under(vault.dir()) {
        let name = path.strip_prefix(vault.dir()).unwrap();
        let target = if name == Path::new(HEADER_FILE) {
            v3.join(name)
        } else {
            objects.join(name)
        };
        fsx::write_atomic(&target, &bytes).unwrap();
    }
    if rekeys == 1 {
        let stub = moved_stub(old).unwrap();
        fsx::write_atomic(&old.dir().join(HEADER_FILE), &stub).unwrap();
    } else {
        std::fs::remove_dir_all(old.dir()).unwrap();
    }
    (vault, words(&phrase.unwrap()))
}

/// Every record of `vault` by vault path.
fn records(vault: &Vault) -> BTreeMap<String, serde_json::Value> {
    let mut records = BTreeMap::new();
    for kind in ObjectKind::SYNCED {
        for id in vault.list(kind).unwrap() {
            let (inside, file) = Object { kind, id }.parts();
            let plain = vault.read(kind, &Id::<()>::from_bytes(id)).unwrap();
            let record = serde_json::from_slice(&plain.unwrap()).unwrap();
            records.insert(format!("{inside}/{file}"), record);
        }
    }
    records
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
    let kdf = match profile {
        Profile::Real => KdfParams::default(),
        Profile::Synthetic => KdfParams::fast_insecure(),
    };
    let v2 = folder.join(wa_sync::FORMAT_DIR);
    let first = SecretString::from(PASSPHRASES[0]);
    let (created, phrase) = Vault::create(&v2, &first, profile, kdf).unwrap();
    let vault = second_keyslot(created, PASSPHRASES, kdf);
    fill(&vault);
    let scratch = tempfile::tempdir().unwrap();
    let rekeys: u8 = std::env::var("WA_GOLDEN_REKEYS").map_or(0, |it| it.parse().unwrap());
    let (vault, words, passphrases) = if rekeys == 0 {
        (vault, words(&phrase), PASSPHRASES)
    } else {
        let (new, words) = rekeyed(&vault, &folder, rekeys, (kdf, scratch.path()));
        (new, words, REKEYED)
    };
    let sealed = vault.seal(SECRET.as_bytes()).unwrap();
    fsx::write_atomic(&folder.join("secret.sealed"), &sealed).unwrap();
    let records = records(&vault);
    let expected = Expected {
        test_only_passphrases: passphrases.map(str::to_owned).to_vec(),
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
