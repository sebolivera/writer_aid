//! What the engine asks of the app: checks, contents and safe keeping.

use wa_vault::HeaderMerge;

use crate::error::SyncError;
use crate::lineage::Relation;

/// What a version of an object holds, as far as the app can tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    /// A record that is not a tombstone.
    Live,
    /// A tombstone: its page was deleted for good, and ids are never used again.
    Gone,
    /// Damaged, or not what its path says.
    Unreadable,
    /// Nobody can tell without the key.
    Sealed,
}

/// Where our version stands. It never decides whether text may be replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Standing {
    /// It is the version both sides last agreed on.
    Untouched,
    /// It differs from the base, or there is none.
    Edited,
    /// An unopened join downloaded it, so it holds no edits.
    Downloaded,
    /// Only another device changes it.
    Borrowed,
}

/// Judges and keeps versions for the engine, which never decrypts anything itself.
pub trait ConflictSink {
    /// Whether this round may upload to a remote without `vault.json`. Only true after
    /// the user connected an empty location on purpose.
    fn may_start_empty(&self) -> bool;

    /// Checks downloaded bytes before they are used for anything. All of a round's files
    /// must belong to one vault; a header must also be usable here.
    ///
    /// # Errors
    /// [`SyncError::Conflict`] leaves the path alone; any other error aborts the round.
    fn check(&mut self, path: &str, theirs: &[u8]) -> Result<(), SyncError>;

    /// What `version` of `path` holds. For `vault.json`: [`Content::Unreadable`] if damaged.
    fn inspect(&self, path: &str, version: &[u8]) -> Content;

    /// How two readable versions of `path` relate, by their lineage alone.
    fn relation(&self, path: &str, ours: &[u8], theirs: &[u8]) -> Relation;

    /// Makes sure `version` of `path` is kept, because `instead` takes its place. Answers
    /// the path of the object holding it, if any: the engine waits until the remote has
    /// that object before it replaces or deletes the last remote `version`.
    ///
    /// The copy has to exist now, stored for good, whatever was kept before. Every device
    /// uses the same object for the same content, and keeping it again adds nothing. None
    /// if `version` holds no writing, or nobody can read it and it is set aside here.
    /// Never called for `vault.json`.
    ///
    /// # Errors
    /// [`SyncError::Conflict`] leaves both versions alone until a later round (for example
    /// while there is no key); any other error aborts the round.
    fn keep(
        &mut self,
        path: &str,
        version: &[u8],
        instead: &[u8],
    ) -> Result<Option<String>, SyncError>;

    /// Combines two sound headers of this vault that both changed, losing no passphrase.
    ///
    /// # Errors
    /// Any error aborts the round before either header is replaced.
    fn merge_header(&self, ours: &[u8], theirs: &[u8]) -> Result<HeaderMerge, SyncError>;

    /// When `theirs` changed and ours did not: the header to keep and send instead, if
    /// installing `theirs` would bring back a retired passphrase or retire one without
    /// the vault key's proof (ADR 0020).
    ///
    /// # Errors
    /// [`SyncError::Conflict`] leaves the header for a round with the key; any other
    /// error aborts the round.
    fn rolled_back(&self, _ours: &[u8], _theirs: &[u8]) -> Result<Option<Vec<u8>>, SyncError> {
        Ok(None)
    }

    /// Whether no object here can hold edits of this device (a join not opened yet).
    fn only_downloads(&self) -> bool {
        false
    }

    /// Whether `path` is the state file of another device, which only that device changes.
    fn is_borrowed(&self, _path: &str) -> bool {
        false
    }

    /// `path` was just replaced in the working copy; the app may be showing the old version.
    fn installed(&mut self, _path: &str) {}
}
