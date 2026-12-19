//! The adaptive app shell, with the classes of `layout.css`.
//!
//! Compact windows show one pane, the
//! bottom navigation bar and the Capture FAB; medium and expanded windows add the rail and
//! the list pane; expanded windows can show an inspector on the right.
//!
//! Screens render in the main pane through the router's `Outlet` and shape the rest with
//! [`use_shell`]: the list pane (binder or wiki), whether it is open, the inspector
//! ([`use_inspector`]) and focus writing.

pub mod fold;
pub mod nav;
pub mod panes;
pub mod places;

use leptos::prelude::{
    AnyView, AriaAttributes, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoAny,
    IntoView, Memo, RwSignal, Set, Show, StyleAttribute, ViewFn, With, component, on_cleanup,
    provide_context, use_context, view,
};
use leptos_router::components::Outlet;
use leptos_router::hooks::use_location;
use wa_api::{Hat, LayoutPrefs};
use wa_domain::builtin;

use self::fold::FoldedStrip;
use self::panes::{Edge, Splitter};
pub use self::places::Place;
use crate::components::{Fab, FabStyle};
use crate::screens::binder::BinderPane;
use crate::screens::search::switcher::QuickSwitcher;
use crate::screens::wiki::WikiPane;
use crate::state::{AppState, WindowClass, use_app};

/// What the list pane shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListPane {
    /// The manuscript tree.
    #[default]
    Binder,
    /// The story bible.
    Wiki,
}

/// Handles screens use to shape the shell around them.
#[derive(Clone, Copy, Debug)]
pub struct Shell {
    /// Where the address points.
    pub place: Memo<Place>,
    /// What the list pane shows; follows `/binder`, `/wiki` and the open page's kind.
    pub list: RwSignal<ListPane>,
    /// Whether the list pane is open (medium and expanded windows).
    pub list_open: RwSignal<bool>,
    /// The inspector's content (expanded windows); set it with [`use_inspector`].
    pub inspector: RwSignal<Option<ViewFn>>,
    /// Focus writing: only the main pane, at any width.
    pub focus: RwSignal<bool>,
    /// The edit lens on the page editor (memory only; off at start).
    pub lens: RwSignal<bool>,
    /// The hat picked on a page this session; `None` wears `EditorPrefs.hat` (memory only).
    pub hat: RwSignal<Option<Hat>>,
    /// Pane widths and the folded Details panel; live while dragging, then kept in settings.
    pub sizes: RwSignal<LayoutPrefs>,
}

impl Shell {
    fn new(place: Memo<Place>) -> Self {
        Self {
            place,
            list: RwSignal::new(ListPane::default()),
            list_open: RwSignal::new(true),
            inspector: RwSignal::new(None),
            focus: RwSignal::new(false),
            lens: RwSignal::new(false),
            hat: RwSignal::new(None),
            sizes: RwSignal::new(LayoutPrefs::default()),
        }
    }
}

/// The shell from context; outside it (the unlock screen) a detached one that shows nothing.
pub fn use_shell() -> Shell {
    use_context::<Shell>().unwrap_or_else(|| Shell::new(Memo::new(|_| Place::Other)))
}

/// Shows `view` in the inspector while the calling component lives.
pub fn use_inspector(view: impl Fn() -> AnyView + Send + Sync + 'static) {
    let shell = use_shell();
    shell.inspector.set(Some(ViewFn::from(view)));
    on_cleanup(move || shell.inspector.set(None));
}

/// The frame around every screen of an open vault.
#[component]
pub fn AppShell() -> impl IntoView {
    let app = use_app();
    let location = use_location();
    let place = Memo::new(move |_| Place::of(&location.pathname.get()));
    let shell = Shell::new(place);
    provide_context(shell);
    follow_place(app, shell);
    panes::follow_settings(app, shell);
    fold::details_shortcut(app, shell);
    let pane = Memo::new(move |_| list_shown(app, shell).then(|| shell.list.get()));
    view! {
        <Show when=move || app.unlocked()>
            <div
                class="wa-app"
                class:wa-app--detail=move || place.get().is_detail()
                class:wa-app--inspector=move || shell.inspector.with(Option::is_some)
                class:wa-app--focus=move || shell.focus.get()
                class:wa-app--keyboard=move || app.keyboard.get()
                class:wa-app--no-list=move || !shell.list_open.get()
                class:wa-app--folded=move || shell.sizes.with(|sizes| sizes.details_folded)
                style=move || panes::style(shell.sizes.get())
            >
                <nav::Rail shell=shell />
                <section class="wa-app__list wa-pane" aria-label="Pages">
                    {move || pane.get().map(list_view)}
                    <Splitter shell=shell edge=Edge::List />
                </section>
                <main class="wa-app__main wa-pane">
                    <Outlet />
                </main>
                <aside class="wa-app__inspector wa-pane" aria-label="Details">
                    <Splitter shell=shell edge=Edge::Details />
                    <FoldedStrip shell=shell />
                    {move || shell.inspector.get().map(|view| view.run())}
                </aside>
                <nav::Bar shell=shell />
                <QuickSwitcher />
                {move || place.get().has_fab().then(|| view! {
                    <Fab icon="edit_note" label="Capture" variant=FabStyle::Ink href="/capture" class="wa-app__fab" />
                })}
            </div>
        </Show>
    }
}

fn list_view(pane: ListPane) -> AnyView {
    match pane {
        ListPane::Binder => view! { <BinderPane /> }.into_any(),
        ListPane::Wiki => view! { <WikiPane /> }.into_any(),
    }
}

/// Whether the list pane is on screen: on phones only at `/binder` and `/wiki`.
fn list_shown(app: AppState, shell: Shell) -> bool {
    if app.window.get() == WindowClass::Compact {
        !shell.place.get().is_detail()
    } else {
        shell.list_open.get() && !shell.focus.get()
    }
}

/// Points the list pane at the binder or the wiki as the writer moves around.
fn follow_place(app: AppState, shell: Shell) {
    Effect::new(move |_| {
        let next = match shell.place.get() {
            Place::Binder => Some(ListPane::Binder),
            Place::Wiki | Place::Relationships => Some(ListPane::Wiki),
            Place::Page => page_list(app),
            Place::Desk
            | Place::Search
            | Place::Inbox
            | Place::Capture
            | Place::Settings
            | Place::Other => None,
        };
        if let Some(next) = next.filter(|next| *next != shell.list.get_untracked()) {
            shell.list.set(next);
        }
    });
}

/// The list the open page belongs to, from its kind: manuscript kinds live in the binder.
fn page_list(app: AppState) -> Option<ListPane> {
    let id = app.current_page.get()?;
    let manuscript = [
        builtin::BOOK,
        builtin::PART,
        builtin::CHAPTER,
        builtin::SCENE,
    ];
    app.titles.with(|titles| {
        let entry = titles.iter().find(|entry| entry.id == id)?;
        let in_binder = manuscript.contains(&entry.kind.as_str());
        Some(if in_binder {
            ListPane::Binder
        } else {
            ListPane::Wiki
        })
    })
}
