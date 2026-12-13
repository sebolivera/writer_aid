//! Vault lifecycle: create, unlock, recover, lock, forget on this device. Handled by the app shell.

use serde::{Deserialize, Serialize};
use wa_domain::Timestamp;

use crate::Call;
use crate::sync::{RemoteKind, SyncStatus};

/// Where the session stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    /// No vault on this device: offer create, or join a synced one.
    NoVault,
    /// A vault exists but is locked.
    Locked,
    /// Unlocked and ready.
    Unlocked,
}

/// Asks for [`SessionStatus`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetSession;

/// Current session, safe to show before unlocking.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionStatus {
    /// Lifecycle state.
    pub state: SessionState,
    /// True for synthetic demo/dev vaults (debug builds only open those).
    pub synthetic: bool,
    /// This device's display name.
    pub device_name: String,
    /// Sync status, if a remote is configured.
    pub sync: Option<SyncStatus>,
    /// The name of the device that asked this one to lock: the UI saves open text, then
    /// sends [`LockVault`], which answers and syncs before locking (ADR 0020).
    #[serde(default)]
    pub lock_asked_by: Option<String>,
    /// When another device re-keyed the vault, while this one has not followed yet: the
    /// next unlock needs the new passphrase (ADR 0020).
    #[serde(default)]
    pub rekeyed: Option<Timestamp>,
}

impl Call for GetSession {
    const NAME: &'static str = "session.status";
    type Reply = SessionStatus;
}

/// Creates a new vault protected by `passphrase`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateVault {
    /// The passphrase; at least 4 words or 16 characters.
    pub passphrase: String,
}

/// Answer to [`CreateVault`]: the recovery phrase, shown once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatedVault {
    /// 24 words that recover the vault if the passphrase is lost.
    pub recovery_phrase: Vec<String>,
}

impl Call for CreateVault {
    const NAME: &'static str = "vault.create";
    type Reply = CreatedVault;
}

/// Unlocks the vault.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnlockVault {
    /// The passphrase.
    pub passphrase: String,
}

impl Call for UnlockVault {
    const NAME: &'static str = "vault.unlock";
    type Reply = ();
}

/// Unlocks with the recovery phrase and sets a new passphrase.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoverVault {
    /// The 24 recovery words, in order.
    pub phrase: Vec<String>,
    /// The new passphrase.
    pub new_passphrase: String,
}

impl Call for RecoverVault {
    const NAME: &'static str = "vault.recover";
    type Reply = ();
}

/// Locks now: keys are wiped from memory.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockVault;

impl Call for LockVault {
    const NAME: &'static str = "vault.lock";
    type Reply = ();
}

/// Asks what forgetting the vault on this device would leave behind ([`ForgetVault`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckForget;

/// What this device holds that its sync place does not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgetCheck {
    /// Where the vault syncs; `None` means this device holds the only copy.
    pub remote: RemoteKind,
    /// Vault files changed here and not sent yet (with versions set aside).
    pub unsynced: u32,
}

impl Call for CheckForget {
    const NAME: &'static str = "vault.forget_check";
    type Reply = ForgetCheck;
}

/// The word the writer types to confirm [`ForgetVault`].
pub const FORGET_WORD: &str = "forget";

/// Removes this device's copy of the vault and its local settings; answers the new session.
///
/// Local settings are the sync place, sign-in, preferences and device identity. The sync
/// place itself is never touched. Refused as `Invalid` unless `confirm` is
/// [`FORGET_WORD`], or while changes wait to sync and `lose_unsynced` is false.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForgetVault {
    /// What the writer typed.
    pub confirm: String,
    /// The writer accepted losing changes not synced yet.
    pub lose_unsynced: bool,
}

impl Call for ForgetVault {
    const NAME: &'static str = "vault.forget";
    type Reply = SessionStatus;
}
