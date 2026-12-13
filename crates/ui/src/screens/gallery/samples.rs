//! The gallery's sample groups.

use leptos::prelude::{
    AddAnyAttr, Callback, Children, ClassAttribute, ElementChild, IntoView, RwSignal, Set, Update,
    component, view,
};
use wa_api::Theme;
use wa_domain::Status;

use crate::components::{
    BottomSheet, Button, ButtonStyle, Card, CardStyle, Chip, ChipStyle, Dialog, EmptyState, Fab,
    FabStyle, IconButton, IconButtonStyle, ListItem, Segmented, StatusDot, Switch, TextField,
    status_name,
};
use crate::layout::fold::FoldButton;
use crate::state::use_app;

/// A titled group of samples.
#[component]
fn Group(title: &'static str, children: Children) -> impl IntoView {
    view! {
        <section class="wa-gallery__group">
            <h2 class="wa-gallery__title">{title}</h2>
            <div class="wa-gallery__row">{children()}</div>
        </section>
    }
}

/// Buttons, icon buttons, FABs, chips, segmented buttons.
#[component]
pub fn Actions() -> impl IntoView {
    let theme = RwSignal::new(Theme::System);
    let chip = RwSignal::new(true);
    view! {
        <Group title="Actions">
            <Button icon="add">"New scene"</Button>
            <Button variant=ButtonStyle::Tonal>"Snapshot"</Button>
            <Button variant=ButtonStyle::Outlined>"Export"</Button>
            <Button variant=ButtonStyle::Text>"Cancel"</Button>
            <IconButton icon="search" label="Find" />
            <IconButton icon="edit" label="Edit" variant=IconButtonStyle::Filled />
            <IconButton icon="history" label="History" variant=IconButtonStyle::Tonal />
            <IconButton icon="visibility" label="Preview" variant=IconButtonStyle::Outlined pressed=true />
            <Fab icon="edit_note" label="Capture" />
            <Fab icon="add" label="New page" variant=FabStyle::Extended />
            <Chip icon="add_link">"Link page"</Chip>
            <Chip variant=ChipStyle::Filter selected=chip on:click=move |_| chip.update(|on| *on = !*on)>"Draft"</Chip>
            <Segmented
                label="Theme"
                options=vec![(Theme::System, "System"), (Theme::Light, "Light"), (Theme::Dark, "Dark")]
                selected=theme
                on_select=move |chosen| theme.set(chosen)
            />
        </Group>
    }
}

/// Text fields and switches.
#[component]
pub fn Inputs() -> impl IntoView {
    let title = RwSignal::new(String::new());
    let find = RwSignal::new("lighthouse".to_owned());
    let link = RwSignal::new("Marren".to_owned());
    let on = RwSignal::new(true);
    view! {
        <Group title="Inputs">
            <TextField label="Title" value=title />
            <TextField label="Find" value=find icon="search" support="3 pages, 11 matches" />
            <TextField label="Link to" value=link support="No page by that name" error=true />
            <Switch checked=on on_toggle=move |value| on.set(value) label="Typewriter scrolling" />
        </Group>
    }
}

/// List rows and the four statuses.
#[component]
pub fn Lists() -> impl IntoView {
    let statuses = [Status::Idea, Status::Draft, Status::Revised, Status::Final];
    view! {
        <Group title="Lists and status">
            <div class="wa-list wa-list--inset wa-gallery__list">
                <ListItem headline="Chapter 1 · The crossing" icon="expand_more" trailing="4,210" />
                <ListItem
                    headline="The keeper’s letter"
                    supporting="Maren finds the letter her father never sent."
                    leading=|| view! { <StatusDot status=Status::Revised /> }
                    trailing="1,322"
                    href="/gallery"
                    current=true
                    depth=1
                />
                <ListItem headline="Night watch" leading=|| view! { <StatusDot status=Status::Draft /> } button=true depth=1 />
            </div>
            {statuses.map(|status| view! {
                <span class="wa-status-tag"><StatusDot status=status />{status_name(status)}</span>
            })}
        </Group>
    }
}

/// Cards and the empty state.
#[component]
pub fn Surfaces() -> impl IntoView {
    view! {
        <Group title="Surfaces">
            <Card title="Maren Holt" subtitle="Character · keeper" icon="person" variant=CardStyle::Outlined>
                <p>"Lives at North Light."</p>
            </Card>
            <Card title="Filled" variant=CardStyle::Filled><p>"A stronger surface."</p></Card>
            <Card title="Elevated" variant=CardStyle::Elevated><p>"Lifted by a shadow."</p></Card>
            <Card><p>"A plain card without a header."</p></Card>
            <EmptyState icon="inbox" title="All filed" body="Captured lines wait here until you file them." />
        </Group>
    }
}

/// Dialog, bottom sheet and toasts, opened by buttons.
#[component]
pub fn Overlays() -> impl IntoView {
    let app = use_app();
    let dialog = RwSignal::new(false);
    let sheet = RwSignal::new(false);
    let undo = Callback::new(move |()| app.toasts.show("Restored."));
    view! {
        <Group title="Overlays">
            <Button variant=ButtonStyle::Tonal on:click=move |_| dialog.set(true)>"Dialog"</Button>
            <Button variant=ButtonStyle::Tonal on:click=move |_| sheet.set(true)>"Bottom sheet"</Button>
            <Button variant=ButtonStyle::Tonal on:click=move |_| app.toasts.with_action("Scene moved to trash", "Undo", undo)>
                "Snackbar"
            </Button>
        </Group>
        <Dialog open=dialog headline="Restore Draft 3?" icon="restore_from_trash">
            <p class="wa-dialog__body">"It replaces the current text. Today’s version is kept as a snapshot."</p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| dialog.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=move |_| dialog.set(false)>"Restore"</Button>
            </div>
        </Dialog>
        <BottomSheet open=sheet title="Status of this scene">
            <div class="wa-chip-set">
                <Chip variant=ChipStyle::Filter selected=true>"Draft"</Chip>
                <Chip variant=ChipStyle::Filter>"Revised"</Chip>
            </div>
        </BottomSheet>
    }
}

/// What the gallery shows in the inspector.
#[component]
pub fn Inspector() -> impl IntoView {
    view! {
        <header class="wa-topbar"><h2 class="wa-topbar__title">"Inspector"</h2><FoldButton /></header>
        <div class="wa-pane__body wa-gallery__inspector">
            <p>"Screens fill this pane with use_inspector."</p>
        </div>
    }
}
