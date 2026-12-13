//! A passphrase change without a re-key (A): format 3 only. The new slot replaces and
//! retires every other one, so once synced the old passphrase opens no copy that syncs.

use std::sync::Arc;

use secrecy::SecretString;
use wa_api::{ApiError, ChangePassphrase, RemoteKind};
use wa_vault::{Format, Vault};

use crate::error::AppError;
use crate::session::SessionManager;
use crate::session::vault::strong;
use crate::sync;

/// `vault.change_passphrase`: checks the current passphrase, sets the new one, turns
/// fingerprint unlock off, and syncs the header at once.
///
/// # Errors
/// `BadSecret` for a wrong current passphrase; refused on a format 2 vault (it needs a
/// re-key) or while locked.
pub(crate) fn change_passphrase(
    manager: &SessionManager,
    call: ChangePassphrase,
) -> Result<(), AppError> {
    let new = strong(call.new)?;
    let current = SecretString::from(call.current);
    let paths = &manager.paths;
    if paths.active() != Format::V3 {
        return Err(AppError::invalid(
            "this vault needs a re-key before its passphrase can be changed for good",
        ));
    }
    let rounds = manager.rounds();
    let kdf = manager.fence.kdf()?;
    {
        let mut inner = manager.lock();
        let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
        let mut vault = Vault::unlock(&paths.vault(), &current)?;
        vault.change_passphrase(&new, kdf)?;
        open.workspace.store_mut().use_vault(Arc::new(vault));
    }
    crate::biometric::remove(paths)?;
    log::info!("passphrase changed; every other one is retired");
    if manager.lock().remote.kind != RemoteKind::None {
        sync::round(manager, &rounds);
    }
    Ok(())
}
