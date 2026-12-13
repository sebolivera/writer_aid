//! Every fixture re-keys (ADR 0020): the new vault holds exactly what the old one did, and
//! still opens what the old key sealed, while the old folder stays as it was.

use std::fs;

use wa_vault::{KdfParams, Profile, SecretString, Vault, open_previous, rekey};

use super::super::files_under;
use super::open::assert_records;
use super::{expected, root, vaults, write_local};

#[test]
fn every_fixture_rekeys_whole_and_keeps_opening_what_the_old_key_sealed() {
    for name in vaults() {
        let expected = expected(&name);
        let scratch = tempfile::tempdir().unwrap();
        let (dir, new_dir) = (scratch.path().join("old"), scratch.path().join("new"));
        write_local(&name, &dir);
        let before = files_under(&dir);
        let passphrase = SecretString::from(expected.test_only_passphrases[0].clone());
        let old = Vault::unlock(&dir, &passphrase).unwrap();
        let kdf = match old.profile() {
            Profile::Real => KdfParams::default(),
            Profile::Synthetic => KdfParams::fast_insecure(),
        };
        let new_passphrase = SecretString::from("TEST ONLY every fixture re-keyed");
        let (made, _words) = rekey(&old, &new_dir, &new_passphrase, kdf).unwrap();
        assert_ne!(made.vault_id(), old.vault_id(), "{name}: a new vault");
        let new = Vault::unlock(&new_dir, &new_passphrase).unwrap();
        assert_records(&new, &expected);
        let retired = open_previous(&new, &dir, old.vault_id()).unwrap();
        let sealed = fs::read(root().join(&name).join("secret.sealed")).unwrap();
        let secret = retired.open(&sealed).unwrap();
        assert_eq!(secret.as_slice(), expected.secret.as_bytes(), "{name}");
        assert!(
            files_under(&dir) == before,
            "{name}: the old vault is unchanged"
        );
    }
}
