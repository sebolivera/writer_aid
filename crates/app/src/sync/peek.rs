//! Decrypting the remote side of a conflict.

use wa_vault::{Vault, VaultError, Zeroizing};

use crate::error::AppError;
use crate::load::Object;

/// Decrypts `theirs`, another version of `object`; `None` if this vault cannot open it.
pub(crate) fn open_theirs(
    vault: &Vault,
    object: Object,
    theirs: &[u8],
) -> Result<Option<Zeroizing<Vec<u8>>>, AppError> {
    let id = wa_domain::Id::<()>::from_bytes(object.id);
    match wa_vault::open_object(vault, object.kind, &id, theirs) {
        Ok(found) => Ok(Some(found)),
        Err(VaultError::Damaged) => Ok(None),
        Err(err) => Err(err.into()),
    }
}
