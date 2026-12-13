//! The new recovery words after a re-key: shown from the new vault, and confirmed before
//! the re-key ends. A crash before that shows them again at the next unlock.

use std::collections::BTreeSet;

use serde_json::Value;
use wa_api::{ApiError, ConfirmNewWords, GetNewWords, RekeyStatus, encode_reply};
use wa_vault::{Format, recovery_phrase};
use zeroize::{Zeroize, Zeroizing};

use super::{Progress, journal, status};
use crate::error::AppError;
use crate::session::SessionManager;

/// How many words the writer types back.
const TO_CONFIRM: usize = 3;

/// `rekey.words`: the 24 new words, while they wait to be confirmed; wiped once encoded.
///
/// # Errors
/// Refused without a re-key waiting for its words, or while locked.
pub(crate) fn words(manager: &SessionManager) -> Result<Value, ApiError> {
    let phrase = phrase(manager)?;
    let mut words: Vec<String> = phrase.split(' ').map(str::to_owned).collect();
    let reply = encode_reply::<GetNewWords>(&words);
    words.iter_mut().for_each(Zeroize::zeroize);
    reply
}

/// `rekey.confirm`: three words or more at different positions end the re-key. The
/// words typed are wiped.
///
/// # Errors
/// [`AppError::invalid`] for too few words, or one that does not match.
pub(crate) fn confirm(
    manager: &SessionManager,
    mut call: ConfirmNewWords,
) -> Result<RekeyStatus, AppError> {
    let checked = check(manager, &call.words);
    call.words.iter_mut().for_each(|(_at, word)| word.zeroize());
    checked?;
    journal::remove(&manager.paths)?;
    manager.lock().rekey = Progress::default();
    log::info!("the new recovery words were confirmed: the re-key is complete");
    Ok(status(manager))
}

/// Whether `typed` holds 3 different positions or more, each with its word.
fn check(manager: &SessionManager, typed: &[(u8, String)]) -> Result<(), AppError> {
    let phrase = phrase(manager)?;
    let words: Vec<&str> = phrase.split(' ').collect();
    let positions: BTreeSet<u8> = typed.iter().map(|(at, _word)| *at).collect();
    if positions.len() < TO_CONFIRM || positions.len() != typed.len() {
        return Err(AppError::invalid("type the 3 words asked for"));
    }
    let matches = typed.iter().all(|(position, typed)| {
        let at = usize::from(*position).checked_sub(1);
        at.and_then(|at| words.get(at))
            .is_some_and(|word| word.eq_ignore_ascii_case(typed.trim()))
    });
    if !matches {
        return Err(AppError::invalid(
            "those words do not match. Check your copy of the new words",
        ));
    }
    Ok(())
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
