//! Changing the passphrase, and re-keying the vault
//! ([ADR 0020](../../../docs/adr/0020-passphrase-change-and-rekey.md)).

use serde::{Deserialize, Serialize};

use crate::Call;

/// Sets a new passphrase on a re-keyed (format 3) vault and retires every other one, on
/// every device once synced. Fingerprint unlock turns off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangePassphrase {
    /// The passphrase that opens the vault now.
    pub current: String,
    /// The new one.
    pub new: String,
}

impl Call for ChangePassphrase {
    const NAME: &'static str = "rekey.change_passphrase";
    type Reply = ();
}

/// Re-keys the vault under a new passphrase: a new key and new recovery words. Runs until
/// the new vault is in use, then answers; [`GetRekey`] meanwhile shows the progress.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartRekey {
    /// The passphrase that opens the vault now.
    pub current: String,
    /// The new one.
    pub new: String,
}

impl Call for StartRekey {
    const NAME: &'static str = "rekey.start";
    type Reply = RekeyStatus;
}

/// Takes up a re-key a crash or a lost connection interrupted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumeRekey {
    /// The new passphrase it was started with.
    pub new: String,
}

impl Call for ResumeRekey {
    const NAME: &'static str = "rekey.resume";
    type Reply = RekeyStatus;
}

/// Drops an interrupted re-key before the new vault is in use; nothing changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelRekey;

impl Call for CancelRekey {
    const NAME: &'static str = "rekey.cancel";
    type Reply = RekeyStatus;
}

/// Where a re-key stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetRekey;

impl Call for GetRekey {
    const NAME: &'static str = "rekey.status";
    type Reply = RekeyStatus;
}

/// The new recovery words, while they wait to be confirmed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetNewWords;

impl Call for GetNewWords {
    const NAME: &'static str = "rekey.words";
    type Reply = Vec<String>;
}

/// Confirms the new words with some of them: `(position from 1, word)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmNewWords {
    /// The words typed, each with its position.
    pub words: Vec<(u8, String)>,
}

impl Call for ConfirmNewWords {
    const NAME: &'static str = "rekey.confirm";
    type Reply = RekeyStatus;
}

/// Removes the folder of the old key, here and in the sync place. Refused while a device
/// in the list has not followed the re-key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveOldVault;

impl Call for RemoveOldVault {
    const NAME: &'static str = "rekey.remove_old";
    type Reply = RekeyStatus;
}

/// A re-key, as the UI shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RekeyStatus {
    /// The step it is at.
    pub step: RekeyStep,
    /// Files sent so far, of `total`.
    pub done: u32,
    /// Files to send.
    pub total: u32,
    /// Why it stopped, if it did: it can be resumed.
    pub problem: Option<String>,
    /// The vault is format 3: a passphrase change needs no re-key.
    pub rekeyed: bool,
    /// The folder of the old key is still here.
    pub old_folder: bool,
}

/// The steps of a re-key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RekeyStep {
    /// None under way.
    #[default]
    Idle,
    /// The new vault is being written and sent.
    Copying,
    /// The sync place may name the new vault already: the re-key can be resumed, never
    /// cancelled.
    Finishing,
    /// Done; the new words wait to be confirmed.
    Words,
}
