//! Comparing and combining two headers of one vault.

use super::{Header, MAX_HEADER_LEN};
use crate::error::VaultError;

/// How to combine two headers that both changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeaderMerge {
    /// Ours already opens with every passphrase of theirs.
    Ours,
    /// Theirs already opens with every passphrase of ours.
    Theirs,
    /// The bytes of a new header that opens with the passphrases of both.
    Both(Vec<u8>),
}

/// Whether both headers name the same vault, format, vault key and profile.
pub fn same_vault(ours: &Header, theirs: &Header) -> bool {
    ours.format == theirs.format
        && ours.vault_id == theirs.vault_id
        && ours.key_check == theirs.key_check
        && ours.profile == theirs.profile
}

/// Combines two headers of one vault so that no passphrase stops working; in format 3,
/// none that a change retired either (the join, [ADR 0020](../../../../docs/adr/0020-passphrase-change-and-rekey.md)).
///
/// # Errors
/// [`VaultError::BadHeader`] unless both are headers of the [`same_vault`], or if the
/// combined header would be too large to read back.
pub fn merge_headers(ours: &[u8], theirs: &[u8]) -> Result<HeaderMerge, VaultError> {
    let (ours, theirs) = (Header::parse(ours)?, Header::parse(theirs)?);
    if !same_vault(&ours, &theirs) {
        return Err(VaultError::BadHeader);
    }
    if ours.format() == crate::Format::V3 {
        let joined = super::join::join(&ours, &theirs)?;
        return Ok(if super::join::same_slots(&joined, &ours) {
            HeaderMerge::Ours
        } else if super::join::same_slots(&joined, &theirs) {
            HeaderMerge::Theirs
        } else {
            HeaderMerge::Both(joined.to_json()?)
        });
    }
    let covers =
        |all: &Header, some: &Header| some.keyslots.iter().all(|slot| all.keyslots.contains(slot));
    if covers(&ours, &theirs) {
        return Ok(HeaderMerge::Ours);
    }
    if covers(&theirs, &ours) {
        return Ok(HeaderMerge::Theirs);
    }
    let mut merged = theirs.clone();
    merged.keyslots.clone_from(&ours.keyslots);
    let added = theirs
        .keyslots
        .into_iter()
        .filter(|slot| !ours.keyslots.contains(slot));
    merged.keyslots.extend(added);
    let json = merged.to_json()?;
    if json.len() > MAX_HEADER_LEN {
        return Err(VaultError::BadHeader);
    }
    Ok(HeaderMerge::Both(json))
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;

    use super::{HeaderMerge, merge_headers};
    use crate::fsx::write_atomic;
    use crate::{HEADER_FILE, KdfParams, Profile, Vault};

    const FAST: KdfParams = KdfParams::fast_insecure();

    #[test]
    fn a_merged_header_opens_with_both_passphrases() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(HEADER_FILE);
        let pass = |text: &str| SecretString::from(text);
        let (mut vault, _phrase) =
            Vault::create(dir.path(), &pass("one"), Profile::Synthetic, FAST).unwrap();
        let first = std::fs::read(&file).unwrap();
        vault.change_passphrase(&pass("two"), FAST).unwrap();
        let second = std::fs::read(&file).unwrap();
        let HeaderMerge::Both(merged) = merge_headers(&second, &first).unwrap() else {
            panic!("both passphrases are kept");
        };
        write_atomic(&file, &merged).unwrap();
        for text in ["one", "two"] {
            Vault::unlock(dir.path(), &pass(text)).unwrap();
        }
        assert_eq!(merge_headers(&merged, &first).unwrap(), HeaderMerge::Ours);
        assert_eq!(
            merge_headers(&second, &merged).unwrap(),
            HeaderMerge::Theirs
        );
        let other = tempfile::tempdir().unwrap();
        Vault::create(other.path(), &pass("one"), Profile::Synthetic, FAST).unwrap();
        let foreign = std::fs::read(other.path().join(HEADER_FILE)).unwrap();
        assert!(merge_headers(&first, &foreign).is_err(), "another vault");
        assert!(merge_headers(&first, b"{").is_err(), "damaged");
    }
}
