//! The session: no vault, locked, or unlocked with the decrypted workspace in memory.
//!
//! [`SessionManager`] answers the calls the shell handles itself and hands the rest to the
//! workspace. It never touches Tauri, so tests drive it on temporary folders.

mod reply;
mod state;
mod unlocked;
mod vault;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use wa_api::{
    ApiError, Call, ConnectFolder, CreateVault, DisconnectRemote, DropboxBegin, DropboxFinish,
    ExportToFolder, GetSession, GetSettings, LockVault, RecoverVault, Request, SessionState,
    SessionStatus, SetSettings, Settings, SyncNow, SyncStatus, UnlockVault,
};
use wa_domain::Timestamp;
use wa_sync::dropbox::{Pkce, RefreshToken};
use wa_vault::Vault;

use self::reply::{reply, secret};
pub(crate) use self::state::{check_idle, emit_session, outside_path};
pub(crate) use self::unlocked::{Unlocked, is_open_conflict};
pub(crate) use self::vault::lock_inner;
use crate::clock::Clock;
use crate::error::AppError;
use crate::fence::Fence;
use crate::files::{self, DeviceInfo};
use crate::paths::Paths;
use crate::sync::{self, RemoteConfig, SyncInfo};

/// What the UI hears without asking: the events `session` and `sync`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// The session changed: unlocked, locked, or a vault arrived by sync.
    Session(SessionStatus),
    /// A sync round started or ended.
    Sync(SyncStatus),
}

/// Delivers [`Event`]s; the shell forwards them to the webview.
pub(crate) type Notify = Box<dyn Fn(Event) + Send + Sync>;

/// Owns the session and answers the calls the shell handles itself.
pub(crate) struct SessionManager {
    /// Where this installation keeps its files.
    pub(crate) paths: Paths,
    /// What this build may open.
    pub(crate) fence: Fence,
    /// The time source.
    pub(crate) clock: Clock,
    /// Everything that changes. Never held across a network call.
    pub(crate) inner: Mutex<Inner>,
    /// Held for a whole sync round, and while the remote is replaced.
    pub(crate) rounds: Mutex<()>,
    /// Held for a whole `vault.create`, so two creates never race.
    pub(crate) creating: Mutex<()>,
    notify: Notify,
    running: AtomicBool,
}

/// The mutable state behind [`SessionManager::inner`].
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
    /// A Dropbox sign-in under way.
    pub(crate) login: Option<Login>,
    /// The Dropbox refresh token, while unlocked or until it can be sealed.
    pub(crate) token: Option<RefreshToken>,
    /// Whether `token` is sealed on disk too, so it may be dropped at lock.
    pub(crate) token_sealed: bool,
    /// How many times the vault was locked; a remote opened before a lock is dropped.
    pub(crate) locks: u64,
}

/// A Dropbox sign-in between `sync.dropbox_begin` and `sync.dropbox_finish`.
pub(crate) struct Login {
    /// The writer's Dropbox app key.
    pub(crate) app_key: String,
    /// The PKCE verifier, kept in memory only.
    pub(crate) pkce: Pkce,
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

impl SessionManager {
    /// Starts on the files under `paths`, after putting back anything a crash left aside.
    pub(crate) fn start(paths: Paths, fence: Fence, notify: Notify) -> Result<Self, AppError> {
        let device = DeviceInfo::load_or_create(&paths.device())?;
        let session = if Vault::exists(&paths.vault()) {
            Session::Locked
        } else {
            Session::NoVault
        };
        let clock = Clock::default();
        let inner = Inner {
            session,
            device,
            settings: crate::settings::load(&paths.settings()),
            remote: files::read_or_default(&paths.remote(), "remote settings"),
            sync: SyncInfo::default(),
            activity: clock.now(),
            background: None,
            login: None,
            token: None,
            token_sealed: false,
            locks: 0,
        };
        Ok(Self {
            paths,
            fence,
            clock,
            inner: Mutex::new(inner),
            rounds: Mutex::new(()),
            creating: Mutex::new(()),
            notify,
            running: AtomicBool::new(true),
        })
    }

    /// Answers one UI call, which counts as activity; secret-carrying requests are wiped.
    pub(crate) fn handle(&self, request: Request) -> Result<Value, ApiError> {
        state::touch(self);
        let request = match request.name.as_str() {
            CreateVault::NAME => return secret(request, |c| vault::create(self, c)),
            UnlockVault::NAME => return secret(request, |c| vault::unlock(self, c)),
            RecoverVault::NAME => return secret(request, |c| vault::recover(self, c)),
            _ => &request,
        };
        match request.name.as_str() {
            GetSession::NAME => reply(request, |GetSession| Ok(state::status(self))),
            LockVault::NAME => reply(request, |LockVault| {
                vault::lock_now(self);
                Ok(())
            }),
            SyncNow::NAME => reply(request, |SyncNow| Ok(sync::sync_now(self))),
            ConnectFolder::NAME => reply(request, |call: ConnectFolder| {
                sync::connect_folder(self, &call.path)
            }),
            DropboxBegin::NAME => reply(request, |call: DropboxBegin| {
                sync::dropbox_begin(self, call.app_key)
            }),
            DropboxFinish::NAME => reply(request, |call: DropboxFinish| {
                sync::dropbox_finish(self, &call.code)
            }),
            DisconnectRemote::NAME => reply(request, |DisconnectRemote| sync::disconnect(self)),
            GetSettings::NAME => reply(request, |GetSettings| Ok(state::settings(self))),
            SetSettings::NAME => reply(request, |call: SetSettings| {
                state::set_settings(self, call.settings)
            }),
            ExportToFolder::NAME => reply(request, |call: ExportToFolder| {
                state::export_to_folder(self, &call.path)
            }),
            _ => state::workspace_call(self, request),
        }
    }

    /// The session lock.
    pub(crate) fn lock(&self) -> MutexGuard<'_, Inner> {
        lock_mutex(&self.inner)
    }

    /// The create lock.
    pub(crate) fn creating(&self) -> MutexGuard<'_, ()> {
        self.creating.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The round lock.
    pub(crate) fn rounds(&self) -> MutexGuard<'_, ()> {
        self.rounds.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sends an event to the UI.
    pub(crate) fn emit(&self, event: Event) {
        (self.notify)(event);
    }

    /// Whether the background threads should keep going.
    pub(crate) fn running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    /// Stops the background threads and locks, when the app exits.
    pub(crate) fn shutdown(&self) {
        self.running.store(false, Ordering::Relaxed);
        vault::lock_now(self);
    }

    /// The app went to the background (mobile).
    #[cfg(any(mobile, test))]
    pub(crate) fn backgrounded(&self) {
        let now = self.clock.now();
        self.lock().background = Some(now);
    }

    /// The app came back (mobile): locks if it was away for more than a minute.
    #[cfg(any(mobile, test))]
    pub(crate) fn foregrounded(&self) {
        check_idle(self);
        self.lock().background = None;
    }
}

/// Takes the session lock, even after a panic elsewhere poisoned it.
pub(crate) fn lock_mutex(mutex: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
