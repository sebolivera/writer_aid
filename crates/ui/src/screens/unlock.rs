//! The unlock screen (`/unlock`), outside the shell.
//!
//! No vault: a welcome, then creating one (passphrase, then the 24 recovery words) or
//! joining the one of another device (Dropbox or a folder). A join keeps its own screen
//! until the vault has arrived. Locked: the passphrase, or the recovery words
//! with a new passphrase. Once the vault is open it returns to where the writer was.

pub mod back;
pub mod create;
pub mod finish;
pub mod flow;
pub mod join;
pub mod locked;
pub mod recover;
pub mod rules;
pub mod title;
pub mod welcome;
pub mod words;

use std::rc::Rc;

use leptos::prelude::{
    ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoAny, IntoView, Memo, RwSignal,
    Set, SetValue, Show, Track, With, component, on_cleanup, use_context, view,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_api::{RemoteKind, SessionState};

use self::flow::{Flow, Part, Step, part};
use crate::backend;
use crate::components::Icon;
use crate::platform::focus;
use crate::state::{AppState, BackHook, use_app, use_linking};

/// The unlock screen.
#[component]
pub fn Unlock() -> impl IntoView {
    let app = use_app();
    let linking = use_linking();
    let flow = Flow::default();
    let step = flow.step;
    show_preview(flow);
    leave_when_open(app, step);
    greet_arrival(app, flow);
    if let Some(BackHook(on_back)) = use_context::<BackHook>() {
        on_back.set_value(Some(Rc::new(move || flow.go_back(app, linking))));
        on_cleanup(move || on_back.set_value(None));
    }
    let shown = Memo::new(move |_| {
        let state = app.session.with(|s| s.as_ref().map(|s| s.state));
        let joining = app
            .sync
            .with(|s| s.as_ref().is_some_and(|s| s.remote != RemoteKind::None));
        part(step.get(), state, joining)
    });
    Effect::new(move |before: Option<()>| {
        shown.track();
        if before.is_some() {
            focus::step_title();
        }
    });
    let compact = move || !matches!(shown.get(), Part::Welcome | Part::Locked | Part::Nothing);
    let synthetic = move || {
        app.session
            .with(|s| s.as_ref().is_some_and(|s| s.synthetic))
    };
    view! {
        <main class="wa-unlock" class:wa-unlock--compact=compact>
            <div class="wa-unlock__panel">
                <Brand />
                {move || match shown.get() {
                    Part::Welcome => view! { <welcome::Welcome step=step /> }.into_any(),
                    Part::Create => view! { <create::Create flow=flow /> }.into_any(),
                    Part::Words => view! { <words::Words words=flow.words /> }.into_any(),
                    Part::Join => view! { <join::Join flow=flow /> }.into_any(),
                    Part::Finish => view! { <finish::FinishJoin flow=flow /> }.into_any(),
                    Part::Locked => view! { <locked::Locked flow=flow /> }.into_any(),
                    Part::Recover => view! { <recover::Recover flow=flow /> }.into_any(),
                    Part::Nothing => ().into_any(),
                }}
                <Show when=synthetic>
                    <p class="wa-unlock__demo">"Synthetic demo vault"</p>
                </Show>
            </div>
        </main>
    }
}

/// Starts where the demo's `?join=` asks.
fn show_preview(flow: Flow) {
    match backend::preview().as_deref() {
        Some("form" | "empty" | "code") => flow.step.set(Step::Join),
        Some("found") => flow.joined.set(true),
        Some(_) | None => {},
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

/// When a vault arrives on a device without one, goes to the passphrase and says so. Never
/// from a vault being made here: its words come first.
fn greet_arrival(app: AppState, flow: Flow) {
    Effect::new(move |before: Option<Option<SessionState>>| {
        let now = app.session.with(|s| s.as_ref().map(|s| s.state));
        let arrived =
            before.flatten() == Some(SessionState::NoVault) && now == Some(SessionState::Locked);
        if arrived && flow.step.get_untracked().may_leave() {
            flow.joined.set(true);
            flow.step.set(Step::Start);
        }
        now
    });
}
