//! The unlock screen (`/unlock`), outside the shell.
//!
//! No vault: a welcome, then creating one
//! (passphrase, then the 24 recovery words). Locked: the passphrase, or the recovery words
//! with a new passphrase. Once the vault is open it returns to where the writer was.

pub mod create;
pub mod locked;
pub mod recover;
pub mod rules;
pub mod welcome;
pub mod words;

use leptos::prelude::{
    ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoAny, IntoView, Memo, RwSignal,
    Set, Show, With, component, view,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_api::SessionState;

use crate::components::Icon;
use crate::state::{AppState, use_app};

/// Which part of the screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The welcome (no vault) or the passphrase (locked).
    Start,
    /// Choosing the passphrase of a new vault.
    Create,
    /// The new vault's recovery words.
    Words,
    /// Recovering with the 24 words.
    Recover,
}

impl Step {
    /// Whether an open vault sends the writer on: not while making a new one.
    pub const fn may_leave(self) -> bool {
        matches!(self, Self::Start | Self::Recover)
    }
}

/// The unlock screen.
#[component]
pub fn Unlock() -> impl IntoView {
    let app = use_app();
    let step = RwSignal::new(Step::Start);
    let words = RwSignal::new(Vec::<String>::new());
    leave_when_open(app, step);
    let shown = Memo::new(move |_| {
        (
            step.get(),
            app.session.with(|s| s.as_ref().map(|s| s.state)),
        )
    });
    let synthetic = move || {
        app.session
            .with(|s| s.as_ref().is_some_and(|s| s.synthetic))
    };
    view! {
        <main class="wa-unlock">
            <div class="wa-unlock__panel">
                <Brand />
                {move || match shown.get() {
                    (Step::Create, _) => view! { <create::Create step=step words=words /> }.into_any(),
                    (Step::Words, _) => view! { <words::Words words=words /> }.into_any(),
                    (Step::Recover, _) => view! { <recover::Recover step=step /> }.into_any(),
                    (Step::Start, Some(SessionState::NoVault)) => {
                        view! { <welcome::Welcome step=step /> }.into_any()
                    },
                    (Step::Start, Some(SessionState::Locked)) => {
                        view! { <locked::Locked step=step /> }.into_any()
                    },
                    (Step::Start, Some(SessionState::Unlocked) | None) => ().into_any(),
                }}
                <Show when=synthetic>
                    <p class="wa-unlock__demo">"Synthetic demo vault"</p>
                </Show>
            </div>
        </main>
    }
}

/// The name, the mark and the promise.
#[component]
fn Brand() -> impl IntoView {
    view! {
        <header class="wa-unlock__brand">
            <span class="wa-unlock__mark">
                <Icon name="edit_note" />
            </span>
            <h1 class="wa-unlock__name">"Writer Aid"</h1>
            <p class="wa-unlock__promise">"Your words, encrypted, on your devices."</p>
        </header>
    }
}

/// Leaves for where the writer was once the vault is open, except while a new vault is made:
/// its words must be seen first, and the backend may announce the open vault before the
/// create call returns them.
fn leave_when_open(app: AppState, step: RwSignal<Step>) {
    let navigate = use_navigate();
    Effect::new(move |_| {
        if app.unlocked() && step.get().may_leave() {
            let target = app
                .return_to
                .get_untracked()
                .unwrap_or_else(|| "/".to_owned());
            app.return_to.set(None);
            navigate(
                &target,
                NavigateOptions {
                    replace: true,
                    ..NavigateOptions::default()
                },
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::Step;

    #[test]
    fn a_new_vault_stays_until_its_words_are_kept() {
        assert!(
            !Step::Create.may_leave(),
            "the create call may still be running"
        );
        assert!(!Step::Words.may_leave(), "the words are on screen");
        assert!(Step::Start.may_leave(), "a plain unlock");
        assert!(Step::Recover.may_leave(), "a recovery");
    }
}
