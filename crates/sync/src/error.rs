//! The crate's one error type.

use std::io;
use std::path::Path;

/// Why a sync step or remote call failed. Messages name vault paths or file names, never
/// the folders they are in (those can hold the writer's name) and never file contents.
#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    /// The remote file at this vault-relative path is not at the expected revision; nothing
    /// was written.
    #[error("remote file changed meanwhile: {0}")]
    Conflict(String),
    /// The remote has no such vault-relative path.
    #[error("remote file not found: {0}")]
    NotFound(String),
    /// The remote cannot be reached now: no network, rate limit or server trouble.
    #[error("remote unreachable: {0}")]
    Offline(String),
    /// The remote refused the credentials; the user has to connect again.
    #[error("remote refused the credentials")]
    Auth,
    /// The remote refuses to give this one file, as Dropbox does for a file it restricts.
    /// The other files can still sync.
    #[error("remote file cannot be downloaded: {path} ({reason})")]
    Unreadable {
        /// Its vault-relative path.
        path: String,
        /// Why, as the remote put it: a status or error tag, never file contents.
        reason: String,
    },
    /// The remote answered something this client does not understand.
    #[error("unexpected remote response: {0}")]
    Protocol(String),
    /// A file or folder could not be read or written.
    #[error("cannot access {path}")]
    Io {
        /// The name of the file or folder, without the folders it is in.
        path: String,
        /// The operating system's reason.
        #[source]
        source: io::Error,
    },
    /// The sync state file with this name is damaged or from an unknown version.
    #[error("sync state unreadable: {0}")]
    State(String),
    /// The remote lost its `vault.json` or its whole folder: it looks wiped, unmounted or
    /// replaced. Nothing was changed on either side.
    #[error("the sync location looks empty or disconnected; nothing was changed")]
    Vanished,
    /// A [`ConflictSink`](crate::ConflictSink) refused what the remote holds.
    #[error("the remote holds something that does not belong to this vault")]
    Refused,
    /// The operating system could not provide random bytes.
    #[error("no randomness available")]
    Random(#[source] getrandom::Error),
}

/// The error a [`Remote`](crate::Remote) returns: the same type as [`SyncError`].
///
/// Remotes use the `Conflict`, `NotFound`, `Offline`, `Auth`, `Protocol` and `Io` variants.
pub type RemoteError = SyncError;

impl SyncError {
    /// An [`SyncError::Io`] for `path`, which keeps only its file name.
    pub fn io(path: &Path, source: io::Error) -> Self {
        Self::Io {
            path: file_name(path),
            source,
        }
    }

    /// A [`SyncError::State`] for the state file `path`.
    pub(crate) fn state(path: &Path) -> Self {
        Self::State(file_name(path))
    }

    /// A [`SyncError::Unreadable`] for `path`.
    pub fn unreadable(path: &str, reason: &str) -> Self {
        Self::Unreadable {
            path: path.to_owned(),
            reason: reason.to_owned(),
        }
    }

    /// A [`SyncError::Conflict`] for `path`.
    pub(crate) fn conflict(path: &str) -> Self {
        Self::Conflict(path.to_owned())
    }

    /// A [`SyncError::NotFound`] for `path`.
    pub(crate) fn not_found(path: &str) -> Self {
        Self::NotFound(path.to_owned())
    }
}

/// The last part of `path`, never the folders above it.
fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// Unix only: the test makes a file unreadable by its mode.
#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;

    use wa_vault::fsx::write_atomic;

    use crate::{FolderRemote, Remote as _, SyncState};

    /// What an error shows in a message, a log line or a debug print.
    fn shown(err: &super::SyncError) -> String {
        format!("{err} {err:?}")
    }

    #[test]
    fn errors_name_files_but_never_the_folders_they_are_in() {
        let dir = tempfile::tempdir().unwrap();
        let secret = dir.path().to_str().unwrap();
        let place = dir.path().join("place");
        let file = place.join("pages").join("00000000000000000000000001.wa");
        write_atomic(&file, b"x").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        let unreadable = FolderRemote::new(&place)
            .get("pages/00000000000000000000000001.wa")
            .unwrap_err();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let state = dir.path().join("sync-state.json");
        write_atomic(&state, b"{ damaged").unwrap();
        let damaged = SyncState::load(&state).unwrap_err();
        for err in [unreadable, damaged] {
            let text = shown(&err);
            assert!(!text.contains(secret), "{text}");
            assert!(text.contains(".wa") || text.contains(".json"), "{text}");
        }
    }
}
