//! Text shared from other apps and the "New capture" shortcut (Android, ADR 0024).
//!
//! Asks the app with `share.take` at start, each time the page becomes visible again and
//! after each unlock: filed captures get a snackbar, held text a note on the lock screen,
//! and the shortcut opens `/capture` (after the unlock, through `return_to`).

use leptos::ev;
use leptos::prelude::{
    Effect, IntoView, RwSignal, Set, component, document, provide_context, use_context,
    window_event_listener,
};
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_api::{SharedReport, TakeShared};
use web_sys::VisibilityState;

use crate::state::{AppState, use_app};

/// How many shared texts wait in memory for an unlock; from context (see [`provide_held`]).
#[derive(Clone, Copy, Debug)]
pub struct Held(pub RwSignal<u32>);

/// Makes [`Held`] available below; called once by the app root.
pub fn provide_held() {
    provide_context(Held(RwSignal::new(0)));
}

/// [`Held`] from context; a fresh one without a provider (never in the app).
pub fn use_held() -> Held {
    use_context::<Held>().unwrap_or_else(|| Held(RwSignal::new(0)))
}

/// Watches for shared text; renders nothing. Must sit inside the router.
#[component]
pub fn SharedText() -> impl IntoView {
    let app = use_app();
    let held = use_held();
    let navigate = use_navigate();
    let open_capture = move || {
        navigate("/capture", NavigateOptions::default());
    };
    let take = move || take(app, held, open_capture.clone());
    Effect::new({
        let take = take.clone();
        move |was: Option<bool>| {
            let unlocked = app.unlocked();
            if was != Some(unlocked) {
                take();
            }
            unlocked
        }
    });
    window_event_listener(ev::visibilitychange, move |_| {
        if document().visibility_state() == VisibilityState::Visible {
            take();
        }
    });
}

/// Sends `share.take` and tells the writer what happened.
fn take(app: AppState, held: Held, open_capture: impl Fn() + 'static) {
    spawn_local(async move {
        let Ok(report) = app.call(&TakeShared).await else {
            return;
        };
        held.0.set(report.held);
        tell(app, report);
        if report.open_capture {
            open_capture();
        }
    });
}

fn tell(app: AppState, report: SharedReport) {
    if report.filed == 1 {
        app.toasts.show("Shared text added to the Inbox.");
    } else if report.filed > 1 {
        app.toasts
            .show(format!("{} shared texts added to the Inbox.", report.filed));
    }
    if report.dropped > 0 {
        app.toasts.show(format!(
            "{} older shared texts were dropped: at most 50 wait for an unlock.",
            report.dropped
        ));
    }
    if report.filed > 0 {
        app.refresh_inbox();
    }
}
