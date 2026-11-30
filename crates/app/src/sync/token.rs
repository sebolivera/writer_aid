//! The Dropbox refresh token, sealed with the vault key in `local/secrets/dropbox.bin`.

use wa_sync::dropbox::RefreshToken;
use wa_vault::{Vault, fsx};

use crate::error::AppError;
use crate::paths::Paths;

/// Seals `token` with the vault and saves it.
pub(crate) fn seal(vault: &Vault, paths: &Paths, token: &RefreshToken) -> Result<(), AppError> {
    let sealed = vault.seal(token.secret().as_bytes())?;
    fsx::write_atomic(&paths.dropbox_secret(), &sealed)?;
    Ok(())
}

/// The sealed token, if this device has one.
pub(crate) fn open(vault: &Vault, paths: &Paths) -> Result<Option<RefreshToken>, AppError> {
    let Some(sealed) = fsx::read_optional(&paths.dropbox_secret())? else {
        return Ok(None);
    };
    let plain = vault.open(&sealed)?;
    let text = core::str::from_utf8(&plain).map_err(|_err| AppError::Malformed)?;
    Ok(Some(RefreshToken::new(text.to_owned())))
}

/// Deletes the sealed token.
pub(crate) fn forget(paths: &Paths) -> Result<(), AppError> {
    fsx::remove_optional(&paths.dropbox_secret())?;
    Ok(())
}

/// A copy of `token` for one remote; both copies are wiped when dropped.
pub(crate) fn copy(token: &RefreshToken) -> RefreshToken {
    RefreshToken::new(token.secret().to_owned())
}
