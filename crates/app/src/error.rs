//! The crate's one error type, and how it reaches the UI as an [`ApiError`].

use std::io;

use wa_api::ApiError;
use wa_sync::SyncError;
use wa_vault::VaultError;

/// Everything that can go wrong in the shell. Messages never contain writing or secrets.
#[derive(Debug, thiserror::Error)]
pub(crate) enum AppError {
    /// An error already in the UI's terms.
    #[error(transparent)]
    Api(#[from] ApiError),
    /// The vault refused or failed.
    #[error(transparent)]
    Vault(#[from] VaultError),
    /// Sync or a remote failed. Its message may name files, so show [`sync_reason`] instead.
    #[error("{}", sync_reason(.0))]
    Sync(#[from] SyncError),
    /// A local file could not be read or written.
    #[error("local file access failed: {0}")]
    Io(#[from] io::Error),
    /// A local file holds something this version cannot read.
    #[error("a local file is malformed")]
    Malformed,
}

impl AppError {
    /// An [`ApiError::Invalid`] with a fixed reason.
    pub(crate) fn invalid(reason: &str) -> Self {
        Self::Api(ApiError::Invalid(reason.to_owned()))
    }

    /// An [`ApiError::Unsupported`] with a fixed reason.
    pub(crate) fn unsupported(reason: &str) -> Self {
        Self::Api(ApiError::Unsupported(reason.to_owned()))
    }
}

impl From<AppError> for ApiError {
    fn from(err: AppError) -> Self {
        match err {
            AppError::Api(api) => api,
            AppError::Vault(VaultError::BadSecret) => Self::BadSecret,
            AppError::Vault(VaultError::NotFound) => Self::NoVault,
            AppError::Vault(
                typo @ (VaultError::PhraseLength
                | VaultError::UnknownWord(_)
                | VaultError::PhraseChecksum),
            ) => Self::Invalid(typo.to_string()),
            AppError::Vault(
                format @ (VaultError::OldFormat | VaultError::NewerFormat | VaultError::Moved),
            ) => Self::Unsupported(format.to_string()),
            AppError::Vault(other) => Self::Storage(other.to_string()),
            AppError::Sync(sync) => Self::Sync(sync_reason(&sync).to_owned()),
            AppError::Io(io) => Self::Storage(io.to_string()),
            AppError::Malformed => Self::Storage(AppError::Malformed.to_string()),
        }
    }
}

/// A short reason for a sync failure without paths or contents, safe to show and log.
pub(crate) const fn sync_reason(err: &SyncError) -> &'static str {
    match err {
        SyncError::Offline(_) => "the remote cannot be reached",
        SyncError::Auth => "the remote refused the credentials: connect it again",
        SyncError::Conflict(_) | SyncError::NotFound(_) => "the remote changed during the sync",
        SyncError::Protocol(_) => "the remote answered something unexpected",
        SyncError::Unreadable {
            path: _path,
            reason: _reason,
        } => "a remote file cannot be downloaded",
        SyncError::Io {
            path: _path,
            source: _source,
        } => "a sync file could not be read or written",
        SyncError::State(_) => "the sync state file is damaged",
        SyncError::Vanished => "the sync location looks empty or disconnected; nothing was changed",
        SyncError::Refused => "the sync location holds something else than this vault",
        SyncError::Random(_) => "no randomness available",
    }
}
