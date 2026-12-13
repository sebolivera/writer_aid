//! The passphrase rows of Security: "Change passphrase", a re-key to resume or to confirm,
//! and "Remove the old folder" once a re-key is done (ADR 0020).

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, IntoView, RwSignal, Set, Show, Signal,
    component, view,
};
use leptos::task::spawn_local;
use wa_api::{GetRekey, RekeyStatus, RekeyStep, RemoveOldVault};

use super::rekey::{Flow, RekeyDialog, Stage};
use super::row::Row;
use crate::components::{Button, ButtonStyle, Dialog};
use crate::state::attempt::reason;
use crate::state::{AppState, use_app};

/// The rows, and the dialogs they open.
#[component]
pub fn PassphraseRows() -> impl IntoView {
    let app = use_app();
    let status = RwSignal::new(RekeyStatus::default());
    let flow = Flow::new(status);
    let removing = RwSignal::new(false);
    spawn_local(async move {
        if let Ok(found) = app.call(&GetRekey).await {
            status.set(found);
            match preview() {
                Some(Ok(stage)) => flow.show(stage),
                Some(Err(Removing)) => removing.set(true),
                None => {},
            }
        }
    });
    let step = move || status.get().step;
    let stopped =
        move || matches!(step(), RekeyStep::Copying | RekeyStep::Finishing) && !flow.open.get();
    let unconfirmed = move || step() == RekeyStep::Words && !flow.open.get();
    let old_folder = move || status.get().old_folder && step() == RekeyStep::Idle;
    view! {
        <Row title="Passphrase" detail="Change it, or re-key the vault so the old one opens nothing that syncs.">
            <Button variant=ButtonStyle::Tonal icon="lock" attr:disabled=move || step() != RekeyStep::Idle on:click=move |_| flow.show(Stage::Form)>"Change…"</Button>
        </Row>
        <Show when=stopped>
            <Row title="A re-key stopped" detail=Signal::derive(move || stopped_detail(step() == RekeyStep::Finishing))>
                <Button variant=ButtonStyle::Tonal on:click=move |_| flow.show(Stage::Resume)>"Resume…"</Button>
            </Row>
        </Show>
        <Show when=unconfirmed>
            <Row title="Confirm your new recovery words" detail="The re-key is done. It ends once you type back three of its new words.">
                <Button variant=ButtonStyle::Tonal on:click=move |_| flow.show(Stage::Words)>"Show words"</Button>
            </Row>
        </Show>
        <Show when=old_folder>
            <Row title="Remove the old folder" detail="The copy under the old key stays until every device has followed. Removing it frees the space, here and in the sync place.">
                <Button variant=ButtonStyle::Tonal icon="delete" on:click=move |_| removing.set(true)>"Remove…"</Button>
            </Row>
        </Show>
        <RekeyDialog flow=flow />
        <RemoveDialog open=removing status=status />
    }
}

/// What the "re-key stopped" row says: once switched it can only be finished.
fn stopped_detail(switched: bool) -> String {
    if switched {
        "The sync place already uses the new key. Resume to finish and get your new recovery words."
            .to_owned()
    } else {
        "Resume it, or cancel it: your vault is unchanged until it ends.".to_owned()
    }
}

/// Confirms, then removes the old folder; the app refuses while a device is behind.
#[component]
fn RemoveDialog(open: RwSignal<bool>, status: RwSignal<RekeyStatus>) -> impl IntoView {
    let app = use_app();
    let remove = move |_| {
        open.set(false);
        remove_old(app, status);
    };
    view! {
        <Dialog open=open headline="Remove the old folder?" icon="delete">
            <p class="wa-dialog__body">"This deletes the files under the old key, on this device and in the sync place. Older versions of the app still find the note that the vault moved."</p>
            <p class="wa-dialog__body">"A device that has not unlocked with the new passphrase could still have writing there, so this is refused until every device in the list has followed."</p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=remove>"Remove"</Button>
            </div>
        </Dialog>
    }
}

fn remove_old(app: AppState, status: RwSignal<RekeyStatus>) {
    spawn_local(async move {
        match app.call(&RemoveOldVault).await {
            Ok(found) => {
                status.set(found);
                app.toasts.show("The old folder is removed.");
            },
            Err(error) => app.toasts.show(reason(&error)),
        }
    });
}

/// `?rekey=remove` opens the removal dialog.
struct Removing;

/// The step `?rekey=` opens the dialog at, in the demo.
fn preview() -> Option<Result<Stage, Removing>> {
    let search = crate::start::search();
    let (_key, value) = crate::start::pairs(&search).find(|(key, _value)| *key == "rekey")?;
    match value {
        "form" => Some(Ok(Stage::Form)),
        "lock" => Some(Ok(Stage::Lock)),
        "copying" => Some(Ok(Stage::Copying)),
        "stopped" => Some(Ok(Stage::Resume)),
        "words" => Some(Ok(Stage::Words)),
        "confirm" => Some(Ok(Stage::Confirm)),
        "remove" => Some(Err(Removing)),
        _ => None,
    }
}
