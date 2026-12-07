//! A Dropbox sign-in under way. The backend keeps the sign-in itself for a while, even
//! through a lock; this is what the screens show of it, shared so no step or screen loses it.

use leptos::prelude::{Get, GetUntracked, RwSignal, Set, provide_context, use_context};
use leptos::task::spawn_local;
use wa_api::{ApiError, DropboxBegin, DropboxFinish, DropboxPending, DropboxStart};

use super::attempt::{Attempt, connected};
use super::{AppState, app_key};
use crate::platform::focus;

/// What the screens show of the sign-in. The App key stays until the app closes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Linking {
    /// The App key of the writer's own Dropbox app.
    pub key: RwSignal<String>,
    /// Whether the writer chose their own Dropbox app over the shared one.
    pub own: RwSignal<bool>,
    /// The code Dropbox showed.
    pub code: RwSignal<String>,
    /// Whether the code step shows, not the key step.
    pub entering: RwSignal<bool>,
    /// Whether what was typed in the current step was refused.
    pub refused: RwSignal<bool>,
    /// The Dropbox page of the sign-in that waits for its code.
    pub page: RwSignal<Option<String>>,
    /// Whether the browser could not be opened, so the address must be copied.
    pub unopened: RwSignal<bool>,
    /// The running call, and why the last one failed.
    pub attempt: Attempt,
}

/// The sign-in from context, for component bodies. Without a provider (never in the app) it
/// makes a fresh one.
pub fn use_linking() -> Linking {
    use_context::<Linking>().unwrap_or_else(|| {
        let linking = Linking::default();
        provide_context(linking);
        linking
    })
}

impl Linking {
    /// Starts a sign-in; Rust opens Dropbox in the browser. Earlier codes stop working.
    pub fn begin(self, app: AppState) {
        let app_key = match app_key::built_in() {
            Some(shared) if !self.own.get_untracked() => shared.to_owned(),
            Some(_) | None => self.key.get_untracked().trim().to_owned(),
        };
        if app_key.is_empty() {
            self.entering.set(false);
            return;
        }
        self.refused.set(false);
        self.unopened.set(false);
        self.attempt
            .run(app, &DropboxBegin { app_key }, move |start| match start {
                Ok(start) => {
                    self.code.set(String::new());
                    self.show(Some(start));
                },
                Err(ApiError::Unsupported(_)) => {
                    self.code.set(String::new());
                    self.unopened.set(true);
                    self.resume(app);
                },
                Err(error) => self.refuse(&error, ".wa-dropbox__key"),
            });
    }

    /// Marks the field of the current step as refused when `error` is about what was typed,
    /// and puts the focus back in it so it can be corrected at once.
    fn refuse(self, error: &ApiError, field: &'static str) {
        let invalid = matches!(error, ApiError::Invalid(_));
        self.refused.set(invalid);
        if invalid {
            focus::return_to(field);
        }
    }

    /// Sends the typed code. A locked vault leaves everything for after the unlock. After
    /// another failure the backend says whether the sign-in still waits.
    pub fn finish(self, app: AppState) {
        let code = self.code.get_untracked().trim().to_owned();
        if code.is_empty() {
            return;
        }
        self.refused.set(false);
        self.attempt
            .run(app, &DropboxFinish { code }, move |status| match status {
                Ok(status) => {
                    self.forget();
                    connected(app, status);
                },
                Err(ApiError::Locked) => {},
                Err(error) => {
                    self.refuse(&error, ".wa-dropbox__code");
                    self.resume(app);
                },
            });
    }

    /// Asks the backend for the sign-in that waits, and shows its code step or the key.
    /// Call it once when a form appears.
    pub fn resume(self, app: AppState) {
        let asked = app.call(&DropboxPending);
        spawn_local(async move {
            if let Ok(pending) = asked.await
                && !self.attempt.busy.get_untracked()
            {
                self.show(pending);
            }
        });
    }

    /// Back to the App key. The sign-in keeps waiting: [`Linking::enter_code`] returns to it.
    pub fn change_key(self) {
        self.attempt.error.set(None);
        self.refused.set(false);
        self.entering.set(false);
    }

    /// Returns to the code of the sign-in that waits.
    pub fn enter_code(self) {
        self.attempt.error.set(None);
        self.refused.set(false);
        self.entering.set(true);
    }

    /// Whether the writer types the key of their own app (tracked): they chose to, or this
    /// build has no shared app.
    pub fn uses_own(self) -> bool {
        self.own.get() || app_key::built_in().is_none()
    }

    /// Links again with the app of the connection `stored` (its App key), never another one.
    pub fn follow(self, stored: &str) {
        let own = app_key::is_own(stored, app_key::built_in());
        if own {
            self.key.set(stored.to_owned());
        }
        self.own.set(own);
    }

    /// Whether a sign-in waits for its code (tracked).
    pub fn is_waiting(self) -> bool {
        self.page.get().is_some()
    }

    /// Drops the sign-in but keeps the key.
    pub fn forget(self) {
        self.attempt.error.set(None);
        self.show(None);
    }

    /// Shows the code step of `pending`, or the key step once nothing waits.
    fn show(self, pending: Option<DropboxStart>) {
        let page = pending.map(|start| start.authorize_url);
        if page.is_none() {
            self.code.set(String::new());
            self.unopened.set(false);
            self.refused.set(false);
        }
        let entering = page.is_some();
        self.page.set(page);
        if self.entering.get_untracked() != entering {
            self.entering.set(entering);
        }
    }
}
