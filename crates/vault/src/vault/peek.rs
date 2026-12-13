//! Decrypting object bytes that are not (or not yet) in the vault folder.

use wa_domain::Id;
use zeroize::Zeroizing;

use super::Vault;
use crate::envelope::{self, ObjectKind};
use crate::error::VaultError;

/// Decrypts `sealed` as the object `id` of `kind` in `vault`, without touching any file.
///
/// # Errors
/// [`VaultError::Damaged`] if the bytes were altered, truncated or belong to another
/// object or vault; [`VaultError::NotStored`] for [`ObjectKind::Secret`].
pub fn open_object<K>(
    vault: &Vault,
    kind: ObjectKind,
    id: &Id<K>,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    if kind.folder().is_none() {
        return Err(VaultError::NotStored);
    }
    envelope::open(&vault.objects, &vault.address(kind, id.as_bytes()), sealed)
}

/// Encrypts `data` as the object `id` of `kind` in `vault`, without writing any file: a
/// version to set aside, such as a stale device's write carried into a re-keyed vault.
///
/// # Errors
/// [`VaultError::NotStored`] for [`ObjectKind::Secret`], [`VaultError::TooLarge`] above
/// [`MAX_PAYLOAD`](crate::MAX_PAYLOAD) bytes.
pub fn seal_object<K>(
    vault: &Vault,
    kind: ObjectKind,
    id: &Id<K>,
    data: &[u8],
) -> Result<Vec<u8>, VaultError> {
    if kind.folder().is_none() {
        return Err(VaultError::NotStored);
    }
    envelope::seal(&vault.objects, &vault.address(kind, id.as_bytes()), data)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::{ProptestConfig, proptest};
    use secrecy::SecretString;
    use wa_domain::PageId;

    use super::{Vault, VaultError, open_object};
    use crate::envelope::ObjectKind;
    use crate::header::Profile;
    use crate::kdf::KdfParams;

    fn synthetic(dir: &std::path::Path) -> Vault {
        let pass = SecretString::from("synthetic passphrase: peek");
        Vault::create(dir, &pass, Profile::Synthetic, KdfParams::fast_insecure())
            .unwrap()
            .0
    }

    fn sealed(vault: &Vault, kind: ObjectKind, id: &PageId) -> Vec<u8> {
        let path = crate::layout::object_path(vault.dir(), kind, id.as_bytes()).unwrap();
        std::fs::read(path).unwrap()
    }

    #[test]
    fn opens_what_write_stored() {
        let dir = tempfile::tempdir().unwrap();
        let vault = synthetic(dir.path());
        let id = PageId::random().unwrap();
        vault.write(ObjectKind::Page, &id, b"hello").unwrap();
        let bytes = sealed(&vault, ObjectKind::Page, &id);
        let plain = open_object(&vault, ObjectKind::Page, &id, &bytes).unwrap();
        assert_eq!(plain.as_slice(), b"hello");
    }

    #[test]
    fn rejects_other_id_kind_vault_and_secret() {
        let dir = tempfile::tempdir().unwrap();
        let vault = synthetic(dir.path());
        let id = PageId::random().unwrap();
        vault.write(ObjectKind::Page, &id, b"hello").unwrap();
        let bytes = sealed(&vault, ObjectKind::Page, &id);
        let other = PageId::random().unwrap();
        let wrong_id = open_object(&vault, ObjectKind::Page, &other, &bytes);
        assert!(matches!(wrong_id, Err(VaultError::Damaged)), "other id");
        let wrong_kind = open_object(&vault, ObjectKind::Snapshot, &id, &bytes);
        assert!(matches!(wrong_kind, Err(VaultError::Damaged)), "other kind");
        let elsewhere = tempfile::tempdir().unwrap();
        let stranger = synthetic(elsewhere.path());
        let wrong_vault = open_object(&stranger, ObjectKind::Page, &id, &bytes);
        assert!(
            matches!(wrong_vault, Err(VaultError::Damaged)),
            "other vault"
        );
        let secret = open_object(&vault, ObjectKind::Secret, &id, &bytes);
        assert!(matches!(secret, Err(VaultError::NotStored)), "secret");
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn garbage_is_damaged_never_a_panic(bytes in proptest::collection::vec(0_u8..=255, 0..2048)) {
            let dir = tempfile::tempdir().unwrap();
            let vault = synthetic(dir.path());
            let id = PageId::random().unwrap();
            let opened = open_object(&vault, ObjectKind::Page, &id, &bytes);
            assert!(matches!(opened, Err(VaultError::Damaged)));
        }
    }
}
