//! App-wide reactive state, shared through context.
//!
//! Session, settings, sync, titles, toasts and overlays. Get it with [`use_app`] in a component body (never in a handler);
//! it is `Copy`, so move it into closures and `spawn_local` blocks freely.

pub mod app_key;
pub mod attempt;
pub mod dictionary;
pub mod linking;
pub mod overlays;
pub mod sprint;
pub mod toasts;
pub mod window;

use std::rc::Rc;

use leptos::prelude::{
    Get, GetUntracked, GetValue, LocalStorage, RwSignal, Set, StoredValue, Update, With,
    WithUntracked, provide_context, use_context,
};
use leptos::task::spawn_local;
use wa_api::{
    AllTitles, ApiError, Call, GetSession, GetSettings, ListInbox, LockVault, SessionState,
    SessionStatus, SetSettings, Settings, SyncStatus, Theme, TitleEntry,
};
use wa_domain::PageId;

pub use self::dictionary::{Dictionary, use_dictionary};
pub use self::linking::{Linking, use_linking};
pub use self::overlays::{BackHook, Overlays};
pub use self::sprint::{Sprints, use_sprint};
pub use self::toasts::{Toast, Toasts};
pub use self::window::WindowClass;
use crate::backend::{self, LocalFuture};

/// A save to finish before the vault locks (the editor sets one while a page is open).
pub type BeforeLock = Rc<dyn Fn() -> LocalFuture<()>>;

/// Everything screens share. Each field is a cheap handle, so the whole state is `Copy`.
#[derive(Clone, Copy, Debug)]
pub struct AppState {
    /// Where the session stands; `None` until the backend first answered.
    pub session: RwSignal<Option<SessionStatus>>,
    /// This device's preferences.
    pub settings: RwSignal<Settings>,
    /// A theme forced by `?theme=` (screenshots); it wins over the settings.
    pub theme_override: Option<Theme>,
    /// Whether the system asks for dark colors (followed by the `System` theme).
    pub system_dark: RwSignal<bool>,
    /// The latest sync status, from replies and `sync` events.
    pub sync: RwSignal<Option<SyncStatus>>,
    /// Every live page's title, for links; refresh with [`AppState::refresh_titles`].
    pub titles: RwSignal<Vec<TitleEntry>>,
    /// The page open in the editor, if any.
    pub current_page: RwSignal<Option<PageId>>,
    /// Captures waiting in the inbox (the rail badge).
    pub inbox_count: RwSignal<u32>,
    /// Where to go back to after unlocking.
    pub return_to: RwSignal<Option<String>>,
    /// The window width class.
    pub window: RwSignal<WindowClass>,
    /// Whether the on-screen keyboard is open.
    pub keyboard: RwSignal<bool>,
    /// Snackbar messages.
    pub toasts: Toasts,
    /// Open dialogs, sheets and menus, for the Android back button.
    pub overlays: Overlays,
    /// A save that [`AppState::lock_now`] awaits before locking.
    pub before_lock: StoredValue<Option<BeforeLock>, LocalStorage>,
}

/// The app state from context. Without a provider (never in the app) it makes a fresh one.
pub fn use_app() -> AppState {
    use_context::<AppState>().unwrap_or_else(|| {
        let app = AppState::new(None);
        provide_context(app);
        app
    })
}

impl AppState {
    /// Fresh state; `theme_override` comes from `?theme=`.
    pub fn new(theme_override: Option<Theme>) -> Self {
        Self {
            session: RwSignal::new(None),
            settings: RwSignal::new(Settings::default()),
            theme_override,
            system_dark: RwSignal::new(false),
            sync: RwSignal::new(None),
            titles: RwSignal::new(Vec::new()),
            current_page: RwSignal::new(None),
            inbox_count: RwSignal::new(0),
            return_to: RwSignal::new(None),
            window: RwSignal::new(WindowClass::default()),
            keyboard: RwSignal::new(false),
            toasts: Toasts::default(),
            overlays: Overlays::default(),
            before_lock: StoredValue::new_local(None),
        }
    }

    /// Sends a call. [`ApiError::Locked`] also marks the session locked, which sends the
    /// writer to `/unlock`.
    pub fn call<C>(self, call: &C) -> LocalFuture<Result<C::Reply, ApiError>>
    where
        C: Call,
        C::Reply: 'static,
    {
        let sent = backend::call(call);
        Box::pin(async move {
            let reply = sent.await;
            if matches!(reply, Err(ApiError::Locked)) {
                self.set_state(SessionState::Locked);
            }
            reply
        })
    }

    /// Where the session stands, if known (untracked).
    pub fn session_state(self) -> Option<SessionState> {
        self.session
            .with_untracked(|status| status.as_ref().map(|s| s.state))
    }

    /// Whether the vault is open (tracked).
    pub fn unlocked(self) -> bool {
        self.session.with(|status| {
            status
                .as_ref()
                .is_some_and(|s| s.state == SessionState::Unlocked)
        })
    }

    /// Whether dark colors are showing (tracked).
    pub fn dark(self) -> bool {
        match self
            .theme_override
            .unwrap_or_else(|| self.settings.with(|s| s.theme))
        {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => self.system_dark.get(),
        }
    }

    /// Asks the backend where the session stands; after an unlock, loads the shared lists.
    pub fn refresh_session(self) {
        spawn_local(async move {
            match self.call(&GetSession).await {
                Ok(status) => {
                    let unlocked = status.state == SessionState::Unlocked;
                    self.sync.set(status.sync.clone());
                    self.session.set(Some(status));
                    if unlocked {
                        self.refresh_titles();
                        self.refresh_inbox();
                    }
                },
                Err(error) => self.toasts.error(&error),
            }
        });
    }

    /// Reloads [`AppState::sync`] (after a save that may have kept a conflict copy); new
    /// conflicts also reload the titles.
    pub fn refresh_sync(self) {
        spawn_local(async move {
            if let Ok(status) = self.call(&GetSession).await {
                let count = |sync: Option<&SyncStatus>| sync.map_or(0, |s| s.conflicts);
                let before = self.sync.with_untracked(|sync| count(sync.as_ref()));
                let more = count(status.sync.as_ref()) > before;
                self.sync.set(status.sync);
                if more {
                    self.refresh_titles();
                }
            }
        });
    }

    /// Loads this device's settings.
    pub fn load_settings(self) {
        spawn_local(async move {
            match self.call(&GetSettings).await {
                Ok(settings) => self.settings.set(settings),
                Err(error) => self.toasts.error(&error),
            }
        });
    }

    /// Changes the settings: shown at once, then saved.
    pub fn edit_settings(self, edit: impl FnOnce(&mut Settings)) {
        let mut settings = self.settings.get_untracked();
        edit(&mut settings);
        self.settings.set(settings.clone());
        spawn_local(async move {
            if let Err(error) = self.call(&SetSettings { settings }).await {
                self.toasts.error(&error);
            }
        });
    }

    /// Reloads [`AppState::titles`]; call it after creating, renaming or trashing pages.
    pub fn refresh_titles(self) {
        spawn_local(async move {
            if let Ok(titles) = self.call(&AllTitles).await {
                self.titles.set(titles);
            }
        });
    }

    /// Reloads [`AppState::inbox_count`]; call it after a capture or filing.
    pub fn refresh_inbox(self) {
        spawn_local(async move {
            if let Ok(captures) = self.call(&ListInbox).await {
                self.inbox_count
                    .set(u32::try_from(captures.len()).unwrap_or(u32::MAX));
            }
        });
    }

    /// Finishes pending saves, locks the vault and goes to the unlock screen.
    pub fn lock_now(self) {
        let flush = self.before_lock.get_value();
        spawn_local(async move {
            if let Some(flush) = flush {
                flush().await;
            }
            match self.call(&LockVault).await {
                Ok(()) => self.set_state(SessionState::Locked),
                Err(error) => self.toasts.error(&error),
            }
        });
    }

    /// Records a new session state without asking the backend.
    fn set_state(self, state: SessionState) {
        self.session.update(|status| match status {
            Some(status) => status.state = state,
            None => self.refresh_session(),
        });
    }
}
