//! The root: state, theme and platform glue, the router, the session guard, the snackbar.

use leptos::prelude::{
    Effect, Get, GetUntracked, IntoView, RwSignal, Set, With, component, provide_context, view,
};
use leptos_router::components::{ParentRoute, Route, Router, Routes};
use leptos_router::hooks::{use_location, use_navigate};
use leptos_router::{NavigateOptions, path};
use wa_api::SessionState;

use crate::components::Snackbars;
use crate::layout::AppShell;
use crate::screens::NotFound;
use crate::screens::binder::BinderScreen;
use crate::screens::capture::CaptureScreen;
use crate::screens::continuity::{self, ContinuityScreen};
use crate::screens::desk::Desk;
use crate::screens::desk::sync::SyncScreen;
use crate::screens::gallery::Gallery;
use crate::screens::inbox::Inbox;
use crate::screens::marks::MarksScreen;
use crate::screens::page::{PageScreen, saver};
use crate::screens::read::ReadScreen;
use crate::screens::relations::RelationsScreen;
use crate::screens::search::Search;
use crate::screens::settings::SettingsScreen;
use crate::screens::settings::licenses::LicensesScreen;
use crate::screens::timeline::TimelineScreen;
use crate::screens::timeline::calendar::CalendarScreen;
use crate::screens::unlock::Unlock;
use crate::screens::wiki::WikiScreen;
use crate::screens::wiki::names::{self, NameHarvest};
use crate::shared::SharedText;
use crate::state::{AppState, BackHook, Linking, Sprints, use_app, use_dictionary};
use crate::{platform, start, theme};

/// The whole app.
#[component]
pub fn App() -> impl IntoView {
    let app = AppState::new(start::theme(&start::search()));
    provide_context(app);
    provide_context(Linking::default());
    let _dictionary = use_dictionary();
    theme::follow(app);
    let on_back = BackHook::default();
    provide_context(on_back);
    platform::start(app, on_back);
    app.refresh_session();
    app.load_settings();
    let sprint = Sprints::default();
    provide_context(sprint);
    crate::shared::provide_held();
    sprint.preview(app);
    view! {
        <Router>
            <SessionGuard />
            <SharedText />
            <Routes fallback=|| view! { <NotFound /> }>
                <Route path=path!("/unlock") view=Unlock />
                <ParentRoute path=path!("") view=AppShell>
                    <Route path=path!("") view=Desk />
                    <Route path=path!("binder") view=BinderScreen />
                    <Route path=path!("wiki") view=WikiScreen />
                    <Route path=path!("wiki/names") view=NameHarvest />
                    <Route path=path!("page/:id") view=PageScreen />
                    <Route path=path!("relationships") view=RelationsScreen />
                    <Route path=path!("search") view=Search />
                    <Route path=path!("inbox") view=Inbox />
                    <Route path=path!("read") view=ReadScreen />
                    <Route path=path!("marks") view=MarksScreen />
                    <Route path=path!("capture") view=CaptureScreen />
                    <Route path=path!("settings") view=SettingsScreen />
                    <Route path=path!("settings/licenses") view=LicensesScreen />
                    <Route path=path!("sync") view=SyncScreen />
                    <Route path=path!("timeline") view=TimelineScreen />
                    <Route path=path!("continuity") view=ContinuityScreen />
                    <Route path=path!("timeline/calendar") view=CalendarScreen />
                    <Route path=path!("gallery") view=Gallery />
                </ParentRoute>
            </Routes>
            <Snackbars />
        </Router>
    }
}

/// Sends the writer to `/unlock` whenever the vault is not open, remembering where they were;
/// once it opens again, sends the saves that waited for it.
#[component]
fn SessionGuard() -> impl IntoView {
    let app = use_app();
    let navigate = use_navigate();
    let location = use_location();
    Effect::new(move |was: Option<bool>| {
        let unlocked = app.unlocked();
        if unlocked && was == Some(false) {
            saver::retry(app);
        }
        if !unlocked {
            names::forget();
            continuity::forget();
        }
        unlocked
    });
    Effect::new(move |_| {
        let asked = app.session.with(|status| {
            let open = status
                .as_ref()
                .filter(|s| s.state == SessionState::Unlocked)?;
            open.lock_asked_by.clone()
        });
        if let Some(by) = asked {
            app.toasts.show(lock_asked_text(&by));
            app.lock_now();
        }
    });
    let told = RwSignal::new(None);
    Effect::new(move |_| {
        let rekeyed = app.session.with(|status| {
            let open = status
                .as_ref()
                .filter(|s| s.state == SessionState::Unlocked)?;
            open.rekeyed
        });
        if rekeyed.is_some() && rekeyed != told.get_untracked() {
            told.set(rekeyed);
            app.toasts.show(REKEYED.to_owned());
        }
    });
    Effect::new(move |_| {
        let Some(state) = app.session.with(|s| s.as_ref().map(|s| s.state)) else {
            return;
        };
        let path = location.pathname.get();
        if state != SessionState::Unlocked && path != "/unlock" {
            app.return_to.set(Some(path));
            navigate(
                "/unlock",
                NavigateOptions {
                    replace: true,
                    ..NavigateOptions::default()
                },
            );
        }
    });
}

/// What the writer reads, once, while a re-key on another device waits to be followed.
const REKEYED: &str = "This vault was re-keyed on another device. Sync waits: lock, then \
     unlock with the new passphrase. What you write here comes along";

/// What the writer reads when another device asked this one to lock.
fn lock_asked_text(by: &str) -> String {
    if by.trim().is_empty() {
        "Another device asked this one to lock: your text was saved".to_owned()
    } else {
        format!("{by} asked this device to lock: your text was saved")
    }
}
