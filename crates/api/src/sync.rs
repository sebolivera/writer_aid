//! Sync status and remote configuration. Handled by the app shell.

use serde::{Deserialize, Serialize};
use wa_domain::Timestamp;

use crate::Call;

/// Which remote the vault syncs with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteKind {
    /// Not syncing.
    None,
    /// A folder on this device (synced by Syncthing, a Dropbox client, a USB stick…).
    Folder,
    /// Dropbox, through its API, limited to the app's own folder.
    Dropbox,
}

/// What the sync engine is doing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", content = "detail", rename_all = "snake_case")]
pub enum SyncPhase {
    /// Up to date or waiting.
    Idle,
    /// A sync is running.
    Syncing,
    /// The remote cannot be reached; changes wait locally.
    Offline,
    /// The last sync failed; the message never contains writing.
    Error(String),
}

/// A problem the UI explains itself. It never depends on the wording of [`SyncPhase::Error`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncProblem {
    /// The sync location lost its vault or is disconnected. Sync is paused: the round
    /// stopped before it changed anything.
    LocationMissing,
}

/// Sync status shown in the status chip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncStatus {
    /// Configured remote.
    pub remote: RemoteKind,
    /// Current phase.
    pub phase: SyncPhase,
    /// Local changes not yet uploaded.
    pub pending: u32,
    /// Conflict copies created by the last syncs and not yet resolved.
    pub conflicts: u32,
    /// When the last successful sync finished.
    pub last_success: Option<Timestamp>,
    /// What the phase [`SyncPhase::Error`] is about, if the UI explains it itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<SyncProblem>,
    /// The place also holds a vault of another version of the app, outside this version's
    /// folder. It is neither used nor changed; devices using it do not see this vault.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub other_versions: bool,
    /// Vault files the last round could not read or write, by vault path such as
    /// `pages/<id>.wa`. They are left as they are on both sides; the others sync.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed_files: Vec<String>,
    /// The Dropbox App key this device's connection uses (public, never a token). Linking
    /// again must use it, or sync would look in another app's folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_key: Option<String>,
}

/// Syncs now and answers the new status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncNow;

impl Call for SyncNow {
    const NAME: &'static str = "sync.now";
    type Reply = SyncStatus;
}

/// Uses a local folder as the remote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectFolder {
    /// Absolute folder path.
    pub path: String,
}

impl Call for ConnectFolder {
    const NAME: &'static str = "sync.connect_folder";
    type Reply = SyncStatus;
}

/// Whether `key` looks like a Dropbox App key: 1 to 64 ASCII letters and digits.
pub const fn is_app_key(key: &str) -> bool {
    let mut rest = key.as_bytes();
    if rest.is_empty() || rest.len() > 64 {
        return false;
    }
    while let [first, tail @ ..] = rest {
        if !first.is_ascii_alphanumeric() {
            return false;
        }
        rest = tail;
    }
    true
}

/// Starts linking Dropbox: the app opens the returned page in the browser.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropboxBegin {
    /// The "App key" of a Dropbox app with App folder access: Writer Aid's shared app, or
    /// the writer's own.
    pub app_key: String,
}

/// Answer to [`DropboxBegin`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropboxStart {
    /// The Dropbox page where the writer approves access and gets a code.
    pub authorize_url: String,
}

impl Call for DropboxBegin {
    const NAME: &'static str = "sync.dropbox_begin";
    type Reply = DropboxStart;
}

/// The Dropbox sign-in still waiting for its code, if any; answered in every session
/// state, so the UI can return to entering the code after a lock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropboxPending;

impl Call for DropboxPending {
    const NAME: &'static str = "sync.dropbox_pending";
    type Reply = Option<DropboxStart>;
}

/// Opens the fixed Dropbox App Console page in the system browser.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenDropboxConsole;

impl Call for OpenDropboxConsole {
    const NAME: &'static str = "sync.dropbox_console";
    type Reply = ();
}

/// How many vault files, and versions sync set aside, this app could not read: damaged, or
/// made by a newer version of it. They are kept as they are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnreadableVersions;

impl Call for UnreadableVersions {
    const NAME: &'static str = "sync.unreadable_versions";
    type Reply = u32;
}

/// Finishes linking Dropbox with the code shown by Dropbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropboxFinish {
    /// The code copied from the Dropbox page.
    pub code: String,
}

impl Call for DropboxFinish {
    const NAME: &'static str = "sync.dropbox_finish";
    type Reply = SyncStatus;
}

/// Stops syncing and forgets this device's remote credentials.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisconnectRemote;

impl Call for DisconnectRemote {
    const NAME: &'static str = "sync.disconnect";
    type Reply = SyncStatus;
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{SyncProblem, SyncStatus, is_app_key};

    #[test]
    fn app_keys_are_letters_and_digits() {
        assert!(is_app_key("abc123XYZ"), "plain");
        assert!(is_app_key(&"k".repeat(64)), "longest");
        assert!(!is_app_key(""), "empty");
        assert!(!is_app_key(&"k".repeat(65)), "too long");
        assert!(!is_app_key("abc 123"), "space");
        assert!(!is_app_key("abc-123"), "dash");
        assert!(!is_app_key("clé"), "not ASCII");
    }

    #[test]
    fn the_problem_has_a_stable_wire_name_and_may_be_absent() {
        let mut wire = json!({"remote": "folder", "phase": {"phase": "error", "detail": "x"},
            "pending": 0, "conflicts": 0, "last_success": null});
        let mut status: SyncStatus = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(status.problem, None, "absent");
        assert_eq!(serde_json::to_value(&status).unwrap(), wire, "left out");
        status.problem = Some(SyncProblem::LocationMissing);
        wire["problem"] = json!("location_missing");
        assert_eq!(serde_json::to_value(&status).unwrap(), wire, "named");
    }
}
