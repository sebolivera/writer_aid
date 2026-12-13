//! The session: no vault, locked, or unlocked with the decrypted workspace in memory.
//!
//! [`SessionManager`] answers the calls the shell handles itself and hands the rest to the
//! workspace. It never touches Tauri, so tests drive it on temporary folders.

pub(crate) mod follow;
pub(crate) mod forget;
mod inner;
pub(crate) mod obey;
mod reply;
mod state;
mod unlocked;
pub(crate) mod vault;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;
use wa_api::{
    ApiError, Call, CheckForget, ConnectFolder, CreateVault, DisconnectRemote, DropboxBegin,
    DropboxFinish, DropboxPending, ExportToFolder, ForgetVault, GetSession, GetSettings,
    ImportFromFolder, LockVault, RecoverVault, RefreshPage, Request, SessionStatus, SetSettings,
    SyncNow, SyncStatus, UnlockVault, UnreadableVersions,
};
use wa_vault::Vault;

pub(crate) use self::follow::import_stale;
pub(crate) use self::inner::{Inner, Login, Session};
pub(crate) use self::obey::{Obey, before_round, notice};
pub(crate) use self::reply::{reply, secret};
pub(crate) use self::state::{check_idle, emit_session, outside_path};
pub(crate) use self::unlocked::{Unlocked, is_open_conflict};
pub(crate) use self::vault::{lock_inner, open_vault};
use crate::clock::Clock;
use crate::error::AppError;
use crate::fence::Fence;
use crate::files::{self, DeviceInfo};
use crate::paths::Paths;
use crate::rekey;
use crate::sync;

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
    /// Held for a whole sync round, while the remote is replaced, and by `vault.create`.
    pub(crate) rounds: Mutex<()>,
    /// Held for a whole `vault.create`, so two creates never race. Taken before `rounds`.
    pub(crate) creating: Mutex<()>,
    notify: Notify,
    running: AtomicBool,
}

impl SessionManager {
    /// Starts on the files under `paths`, after putting back anything a crash left aside.
    pub(crate) fn start(paths: Paths, fence: Fence, notify: Notify) -> Result<Self, AppError> {
        forget::sweep(paths.root());
        let device = DeviceInfo::load_or_create(&paths.device())?;
        let session = if Vault::exists(&paths.vault()) {
            Session::Locked
        } else {
            Session::NoVault
        };
        let clock = Clock::default();
        let remote = files::read_or_default(&paths.remote(), "remote settings");
        let inner = Inner {
            sync: sync::starting_info(&session, &remote),
            session,
            device,
            settings: crate::settings::load(&paths.settings()),
            remote,
            activity: clock.now(),
            background: None,
            login: None,
            token: None,
            token_sealed: false,
            live: None,
            locks: 0,
            obey: None,
            owed: None,
            shared: crate::shared::Shared::default(),
            rekey: rekey::Progress::default(),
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

    /// Answers one UI call; secret-carrying requests are wiped. Every call counts as
    /// activity, except the refresh the UI sends on its own after a sync round.
    pub(crate) fn handle(&self, request: Request) -> Result<Value, ApiError> {
        if request.name != RefreshPage::NAME {
            state::touch(self);
        }
        let request = match request.name.as_str() {
            CreateVault::NAME => return secret(request, |c| vault::create(self, c)),
            UnlockVault::NAME => return secret(request, |c| vault::unlock(self, c)),
            RecoverVault::NAME => return secret(request, |c| vault::recover(self, c)),
            name if name.starts_with(rekey::PREFIX) => return rekey::handle(self, request),
            _ => &request,
        };
        match request.name.as_str() {
            GetSession::NAME => reply(request, |GetSession| Ok(state::status(self))),
            LockVault::NAME => reply(request, |LockVault| {
                if !obey::obey(self) {
                    vault::lock_now(self);
                }
                Ok(())
            }),
            CheckForget::NAME => reply(request, |CheckForget| forget::check(self)),
            ForgetVault::NAME => reply(request, |call: ForgetVault| forget::forget(self, &call)),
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
            DropboxPending::NAME => {
                reply(request, |DropboxPending| Ok(sync::dropbox_pending(self)))
            },
            UnreadableVersions::NAME => reply(request, |UnreadableVersions| {
                sync::unreadable_versions(self)
            }),
            DisconnectRemote::NAME => reply(request, |DisconnectRemote| sync::disconnect(self)),
            GetSettings::NAME => reply(request, |GetSettings| Ok(state::settings(self))),
            SetSettings::NAME => reply(request, |call: SetSettings| {
                state::set_settings(self, call.settings)
            }),
            ExportToFolder::NAME => reply(request, |call: ExportToFolder| {
                state::export_to_folder(self, &call)
            }),
            ImportFromFolder::NAME => reply(request, |call: ImportFromFolder| {
                state::import_from_folder(self, &call)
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
        state::check_idle_now(self);
        self.lock().background = None;
    }
}

/// Takes the session lock, even after a panic elsewhere poisoned it.
pub(crate) fn lock_mutex(mutex: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
