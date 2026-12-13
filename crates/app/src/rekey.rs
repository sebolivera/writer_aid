//! Changing the passphrase (A) and re-keying the vault (B), from this device
//! ([ADR 0020](../../../docs/adr/0020-passphrase-change-and-rekey.md)).
//!
//! A re-key stages the new vault in `v3/local/rekey/`, sends it to `v3/<new id>/`, switches
//! `v3/vault.json`, leaves the stub in `v2/`, then moves the stage to `v3/vault/` and
//! writes `v3/local/active` last. The journal `v3/local/rekey.json` says how far it got, so
//! a crash or a lost connection is resumed or cancelled; `v2/` stays whole until the old
//! folder is removed on purpose.

mod change;
mod journal;
mod old;
mod place;
mod run;
mod words;

use serde_json::Value;
use wa_api::{
    ApiError, Call, CancelRekey, ChangePassphrase, ConfirmNewWords, GetNewWords, GetRekey,
    RekeyStatus, RekeyStep, RemoveOldVault, Request, ResumeRekey, StartRekey,
};
use wa_vault::Format;

pub(crate) use self::change::change_passphrase;
pub(crate) use self::old::{after_round, remove_old};
pub(crate) use self::run::{cancel, resume, start};
pub(crate) use self::words::{confirm, words};
use crate::session::{SessionManager, reply, secret};

/// The first part of every call [`handle`] answers.
pub(crate) const PREFIX: &str = "rekey.";

/// Answers the `rekey.*` calls; those carrying a passphrase or words are wiped.
pub(crate) fn handle(manager: &SessionManager, request: Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        StartRekey::NAME => secret(request, |c| start(manager, c)),
        ResumeRekey::NAME => secret(request, |c| resume(manager, c)),
        ChangePassphrase::NAME => secret(request, |c| change_passphrase(manager, c)),
        ConfirmNewWords::NAME => secret(request, |c: ConfirmNewWords| confirm(manager, &c)),
        GetRekey::NAME => reply(&request, |GetRekey| Ok(status(manager))),
        GetNewWords::NAME => reply(&request, |GetNewWords| words(manager)),
        CancelRekey::NAME => reply(&request, |CancelRekey| cancel(manager)),
        RemoveOldVault::NAME => reply(&request, |RemoveOldVault| remove_old(manager)),
        _ => Err(ApiError::Invalid(format!("unknown call {}", request.name))),
    }
}

/// How far a re-key running now got, and why it stopped.
#[derive(Clone, Debug, Default)]
pub(crate) struct Progress {
    /// Files sent.
    pub(crate) done: u32,
    /// Files to send.
    pub(crate) total: u32,
    /// Why it stopped, safe to show.
    pub(crate) problem: Option<String>,
}

/// `rekey.status`.
pub(crate) fn status(manager: &SessionManager) -> RekeyStatus {
    let paths = &manager.paths;
    let journal = journal::load(paths);
    let progress = manager.lock().rekey.clone();
    let step = match &journal {
        None => RekeyStep::Idle,
        Some(journal) if journal.words && paths.active() == Format::V3 => RekeyStep::Words,
        Some(journal) if journal.switching || journal.words => RekeyStep::Finishing,
        Some(_copying) => RekeyStep::Copying,
    };
    let total = journal
        .as_ref()
        .map_or(progress.total, |journal| journal.total);
    RekeyStatus {
        step,
        done: progress.done.min(total),
        total,
        problem: progress.problem,
        rekeyed: paths.active() == Format::V3,
        old_folder: paths.active() == Format::V3 && paths.of(Format::V2).vault().is_dir(),
    }
}
