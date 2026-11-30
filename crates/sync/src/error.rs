//! The crate's one error type.

use std::io;
use std::path::{Path, PathBuf};

/// Why a sync step or remote call failed. Messages name paths, never file contents.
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
    /// The remote answered something this client does not understand.
    #[error("unexpected remote response: {0}")]
    Protocol(String),
    /// A file or folder could not be read or written.
    #[error("cannot access {}", .path.display())]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The operating system's reason.
        #[source]
        source: io::Error,
    },
    /// The sync state file at this path is damaged or from an unknown version.
    #[error("sync state unreadable: {}", .0.display())]
    State(PathBuf),
    /// The operating system could not provide random bytes.
    #[error("no randomness available")]
    Random(#[source] getrandom::Error),
}

/// The error a [`Remote`](crate::Remote) returns: the same type as [`SyncError`].
///
/// Remotes use the `Conflict`, `NotFound`, `Offline`, `Auth`, `Protocol` and `Io` variants.
pub type RemoteError = SyncError;

impl SyncError {
    /// An [`SyncError::Io`] for `path`.
    pub(crate) fn io(path: &Path, source: io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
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
