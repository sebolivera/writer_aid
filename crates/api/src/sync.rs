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

/// Starts linking Dropbox: the app opens the returned page in the browser.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropboxBegin {
    /// The "App key" of the writer's own Dropbox app (App folder access).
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
