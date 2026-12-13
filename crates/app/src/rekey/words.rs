//! The new recovery words after a re-key: shown from the new vault, and confirmed before
//! the re-key ends. A crash before that shows them again at the next unlock.

use wa_api::{ApiError, ConfirmNewWords, RekeyStatus};
use wa_vault::{Format, recovery_phrase};
use zeroize::Zeroizing;

use super::{Progress, journal, status};
use crate::error::AppError;
use crate::session::SessionManager;

/// How many words the writer types back.
const TO_CONFIRM: usize = 3;

/// `rekey.words`: the 24 new words, while they wait to be confirmed.
///
/// # Errors
/// Refused without a re-key waiting for its words, or while locked.
pub(crate) fn words(manager: &SessionManager) -> Result<Vec<String>, AppError> {
    let phrase = phrase(manager)?;
    Ok(phrase.split(' ').map(str::to_owned).collect())
}

/// `rekey.confirm`: three words or more at their positions end the re-key.
///
/// # Errors
/// [`AppError::invalid`] for too few words, or one that does not match.
pub(crate) fn confirm(
    manager: &SessionManager,
    call: &ConfirmNewWords,
) -> Result<RekeyStatus, AppError> {
    let phrase = phrase(manager)?;
    let words: Vec<&str> = phrase.split(' ').collect();
    if call.words.len() < TO_CONFIRM {
        return Err(AppError::invalid("type the 3 words asked for"));
    }
    let matches = call.words.iter().all(|(position, typed)| {
        let at = usize::from(*position).checked_sub(1);
        at.and_then(|at| words.get(at))
            .is_some_and(|word| word.eq_ignore_ascii_case(typed.trim()))
    });
    if !matches {
        return Err(AppError::invalid(
            "those words do not match. Check your copy of the new words",
        ));
    }
    journal::remove(&manager.paths)?;
    manager.lock().rekey = Progress::default();
    log::info!("the new recovery words were confirmed: the re-key is complete");
    Ok(status(manager))
}

/// The new words, from the open vault.
fn phrase(manager: &SessionManager) -> Result<Zeroizing<String>, AppError> {
    let waiting = journal::load(&manager.paths).is_some_and(|journal| journal.words);
    if !waiting || manager.paths.active() != Format::V3 {
        return Err(AppError::invalid(
            "no new recovery words wait to be confirmed",
        ));
    }
    let mut inner = manager.lock();
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let phrase = recovery_phrase(open.vault());
    Ok(phrase.words())
}
