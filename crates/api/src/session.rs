//! Vault lifecycle: create, unlock, recover, lock. Handled by the app shell.

use serde::{Deserialize, Serialize};

use crate::Call;
use crate::sync::SyncStatus;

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
