//! Running a re-key: start, resume after a crash or a lost connection, or cancel.
//!
//! The round lock is held throughout, so no sync round runs meanwhile; the session lock is
//! taken only briefly, never across a network call.

use std::sync::{Arc, MutexGuard};

use secrecy::SecretString;
use wa_api::{RekeyStatus, RemoteKind, ResumeRekey, StartRekey};
use wa_vault::{Format, Vault, fsx, rekey};

use super::journal::{self, Journal};
use super::{Progress, place, status};
use crate::error::AppError;
use crate::session::follow::{STALE, carry_secret};
use crate::session::vault::{open, strong};
use crate::session::{SessionManager, emit_session};
use crate::sync::{self, rekeyed};

/// `rekey.start`: checks the current passphrase, sends what waits, stages the new vault and
/// runs it to the end.
///
/// # Errors
/// `BadSecret` for a wrong current passphrase; refused on a vault re-keyed already, while
/// another re-key waits to be followed or resumed, or when the last writes cannot be sent.
pub(crate) fn start(manager: &SessionManager, call: StartRekey) -> Result<RekeyStatus, AppError> {
    let new = strong(call.new)?;
    let current = SecretString::from(call.current);
    let paths = &manager.paths;
    let rounds = manager.rounds();
    if journal::load(paths).is_some() {
        return Err(AppError::invalid(
            "a re-key is under way: resume or cancel it",
        ));
    }
    if paths.active() != Format::V2 {
        return Err(AppError::invalid(
            "this vault was re-keyed already: change its passphrase without a re-key",
        ));
    }
    if rekeyed::staged(paths).is_some() {
        return Err(AppError::invalid(place::LOST));
    }
    let old = Arc::new(Vault::unlock(&paths.vault(), &current)?);
    send_first(manager, &rounds)?;
    journal::drop_stage(paths)?;
    let kdf = manager.fence.kdf()?;
    let (staged, _words) = rekey(&old, &journal::stage(paths), &new, kdf)?;
    let total = place::files(&journal::stage(paths))?
        .len()
        .saturating_sub(1);
    let total = u32::try_from(total).unwrap_or(u32::MAX);
    journal::save(
        paths,
        &Journal {
            vault_id: staged.vault_id(),
            total,
            switching: false,
            words: false,
        },
    )?;
    log::info!("re-key staged: {total} files to send");
    finish(manager, &old, &new)
}

/// `rekey.resume`: the new passphrase opens the stage, and the re-key goes on.
///
/// # Errors
/// `BadSecret` for another passphrase; as [`start`] otherwise.
pub(crate) fn resume(manager: &SessionManager, call: ResumeRekey) -> Result<RekeyStatus, AppError> {
    let new = SecretString::from(call.new);
    let _rounds = manager.rounds();
    let Some(journal) = journal::load(&manager.paths) else {
        return Err(AppError::invalid("there is no re-key to resume"));
    };
    if journal.words && manager.paths.active() == Format::V3 {
        return Ok(status(manager));
    }
    if !journal.words {
        Vault::unlock(&journal::stage(&manager.paths), &new)?;
    }
    let old = {
        let mut inner = manager.lock();
        let open = inner
            .session
            .unlocked_mut()
            .ok_or(wa_api::ApiError::Locked)?;
        open.workspace.store().shared()
    };
    if journal.words {
        return activate(manager, &old, &new, journal);
    }
    finish(manager, &old, &new)
}

/// `rekey.cancel`: before the new vault is in use, drops the stage; nothing else changed.
///
/// # Errors
/// Refused once the new vault is in use.
pub(crate) fn cancel(manager: &SessionManager) -> Result<RekeyStatus, AppError> {
    let _rounds = manager.rounds();
    let paths = &manager.paths;
    let journal = journal::load(paths);
    if journal.as_ref().is_some_and(|journal| journal.words) || paths.active() == Format::V3 {
        return Err(AppError::invalid(
            "the re-key is done: confirm the new words",
        ));
    }
    if journal.is_some_and(|journal| journal.switching) && switched_there(manager)? {
        return Err(AppError::invalid(SWITCHED));
    }
    journal::drop_stage(paths)?;
    journal::remove(paths)?;
    manager.lock().rekey = Progress::default();
    log::info!("re-key cancelled");
    Ok(status(manager))
}

/// Why a re-key that switched cannot be cancelled.
const SWITCHED: &str = "the sync place already holds the re-keyed vault, so every device \
     will need the new passphrase: resume to finish and get the new recovery words";

/// Whether the place names the staged vault; unknown (offline) counts as yes.
fn switched_there(manager: &SessionManager) -> Result<bool, AppError> {
    let Some(mut remote) = take_remote(manager)? else {
        return Ok(false);
    };
    let found = place::switched(&mut *remote, &journal::stage(&manager.paths));
    manager.lock().live = Some(remote);
    Ok(found.unwrap_or(true))
}

/// Sends the stage and switches (with a remote), then takes the new vault into use.
fn finish(
    manager: &SessionManager,
    old: &Arc<Vault>,
    new: &SecretString,
) -> Result<RekeyStatus, AppError> {
    let paths = &manager.paths;
    let mut journal = journal::load(paths).ok_or(AppError::Malformed)?;
    let stage = journal::stage(paths);
    manager.lock().rekey = Progress {
        done: 0,
        total: journal.total,
        problem: None,
    };
    if let Some(mut remote) = take_remote(manager)? {
        let sent = place::publish(manager, &mut *remote, &mut journal, &stage).and_then(|()| {
            let old_header = Vault::read_header(old.dir())?;
            place::keep_stub(&mut *remote, &old_header).map(|_wrote| ())
        });
        manager.lock().live = Some(remote);
        if let Err(err) = sent {
            if err.to_string().contains(place::LOST) {
                journal::drop_stage(paths)?;
                journal::remove(paths)?;
            }
            manager.lock().rekey.problem = Some(problem(&err));
            return Err(err);
        }
    }
    activate(manager, old, new, journal)
}

/// Moves the stage to `v3/vault/`, carries the Dropbox sign-in, and opens the new vault.
/// The journal says first that the place switched, so a crash here resumes here.
fn activate(
    manager: &SessionManager,
    old: &Vault,
    new: &SecretString,
    mut journal: Journal,
) -> Result<RekeyStatus, AppError> {
    let paths = &manager.paths;
    let (v2, v3) = (paths.of(Format::V2), paths.of(Format::V3));
    journal.words = true;
    journal::save(paths, &journal)?;
    let target = v3.vault();
    if journal::stage(paths).is_dir() {
        if target.exists() {
            std::fs::remove_dir_all(&target)?;
        }
        std::fs::rename(journal::stage(paths), &target)?;
    }
    let vault = Vault::unlock(&target, new)?;
    carry_secret(old, &vault, &v2, &v3)?;
    crate::biometric::remove(&v2)?;
    let stale = serde_json::to_vec(&old.vault_id()).map_err(|_err| AppError::Malformed)?;
    fsx::write_atomic(&v3.local().join(STALE), &stale)?;
    fsx::write_atomic(&paths.active_marker(), b"")?;
    log::info!("re-key done: this device uses the new vault");
    open(manager, Arc::new(vault), 0)?;
    emit_session(manager);
    Ok(status(manager))
}

/// The remote this device syncs with, if any, taken for the re-key.
fn take_remote(
    manager: &SessionManager,
) -> Result<Option<Box<dyn wa_sync::Remote + Send>>, AppError> {
    let mut inner = manager.lock();
    if inner.remote.kind == RemoteKind::None {
        return Ok(None);
    }
    match inner.live.take() {
        Some(remote) => Ok(Some(remote)),
        None => sync::open_remote(&inner.remote, inner.token.as_ref()).map(Some),
    }
}

/// Sends every write that waits, so the stage holds them all.
fn send_first(manager: &SessionManager, rounds: &MutexGuard<'_, ()>) -> Result<(), AppError> {
    if manager.lock().remote.kind == RemoteKind::None {
        return Ok(());
    }
    let status = sync::round(manager, rounds);
    if status.phase != wa_api::SyncPhase::Idle || status.pending > 0 {
        return Err(AppError::invalid(
            "your last changes could not be sent yet. Connect, let sync finish, then start again",
        ));
    }
    Ok(())
}

/// What the writer reads when a re-key stops: never a path or a passphrase.
fn problem(err: &AppError) -> String {
    match err {
        AppError::Api(_) => err.to_string(),
        AppError::Sync(sync) => crate::error::sync_reason(sync).to_owned(),
        AppError::Vault(_) | AppError::Io(_) | AppError::Malformed => {
            "the re-key stopped before the end: resume it".to_owned()
        },
    }
}
