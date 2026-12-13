//! Joining: what a device without `vault.json` may connect to, sync and create.
//!
//! Objects without `vault.json` are never deleted: they can be the writer's only copy, and
//! the 24 words open them. The join marker says they all came from joining, so none holds
//! edits made here. It is set before the first download and gone before a vault opens.

use wa_api::RemoteKind;
use wa_domain::VaultId;
use wa_sync::{Remote, SyncError, Versioned};
use wa_vault::{
    HEADER_FILE, Header, Vault, VaultError, fsx, has_foreign_objects, has_objects, same_vault,
};

use super::rekeyed;
use crate::error::AppError;
use crate::fence::Fence;
use crate::paths::Paths;
use crate::session::SessionManager;

/// Why a device without a vault cannot use a remote without one.
const NOTHING_THERE: &str = "there is no vault there yet. On your first device, connect sync \
     and wait until it says synced. Then check that this device uses the same Dropbox account \
     and app, or the same folder";
/// Why a remote header cannot be joined.
const BAD_HEADER: &str = "the vault there is damaged";
/// Why a place holding only a vault of another version of the app cannot be joined.
const OLDER_ONLY: &str = "that place only holds a vault of an older version of the app. \
     This version neither uses nor changes it. Connect your first device with this version \
     to a new, empty place, wait until it says synced, then join there";
/// Why a location with an older or newer format is refused.
pub(super) const OTHER_FORMAT: &str = "that place holds files of another version of the app. \
     Nothing there was changed. Sync to a new, empty place, or update the app";
/// Why another vault's files are refused.
pub(super) const OTHER_VAULT: &str = "that remote holds another vault";
/// Why this vault cannot be joined over what is left here.
const OTHER_OBJECTS: &str = "this device still holds files of another vault. They were kept: \
     join that vault, or recover it with its 24 words";

/// Refuses `vault.create` where it could mix with a vault here or one being joined.
pub(crate) fn refuse_create(manager: &SessionManager) -> Result<(), AppError> {
    let dir = manager.paths.vault();
    if Vault::exists(&dir) {
        return Err(AppError::invalid("a vault already exists on this device"));
    }
    if manager.lock().remote.kind != RemoteKind::None {
        return Err(AppError::invalid(
            "this device is joining a vault. Finish joining, or disconnect first",
        ));
    }
    if has_objects(&dir)? {
        return Err(AppError::invalid(
            "this device holds files of a vault without its vault.json. They were kept: \
             finish joining that vault, or recover it with the 24 words",
        ));
    }
    Ok(())
}

/// Before connecting: refuses a remote holding another vault, or one this build must not
/// touch; on a device without a vault, also a remote without a usable one. Answers whether
/// the remote holds a vault. Only this format's folder of the place counts. Rounds check
/// again themselves, on the bytes they use.
pub(super) fn check_remote(
    remote: &mut dyn Remote,
    paths: &Paths,
    fence: Fence,
) -> Result<bool, AppError> {
    if let Err(err @ (VaultError::OldFormat | VaultError::NewerFormat | VaultError::Moved)) =
        rekeyed::local_header(paths)
    {
        return Err(err.into());
    }
    let vault_dir = &paths.vault();
    let header = Versioned::scoped(&mut *remote, rekeyed::scope(paths)).get(HEADER_FILE);
    match header {
        Ok((bytes, _rev)) => match check_header(&bytes, paths, fence) {
            Err(AppError::Vault(VaultError::Moved)) if rekeyed::adopt(paths, remote, fence)? => {
                check_remote(remote, paths, fence)
            },
            checked => checked.map(|_id| true),
        },
        Err(SyncError::NotFound(_)) if Vault::exists(vault_dir) => Ok(false),
        Err(SyncError::NotFound(_)) if rekeyed::adopt(paths, remote, fence)? => {
            check_remote(remote, paths, fence)
        },
        Err(SyncError::NotFound(_)) => {
            let mut remote = Versioned::scoped(remote, rekeyed::scope(paths));
            let empty = remote.list()?.is_empty();
            let why = if empty && remote.others() {
                OLDER_ONLY
            } else {
                NOTHING_THERE
            };
            Err(AppError::invalid(why))
        },
        Err(err) => Err(err.into()),
    }
}

/// Checks the exact bytes of a remote header against this build and what is here; a
/// damaged header here counts as missing. Answers the vault id. The stub of a re-keyed
/// vault is [`VaultError::Moved`], which a round may follow (ADR 0020).
pub(super) fn check_header(bytes: &[u8], paths: &Paths, fence: Fence) -> Result<VaultId, AppError> {
    let vault_dir = &paths.vault();
    let theirs = match Header::parse(bytes) {
        Ok(header) if header.format() == paths.active() => header,
        Err(VaultError::Moved) => return Err(VaultError::Moved.into()),
        Ok(_) | Err(VaultError::OldFormat | VaultError::NewerFormat) => {
            return Err(AppError::unsupported(OTHER_FORMAT));
        },
        Err(_) => return Err(AppError::invalid(BAD_HEADER)),
    };
    fence.check(theirs.profile())?;
    let id = theirs.vault_id();
    match rekeyed::local_header(paths) {
        Ok(ours) if !same_vault(&ours, &theirs) => Err(AppError::invalid(OTHER_VAULT)),
        Err(VaultError::NotFound | VaultError::BadHeader)
            if has_foreign_objects(vault_dir, id)? =>
        {
            Err(AppError::invalid(OTHER_OBJECTS))
        },
        Ok(_) | Err(VaultError::NotFound | VaultError::BadHeader) => Ok(id),
        Err(err) => Err(err.into()),
    }
}

/// What a round that found no vault on the remote tells the writer.
pub(super) fn vanished(paths: &Paths) -> AppError {
    if only_downloads(paths) {
        AppError::invalid(NOTHING_THERE)
    } else {
        SyncError::Vanished.into()
    }
}

/// Before connecting: marks an empty device as joining.
pub(super) fn mark(paths: &Paths) -> Result<(), AppError> {
    let dir = paths.vault();
    if !Vault::exists(&dir) && !has_objects(&dir)? {
        fsx::write_atomic(&paths.join_marker(), b"")?;
    }
    Ok(())
}

/// Whether every object here came from joining, so none holds edits made here.
pub(super) fn only_downloads(paths: &Paths) -> bool {
    !Vault::exists(&paths.vault()) && paths.join_marker().is_file()
}

/// Removes the mark: from now on objects may hold edits made here.
pub(crate) fn forget_join(paths: &Paths) -> Result<(), AppError> {
    fsx::remove_optional(&paths.join_marker())?;
    Ok(())
}
