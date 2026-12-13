//! A re-keyed vault (ADR 0020): which part of the place this device syncs, the header here
//! checked against the format of its folder, and noticing that the vault moved.

use core::cmp::Ordering;

use wa_domain::{Id, VaultId};
use wa_sync::{FORMAT3_DIR, Remote, Scope, SyncError};
use wa_vault::{
    Format, HEADER_FILE, Header, Vault, VaultError, fsx, has_foreign_objects, has_objects,
};

use crate::error::AppError;
use crate::fence::Fence;
use crate::paths::Paths;

/// The part of the place the format in use syncs.
pub(crate) fn scope(paths: &Paths) -> Scope {
    match paths.active() {
        Format::V2 => Scope::V2,
        Format::V3 => {
            let header = Vault::read_header(&paths.vault());
            Scope::V3(
                header.map_or_else(|_err| String::new(), |header| generation(header.vault_id())),
            )
        },
    }
}

/// The folder name of the key generation `id` in `v3/` of a place.
pub(crate) fn generation(id: VaultId) -> String {
    Id::<()>::from_bytes(*id.as_bytes()).to_string()
}

/// The header here, refused unless it is of the format in use.
///
/// # Errors
/// [`VaultError::OldFormat`] or [`VaultError::NewerFormat`] for a header of another format,
/// and the errors of [`Vault::read_header`].
pub(crate) fn local_header(paths: &Paths) -> Result<Header, VaultError> {
    let header = Vault::read_header(&paths.vault())?;
    match header.format().cmp(&paths.active()) {
        Ordering::Less => Err(VaultError::OldFormat),
        Ordering::Greater => Err(VaultError::NewerFormat),
        Ordering::Equal => Ok(header),
    }
}

/// The re-key this device noticed and has not followed yet: the new header, staged in
/// `v3/vault/`.
pub(crate) fn staged(paths: &Paths) -> Option<Header> {
    if paths.active() != Format::V2 {
        return None;
    }
    let header = Vault::read_header(&paths.of(Format::V3).vault()).ok()?;
    (header.format() == Format::V3).then_some(header)
}

/// After a round met the stub of a moved vault: fetches `v3/vault.json` and stages it if it
/// follows the vault here, so the next unlock can follow. True if staged. Nothing of the
/// vault here changes.
///
/// # Errors
/// The remote's or the disk's.
pub(crate) fn notice(
    paths: &Paths,
    remote: &mut dyn Remote,
    fence: Fence,
) -> Result<bool, AppError> {
    if paths.active() != Format::V2 {
        return Ok(false);
    }
    if !Vault::exists(&paths.vault()) {
        return adopt(paths, remote, fence);
    }
    let ours = local_header(paths)?;
    let Some((bytes, theirs)) = fetch(remote)? else {
        return Ok(false);
    };
    let follows = theirs.follows(ours.vault_id(), ours.key_check());
    if !follows || theirs.profile() != ours.profile() {
        return Ok(false);
    }
    let staged = paths.of(Format::V3).vault().join(HEADER_FILE);
    if fsx::read_optional(&staged)?.as_deref() != Some(bytes.as_slice()) {
        fsx::write_atomic(&staged, &bytes)?;
        log::info!("the vault was re-keyed on another device: staged to follow it");
    }
    Ok(true)
}

/// Whether a format 2 round must not run: the place holds a re-key that follows the vault
/// here, with or without the stub in `v2/`. Checked when one is staged, or when the place
/// shows other formats (`others`); a staged one no longer there is dropped.
///
/// The claim is only the plain header's: the new passphrase proves it at unlock. A forged
/// one stops sync, which anyone who can write to the place can do anyway, and never the
/// unlock of the copy here.
///
/// # Errors
/// The remote's or the disk's.
pub(crate) fn blocked(
    paths: &Paths,
    remote: &mut dyn Remote,
    fence: Fence,
    others: bool,
) -> Result<bool, AppError> {
    if paths.active() != Format::V2 || !Vault::exists(&paths.vault()) {
        return Ok(false);
    }
    let was = staged(paths).is_some();
    if !was && !others {
        return Ok(false);
    }
    if notice(paths, remote, fence)? {
        return Ok(true);
    }
    if was {
        fsx::remove_optional(&paths.of(Format::V3).vault().join(HEADER_FILE))?;
        log::info!("the re-key staged here is no longer on the place: dropped");
    }
    Ok(false)
}

/// On a device holding no vault, nothing of its own: takes the re-keyed vault of a place
/// as the one to join, and moves the device into `v3/`. True if it did.
///
/// # Errors
/// The remote's or the disk's, and the fence's.
pub(crate) fn adopt(
    paths: &Paths,
    remote: &mut dyn Remote,
    fence: Fence,
) -> Result<bool, AppError> {
    let old = paths.vault();
    let empty = !has_objects(&old)? || paths.join_marker().is_file();
    if paths.active() != Format::V2 || Vault::exists(&old) || !empty {
        return Ok(false);
    }
    let Some((bytes, theirs)) = fetch(remote)? else {
        return Ok(false);
    };
    fence.check(theirs.profile())?;
    let new = paths.of(Format::V3).vault();
    if has_foreign_objects(&new, theirs.vault_id())? {
        return Ok(false);
    }
    fsx::write_atomic(&new.join(HEADER_FILE), &bytes)?;
    fsx::write_atomic(&paths.active_marker(), b"")?;
    log::info!("joining a re-keyed vault: this device uses format 3");
    Ok(true)
}

/// The bytes of the header in `v3/` of a place, and what they say.
type Fetched = (Vec<u8>, Header);

/// The header in `v3/` of a place, if there is a readable one.
fn fetch(remote: &mut dyn Remote) -> Result<Option<Fetched>, AppError> {
    let bytes = match remote.get(&format!("{FORMAT3_DIR}/{HEADER_FILE}")) {
        Ok((bytes, _rev)) => bytes,
        Err(SyncError::NotFound(_)) => return Ok(None),
        Err(err) => return Err(err.into()),
    };
    Ok(Header::parse_in(&bytes, Format::V3)
        .ok()
        .map(|header| (bytes, header)))
}
