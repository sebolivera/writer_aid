//! Toasts: short messages shown by the snackbar, optionally with one action.

use core::time::Duration;

use leptos::prelude::{
    Callback, GetValue, RwSignal, SetValue, StoredValue, Update, With, set_timeout,
};
use wa_api::ApiError;

/// How long a toast stays without an action, and with one.
const PLAIN: Duration = Duration::from_secs(4);
const WITH_ACTION: Duration = Duration::from_secs(8);

/// One message.
#[derive(Clone, Debug)]
pub struct Toast {
    /// Identifies it for dismissal.
    pub id: u64,
    /// The words shown.
    pub text: String,
    /// An optional button, such as Undo.
    pub action: Option<ToastAction>,
}

/// The button of a toast.
#[derive(Clone, Debug)]
pub struct ToastAction {
    /// Its label, such as "Undo".
    pub label: &'static str,
    /// What it does.
    pub run: Callback<()>,
}

/// The toast queue. The snackbar shows the newest; each one leaves after a few seconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Toasts {
    list: RwSignal<Vec<Toast>>,
    next: StoredValue<u64>,
}

impl Toasts {
    /// Shows `text`.
    pub fn show(self, text: impl Into<String>) {
        self.push(text.into(), None);
    }

    /// Shows `text` with a button, such as "Moved to trash" with Undo.
    pub fn with_action(self, text: impl Into<String>, label: &'static str, run: Callback<()>) {
        self.push(text.into(), Some(ToastAction { label, run }));
    }

    /// Shows what went wrong, in plain words.
    pub fn error(self, error: &ApiError) {
        self.show(error_text(error));
    }

    /// Removes a toast.
    pub fn dismiss(self, id: u64) {
        self.list.update(|list| list.retain(|toast| toast.id != id));
    }

    /// The toast on screen (tracked).
    pub fn newest(self) -> Option<Toast> {
        self.list.with(|list| list.last().cloned())
    }

    fn push(self, text: String, action: Option<ToastAction>) {
        let id = self.next.get_value();
        self.next.set_value(id.wrapping_add(1));
        let stay = if action.is_some() { WITH_ACTION } else { PLAIN };
        self.list
            .update(|list| list.push(Toast { id, text, action }));
        set_timeout(move || self.dismiss(id), stay);
    }
}

/// A calm sentence for an error. Never repeats details that could hold writing.
pub fn error_text(error: &ApiError) -> String {
    match error {
        ApiError::Locked => "The vault is locked. Unlock it to go on.".to_owned(),
        ApiError::NoVault => "There is no vault on this device yet.".to_owned(),
        ApiError::BadSecret => "That did not unlock the vault. Check it and try again.".to_owned(),
        ApiError::NotFound => "That page is no longer there.".to_owned(),
        ApiError::Invalid(_) => "Something did not add up. Please try again.".to_owned(),
        ApiError::UnknownCall(_) => "This build cannot do that yet.".to_owned(),
        ApiError::Storage(_) => "Could not save. Check the free space, then try again.".to_owned(),
        ApiError::Sync(_) => "Sync did not finish. Your words are safe on this device.".to_owned(),
        ApiError::Unsupported(why) => format!("Not available here: {why}."),
    }
}

#[cfg(test)]
mod tests {
    use wa_api::ApiError;

    use super::error_text;

    #[test]
    fn details_stay_out_of_messages() {
        let secret = "Chapter one, where Maren";
        for error in [
            ApiError::Invalid(secret.to_owned()),
            ApiError::Storage(secret.to_owned()),
            ApiError::Sync(secret.to_owned()),
            ApiError::UnknownCall(secret.to_owned()),
        ] {
            assert!(!error_text(&error).contains(secret), "{error:?}");
        }
        assert!(
            error_text(&ApiError::Unsupported("no files".to_owned())).contains("no files"),
            "why"
        );
    }
}
