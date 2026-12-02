//! One connect or vault call at a time, with the words for its error.

use leptos::prelude::{GetUntracked, RwSignal, Set};
use leptos::task::spawn_local;
use wa_api::{ApiError, Call, SessionState, SyncStatus};

use super::AppState;
use super::toasts::error_text;

/// Whether a call is running, and why the last one failed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Attempt {
    /// A call is running.
    pub busy: RwSignal<bool>,
    /// Why the last call failed.
    pub error: RwSignal<Option<String>>,
}

impl Attempt {
    /// Sends `call` unless one is running; `done` gets the outcome. A locked vault
    /// leaves no error: the unlock screen takes over.
    pub fn run<C>(
        self,
        app: AppState,
        call: &C,
        done: impl FnOnce(Result<C::Reply, ApiError>) + 'static,
    ) where
        C: Call,
        C::Reply: 'static,
    {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.error.set(None);
        let sent = app.call(call);
        spawn_local(async move {
            let reply = sent.await;
            self.busy.set(false);
            self.error.set(match &reply {
                Ok(_) | Err(ApiError::Locked) => None,
                Err(error) => Some(reason(error)),
            });
            done(reply);
        });
    }
}

/// After connecting: shows the new status and asks where the session stands (a vault may
/// have arrived).
pub fn connected(app: AppState, status: SyncStatus) {
    if app.session_state() == Some(SessionState::Unlocked) {
        app.toasts.show("Sync is connected.");
    }
    app.sync.set(Some(status));
    app.refresh_session();
}

/// Why a vault or sync call failed. These calls carry no writing and answer fixed reasons,
/// so unlike [`error_text`] it repeats them.
pub fn reason(error: &ApiError) -> String {
    match error {
        ApiError::Invalid(why) | ApiError::Sync(why) | ApiError::Unsupported(why) => sentence(why),
        ApiError::Locked
        | ApiError::NoVault
        | ApiError::BadSecret
        | ApiError::NotFound
        | ApiError::UnknownCall(_)
        | ApiError::Storage(_) => error_text(error),
    }
}

/// `text` with a capital first letter and a full stop.
pub fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|first| first.to_uppercase().to_string());
    let rest = chars.as_str().trim_end_matches('.');
    format!("{}{rest}.", first.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use wa_api::ApiError;

    use super::reason;

    #[test]
    fn fixed_reasons_read_as_sentences() {
        let invalid = ApiError::Invalid("there is no vault there yet. Check it".to_owned());
        assert_eq!(
            reason(&invalid),
            "There is no vault there yet. Check it.",
            "shown"
        );
        let storage = ApiError::Storage("/home/ann/vault".to_owned());
        assert!(!reason(&storage).contains("ann"), "no paths");
    }
}
