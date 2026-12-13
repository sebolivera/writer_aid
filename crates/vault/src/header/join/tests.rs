//! The join of format 3 headers: changes made at once all keep their new passphrase, a
//! retired one never comes back, and nothing ever ends with no passphrase.

use std::path::Path;

use proptest::prelude::{ProptestConfig, any, prop_assert, proptest};
use secrecy::SecretString;

use super::{join, rolled_back, same_slots};
use crate::header::Header;
use crate::header::merge::{HeaderMerge, merge_headers};
use crate::{HEADER_FILE, KdfParams, Profile, RecoveryPhrase, Vault, rekey};

const FAST: KdfParams = KdfParams::fast_insecure();

fn pass(text: &str) -> SecretString {
    SecretString::from(text)
}

fn header_of(dir: &Path) -> Vec<u8> {
    std::fs::read(dir.join(HEADER_FILE)).unwrap()
}

/// A format 3 vault opening with "first", in `dir`, and its words.
fn rekeyed(dir: &Path) -> (Vault, RecoveryPhrase) {
    let scratch = tempfile::tempdir().unwrap();
    let (old, _words) =
        Vault::create(scratch.path(), &pass("old"), Profile::Synthetic, FAST).unwrap();
    rekey(&old, dir, &pass("first"), FAST).unwrap()
}

/// Copies of one format 3 header, each changed to its own passphrase.
fn changed(names: &[&str]) -> (tempfile::TempDir, Vec<Vec<u8>>) {
    let dir = tempfile::tempdir().unwrap();
    rekeyed(dir.path());
    let base = header_of(dir.path());
    let mut headers = Vec::new();
    for name in names {
        crate::fsx::write_atomic(&dir.path().join(HEADER_FILE), &base).unwrap();
        let mut vault = Vault::unlock(dir.path(), &pass("first")).unwrap();
        vault.change_passphrase(&pass(name), FAST).unwrap();
        headers.push(header_of(dir.path()));
    }
    (dir, headers)
}

fn opens(dir: &Path, header: &[u8], name: &str) -> bool {
    crate::fsx::write_atomic(&dir.join(HEADER_FILE), header).unwrap();
    Vault::unlock(dir, &pass(name)).is_ok()
}

#[test]
fn two_changes_at_once_keep_both_new_passphrases_and_drop_the_old() {
    let (dir, headers) = changed(&["laptop", "phone"]);
    let HeaderMerge::Both(merged) = merge_headers(&headers[0], &headers[1]).unwrap() else {
        panic!("both changes count");
    };
    assert!(opens(dir.path(), &merged, "laptop"));
    assert!(opens(dir.path(), &merged, "phone"));
    assert!(!opens(dir.path(), &merged, "first"), "the old one is gone");
}

#[test]
fn an_old_header_put_back_is_never_installed() {
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, _words) = rekeyed(dir.path());
    let old = header_of(dir.path());
    vault.change_passphrase(&pass("new"), FAST).unwrap();
    let new = header_of(dir.path());
    let kept = rolled_back(&new, &old).expect("the old one would bring back a slot");
    assert!(opens(dir.path(), &kept, "new"));
    assert!(!opens(dir.path(), &kept, "first"));
    assert_eq!(rolled_back(&old, &new), None, "a real change travels");
    assert_eq!(merge_headers(&new, &old).unwrap(), HeaderMerge::Ours);
}

#[test]
fn a_recovery_then_a_change_retires_every_passphrase_before() {
    let dir = tempfile::tempdir().unwrap();
    let (_vault, words) = rekeyed(dir.path());
    let before = header_of(dir.path());
    let mut vault = Vault::recover(dir.path(), &words, &pass("recovered"), FAST).unwrap();
    vault.change_passphrase(&pass("changed"), FAST).unwrap();
    let after = header_of(dir.path());
    let HeaderMerge::Ours = merge_headers(&after, &before).unwrap() else {
        panic!("nothing of the old header comes back");
    };
    for name in ["first", "recovered"] {
        assert!(!opens(dir.path(), &after, name), "{name}");
    }
    assert!(opens(dir.path(), &after, "changed"));
}

#[test]
fn a_join_is_never_empty() {
    let (_dir, headers) = changed(&["one"]);
    let mut empty = Header::parse(&headers[0]).unwrap();
    let ids = empty.keyslots.iter().map(super::super::Keyslot::id);
    empty.retired.extend(ids.map(crate::hex::Hex));
    let ours = Header::parse(&headers[0]).unwrap();
    assert!(join(&ours, &empty).is_err(), "refused, never written");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]
    #[test]
    fn the_join_is_commutative_associative_and_idempotent(order in any::<[u8; 3]>()) {
        let (_dir, headers) = changed(&["a", "b", "c"]);
        let parsed: Vec<Header> =
            headers.iter().map(|bytes| Header::parse(bytes).unwrap()).collect();
        let pick = |n: u8| &parsed[usize::from(n % 3)];
        let (a, b, c) = (pick(order[0]), pick(order[1]), pick(order[2]));
        let left = join(&join(a, b).unwrap(), c).unwrap();
        let right = join(a, &join(b, c).unwrap()).unwrap();
        prop_assert!(same_slots(&left, &right), "associative");
        prop_assert!(same_slots(&join(a, b).unwrap(), &join(b, a).unwrap()), "commutative");
        prop_assert!(same_slots(&join(a, a).unwrap(), a), "idempotent");
    }
}
