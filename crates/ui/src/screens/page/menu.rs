//! The page's overflow menu: read, snapshot now, freeze the draft, writing sprint, focus mode,
//! typewriter scrolling, edit lens, reading marks, plain-text export, stop for today, trash.

pub mod freeze;
pub mod stop;

use leptos::prelude::{
    AddAnyAttr, Callback, ClassAttribute, Get, GetUntracked, IntoView, LocalStorage, Memo,
    RwSignal, Set, Show, StoredValue, With, WithValue, component, view,
};
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_api::{MarksInEditor, RestorePage, TrashPage};
use wa_domain::{Behavior, PageId};

use self::freeze::FreezeDialog;
use self::stop::StopDialog;
use super::details::snapshots;
use super::editor::EditorRef;
use super::session::PageState;
use super::sprint::SprintDialog;
use super::text::behavior;
use super::{changes, hat, saver};
use crate::components::{Menu, MenuItem};
use crate::layout::use_shell;
use crate::platform;
use crate::screens::settings::backup::{Ask, BackupDialog};
use crate::state::{AppState, use_app, use_sprint};

/// Goes to an address; kept in the component so menu items stay `Copy`.
type Leave = StoredValue<Box<dyn Fn(&str)>, LocalStorage>;

/// The menu and the dialogs it opens.
#[component]
pub fn PageMenu(
    /// The page on screen.
    state: PageState,
    /// Its editor.
    editor: EditorRef,
) -> impl IntoView {
    let app = use_app();
    let sprint = use_sprint();
    let freezing = RwSignal::new(false);
    let stopping = RwSignal::new(false);
    let backup = RwSignal::new(None::<Ask>);
    let navigate = use_navigate();
    let leave: Leave = StoredValue::new_local(Box::new(move |path: &str| {
        navigate(path, NavigateOptions::default());
    }));
    let manuscript = Memo::new(move |_| {
        state.view.with(|view| {
            view.as_ref()
                .is_some_and(|v| behavior(v) == Behavior::Manuscript)
        })
    });
    view! {
        <Menu label="More">
            <MenuItem icon="visibility" label="Read" on:click=move |_| read(app, state, editor, leave) />
            <MenuItem icon="history" label="Snapshot now" on:click=move |_| snapshots::take(app, state, editor) />
            <Show when=move || manuscript.get()>
                <MenuItem icon="bookmark" label="Freeze draft…" on:click=move |_| freezing.set(true) />
            </Show>
            <MenuItem icon="edit_note" label="Writing sprint…" on:click=move |_| sprint.dialog().set(true) />
            <ModeItems />
            <hr class="wa-menu__divider" />
            <Show when=|| !platform::is_android()>
                <MenuItem icon="ios_share" label="Export as plain text…" on:click=move |_| export(app, state, editor, backup) />
            </Show>
            <MenuItem icon="dark_mode" label="Stop for today…" on:click=move |_| stopping.set(true) />
            <MenuItem
                icon="delete"
                label="Move to trash"
                danger=true
                on:click=move |_| trash(app, state, editor, leave, manuscript.get_untracked())
            />
        </Menu>
        <FreezeDialog open=freezing state=state editor=editor />
        <StopDialog open=stopping state=state editor=editor />
        <SprintDialog />
        <BackupDialog ask=backup />
    }
}

/// Saves, then asks where to export this page and what lies under it, as the binder does.
fn export(app: AppState, state: PageState, editor: EditorRef, backup: RwSignal<Option<Ask>>) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    state.flush(app, editor);
    backup.set(Some(Ask::Export(Some(id))));
}

/// Focus mode (only the text, dimmed around the current paragraph), typewriter scrolling,
/// the edit lens (Ctrl+Shift+E) and the reading marks on the text.
#[component]
fn ModeItems() -> impl IntoView {
    let app = use_app();
    let shell = use_shell();
    let focus = move || {
        let on = shell.focus.get();
        view! {
            <MenuItem
                icon=if on { "visibility" } else { "visibility_off" }
                label=if on { "Leave focus mode" } else { "Focus mode" }
                on:click=move |_| shell.focus.set(!on)
            />
        }
    };
    let typewriter = move || {
        let on = app.settings.with(|settings| settings.editor.typewriter);
        view! {
            <MenuItem
                icon=if on { "check" } else { "text_fields" }
                label="Typewriter scrolling"
                on:click=move |_| app.edit_settings(|settings| settings.editor.typewriter = !on)
            />
        }
    };
    let lens = move || {
        let on = shell.lens.get();
        view! {
            <MenuItem
                icon=if on { "check" } else { "segment" }
                label="Edit lens"
                on:click=move |_| {
                    shell.lens.set(!on);
                    if !on {
                        hat::edit(shell);
                    }
                }
            />
        }
    };
    let marks = move || {
        let on = app
            .settings
            .with(|s| s.editor.marks == MarksInEditor::Shown);
        let next = if on {
            MarksInEditor::Hidden
        } else {
            MarksInEditor::Shown
        };
        view! {
            <MenuItem
                icon=if on { "check" } else { "bookmark" }
                label="Reading marks"
                on:click=move |_| {
                    app.edit_settings(|settings| settings.editor.marks = next);
                    if !on {
                        hat::edit(shell);
                    }
                }
            />
        }
    };
    view! { {focus} {typewriter} {lens} {marks} }
}

/// Saves, then opens the reading view at this page (and what lies under it).
fn read(app: AppState, state: PageState, editor: EditorRef, leave: Leave) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    state.flush(app, editor);
    spawn_local(async move {
        saver::settled().await;
        leave.try_with_value(|go| go(&format!("/read?from={id}")));
    });
}

/// Saves, moves the page to the trash (with Undo), and goes back to its list.
fn trash(app: AppState, state: PageState, editor: EditorRef, leave: Leave, manuscript: bool) {
    let Some(id) = state.id.get_untracked() else {
        return;
    };
    let list = if manuscript { "/binder" } else { "/wiki" };
    state.flush(app, editor);
    spawn_local(async move {
        saver::settled().await;
        match app.call(&TrashPage { id }).await {
            Ok(()) => {
                changes::bump();
                app.refresh_titles();
                let undo = Callback::new(move |()| restore(app, id));
                app.toasts.with_action("Moved to trash", "Undo", undo);
                leave.try_with_value(|go| go(list));
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Takes a page back out of the trash (the snackbar's Undo).
fn restore(app: AppState, id: PageId) {
    spawn_local(async move {
        match app.call(&RestorePage { id }).await {
            Ok(()) => {
                changes::bump();
                app.refresh_titles();
                app.toasts.show("Back where it was");
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}
