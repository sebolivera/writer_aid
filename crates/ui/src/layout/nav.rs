//! The shell's navigation: the rail (medium and expanded windows) and the bottom bar.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, Get, IntoView, OnAttribute, Signal,
    Update, component, view,
};

use super::places::{BAR, Destination, Place, RAIL};
use super::{ListPane, Shell};
use crate::components::{Fab, Icon, IconButton, NavBar, NavItem, NavRail, SyncChip};
use crate::state::{AppState, use_app};

/// The rail: list toggle and Capture, the destinations, then sync, settings and lock.
#[component]
pub fn Rail(
    /// The shell it belongs to.
    shell: Shell,
) -> impl IntoView {
    let app = use_app();
    let items = RAIL
        .iter()
        .map(|dest| item(*dest, shell, app, true))
        .collect_view();
    view! {
        <NavRail top=move || view! { <RailTop shell=shell /> } end=move || view! { <RailEnd shell=shell /> }>
            {items}
        </NavRail>
    }
}

/// The bottom navigation bar of compact windows.
#[component]
pub fn Bar(
    /// The shell it belongs to.
    shell: Shell,
) -> impl IntoView {
    let app = use_app();
    view! { <NavBar>{BAR.iter().map(|dest| item(*dest, shell, app, false)).collect_view()}</NavBar> }
}

#[component]
fn RailTop(shell: Shell) -> impl IntoView {
    view! {
        <IconButton
            icon="format_list_bulleted"
            label="Show or hide the page list"
            pressed=Signal::derive(move || shell.list_open.get())
            on:click=move |_| shell.list_open.update(|open| *open = !*open)
        />
        <Fab icon="edit_note" label="Capture" href="/capture" class="wa-rail__fab" />
    }
}

#[component]
fn RailEnd(shell: Shell) -> impl IntoView {
    let app = use_app();
    view! {
        <SyncChip compact=true />
        <NavItem
            href="/settings"
            icon="settings"
            label="Settings"
            rail=true
            current=Signal::derive(move || shell.place.get() == Place::Settings)
        />
        <button type="button" class="wa-rail__item" on:click=move |_| app.lock_now()>
            <span class="wa-rail__indicator">
                <Icon name="lock" />
            </span>
            "Lock"
        </button>
    }
}

fn item(dest: Destination, shell: Shell, app: AppState, rail: bool) -> impl IntoView {
    let current = Signal::derive(move || is_current(dest.place, shell));
    let badge = Signal::derive(move || (dest.place == Place::Inbox).then(|| app.inbox_count.get()));
    view! {
        <NavItem href=dest.href icon=dest.icon label=dest.label current=current badge=badge rail=rail />
    }
}

/// Whether a destination is where the writer is; a page counts for its list.
fn is_current(place: Place, shell: Shell) -> bool {
    let here = shell.place.get();
    if here == Place::Page {
        let list = shell.list.get();
        (place == Place::Binder && list == ListPane::Binder)
            || (place == Place::Wiki && list == ListPane::Wiki)
    } else {
        place == here || (place == Place::Wiki && here == Place::Relationships)
    }
}
