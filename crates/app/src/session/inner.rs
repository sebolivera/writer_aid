//! The state behind the session lock.

use std::sync::Arc;

use wa_api::{SessionState, Settings};
use wa_domain::Timestamp;
use wa_sync::Remote;
use wa_sync::dropbox::{Pkce, RefreshToken};

use super::{Obey, Unlocked};
use crate::files::DeviceInfo;
use crate::sync::{RemoteConfig, SyncInfo};

/// The mutable state behind [`SessionManager::inner`](super::SessionManager::inner).
pub(crate) struct Inner {
    /// Where the session stands.
    pub(crate) session: Session,
    /// This device.
    pub(crate) device: DeviceInfo,
    /// This device's preferences.
    pub(crate) settings: Settings,
    /// The configured remote.
    pub(crate) remote: RemoteConfig,
    /// Sync bookkeeping.
    pub(crate) sync: SyncInfo,
    /// When the UI last called.
    pub(crate) activity: Timestamp,
    /// Since when the app is in the background (mobile).
    pub(crate) background: Option<Timestamp>,
    /// A Dropbox sign-in under way; unlike tokens it outlives a lock (`sync/dropbox.rs`).
    pub(crate) login: Option<Arc<Login>>,
    /// The Dropbox refresh token, while unlocked or until it can be sealed.
    pub(crate) token: Option<RefreshToken>,
    /// Whether `token` is sealed on disk too, so it may be dropped at lock.
    pub(crate) token_sealed: bool,
    /// The remote, kept between rounds so it keeps its access token; dropped at lock.
    pub(crate) live: Option<Box<dyn Remote + Send>>,
    /// How many times the vault was locked; a remote opened before a lock is dropped.
    pub(crate) locks: u64,
    /// Another device asked this one to lock; dropped at lock (ADR 0020).
    pub(crate) obey: Option<Obey>,
    /// A request this device obeyed before its changes left: answered after the next
    /// round that sends them all, even in a later session.
    pub(crate) owed: Option<wa_domain::LockOrder>,
    /// Text shared from other apps, held in RAM until an unlock files it (ADR 0024).
    pub(crate) shared: crate::shared::Shared,
    /// How far a re-key running now got (ADR 0020).
    pub(crate) rekey: crate::rekey::Progress,
}

/// A Dropbox sign-in between `sync.dropbox_begin` and `sync.dropbox_finish`.
pub(crate) struct Login {
    /// The writer's Dropbox app key.
    pub(crate) app_key: String,
    /// The PKCE verifier, kept in memory only and wiped when dropped.
    pub(crate) pkce: Pkce,
    /// When it began; it expires after ten minutes.
    pub(crate) started: Timestamp,
}

/// Where the session stands.
pub(crate) enum Session {
    /// No vault on this device yet.
    NoVault,
    /// A vault exists; its keys are not in memory.
    Locked,
    /// The vault is open.
    Unlocked(Box<Unlocked>),
}

impl Session {
    /// The state as the UI names it.
    pub(crate) const fn state(&self) -> SessionState {
        match self {
            Self::NoVault => SessionState::NoVault,
            Self::Locked => SessionState::Locked,
            Self::Unlocked(_) => SessionState::Unlocked,
        }
    }

    /// The open vault, if any.
    pub(crate) fn unlocked_mut(&mut self) -> Option<&mut Unlocked> {
        match self {
            Self::Unlocked(unlocked) => Some(unlocked),
            Self::NoVault | Self::Locked => None,
        }
    }
}
