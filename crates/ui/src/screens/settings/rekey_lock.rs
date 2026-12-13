//! The re-key's middle steps: the other devices locked (or gone without), the copy with
//! its progress, and resume or cancel after it stopped.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, Get, GetUntracked, GlobalAttributes,
    IntoView, PropAttribute, Set, Show, Update, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{
    ApiError, CancelRekey, DeviceRow, GetRekey, ListDevices, LockAnswer, LockOthers, RekeyStatus,
    RekeyStep, ResumeRekey, StartRekey, SyncNow,
};

use super::rekey::{Flow, Stage};
use crate::backend::LocalFuture;
use crate::clock;
use crate::components::{Button, ButtonStyle, FieldKind, TextField};
use crate::screens::page::saver::sleep;
use crate::state::attempt::reason;
use crate::state::{AppState, use_app};

/// A request younger than this is not sent again.
const RECENT_MS: i64 = 10 * 60_000;

/// Asks the others to lock and lists their answers until each locked or is gone without.
#[component]
pub fn Lock(
    /// The dialog's state.
    flow: Flow,
) -> impl IntoView {
    let app = use_app();
    ask_and_listen(app, flow);
    let others = move || {
        flow.devices.with(|list| {
            list.devices
                .iter()
                .filter(|row| !row.this_device)
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let ready = move || {
        let gone = flow.gone.get();
        others()
            .iter()
            .all(|row| row.answer == LockAnswer::Locked || gone.contains(&row.id))
    };
    let rows = move || {
        let gone = flow.gone.get();
        let rows = others()
            .into_iter()
            .map(|row| other(flow, &row, gone.contains(&row.id)));
        rows.collect_view()
    };
    let without = move || {
        let gone = flow.gone.get();
        let names: Vec<String> = others()
            .into_iter()
            .filter(|row| gone.contains(&row.id))
            .map(|row| row.name)
            .collect();
        (!names.is_empty()).then(|| names.join(", "))
    };
    view! {
        <p class="wa-dialog__body">"Each other device saves its open text, sends it and locks. Then the re-key starts."</p>
        <ul class="wa-rekey__devices">{rows}</ul>
        <Show when=move || others().is_empty()>
            <p class="wa-dialog__body">"No other device uses this vault."</p>
        </Show>
        {move || without().map(|names| view! {
            <p class="wa-rekey__warning" role="alert">
                {format!("Going without {names}. It keeps the old key until you unlock it with the new passphrase, after updating it if it runs 0.4.1 or older. What it writes meanwhile waits in the old folder: keep that folder until it has followed.")}
            </p>
        })}
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| flow.stage.set(Stage::Form)>"Back"</Button>
            <Button variant=ButtonStyle::Text attr:disabled=move || !ready() on:click=move |_| start(app, flow)>"Start re-key"</Button>
        </div>
    }
}

/// One other device: its answer, or "Go without".
fn other(flow: Flow, row: &DeviceRow, gone: bool) -> impl IntoView + use<> {
    let id = row.id;
    let answer = match row.answer {
        LockAnswer::Locked => "Locked",
        LockAnswer::StillOpen => "Answered, still open",
        LockAnswer::NotAsked | LockAnswer::Waiting if gone => "Going without",
        LockAnswer::NotAsked | LockAnswer::Waiting => "Waiting",
    };
    let offer = row.answer != LockAnswer::Locked && !gone;
    view! {
        <li class="wa-rekey__device">
            <span class="wa-rekey__name">{row.name.clone()}</span>
            <span class="wa-device__answer">{answer}</span>
            <Show when=move || offer>
                <Button variant=ButtonStyle::Text on:click=move |_| flow.gone.update(|chosen| chosen.push(id))>"Go without"</Button>
            </Show>
        </li>
    }
}

/// Sends the request unless a recent one stands, then syncs and lists every 3 seconds
/// while this step shows.
fn ask_and_listen(app: AppState, flow: Flow) {
    spawn_local(async move {
        if let Ok(list) = app.call(&ListDevices).await {
            let recent = list
                .asked
                .is_some_and(|at| clock::now().millis().saturating_sub(at.millis()) < RECENT_MS);
            flow.devices.set(list);
            if !recent && let Ok(asked) = app.call(&LockOthers).await {
                flow.devices.set(asked);
            }
        }
        while flow.open.get_untracked() && flow.stage.get_untracked() == Stage::Lock {
            if let Ok(status) = app.call(&SyncNow).await {
                app.sync.set(Some(status));
            }
            if let Ok(list) = app.call(&ListDevices).await {
                flow.devices.set(list);
            }
            let _waited = sleep(3_000).await;
        }
    });
}

/// Starts the re-key with the passphrases typed.
fn start(app: AppState, flow: Flow) {
    let call = StartRekey {
        current: flow.current.get_untracked(),
        new: flow.pair.first.get_untracked(),
    };
    flow.current.set(String::new());
    run(app, flow, app.call(&call));
}

/// Shows the progress while `sent` runs, then the words, or where it stopped.
fn run(app: AppState, flow: Flow, sent: LocalFuture<Result<RekeyStatus, ApiError>>) {
    flow.error.set(None);
    flow.stage.set(Stage::Copying);
    spawn_local(async move {
        while flow.stage.get_untracked() == Stage::Copying {
            if let Ok(status) = app.call(&GetRekey).await {
                flow.status.set(status);
            }
            let _waited = sleep(500).await;
        }
    });
    spawn_local(async move {
        let reply = sent.await;
        let status = app.call(&GetRekey).await.unwrap_or_default();
        flow.status.set(status.clone());
        match reply {
            Ok(_done) => flow.stage.set(Stage::Words),
            Err(ApiError::BadSecret) if status.step == RekeyStep::Idle => {
                flow.error
                    .set(Some("That is not the current passphrase.".to_owned()));
                flow.stage.set(Stage::Form);
            },
            Err(ApiError::BadSecret) => {
                flow.error
                    .set(Some("That is not the new passphrase.".to_owned()));
                flow.stage.set(Stage::Resume);
            },
            Err(error) => {
                flow.error.set(Some(reason(&error)));
                let stage = if status.step == RekeyStep::Idle {
                    Stage::Form
                } else {
                    Stage::Resume
                };
                flow.stage.set(stage);
            },
        }
    });
}

/// The copy's progress.
#[component]
pub fn Copying(
    /// The dialog's state.
    flow: Flow,
) -> impl IntoView {
    let line = move || {
        let status = flow.status.get();
        if status.total == 0 {
            "Preparing the new vault…".to_owned()
        } else {
            format!("Sent {} of {} files.", status.done, status.total)
        }
    };
    view! {
        <progress
            class="wa-rekey__bar"
            prop:max=move || flow.status.get().total.max(1)
            prop:value=move || flow.status.get().done
        ></progress>
        <p class="wa-dialog__body" role="status">{line}</p>
        <p class="wa-dialog__body">"Keep Writer Aid open. If the connection drops or the app closes, you can resume where it stopped: your vault stays as it was until the end."</p>
    }
}

/// Why the re-key stopped, and resume or cancel.
#[component]
pub fn Resume(
    /// The dialog's state.
    flow: Flow,
) -> impl IntoView {
    let app = use_app();
    let problem = move || {
        flow.error
            .get()
            .or_else(|| flow.status.get().problem)
            .unwrap_or_else(|| "The re-key did not finish. Your vault is unchanged.".to_owned())
    };
    let resume = move |_| {
        let new = flow.pair.first.get_untracked();
        if new.is_empty() {
            flow.error
                .set(Some("Type the new passphrase you chose.".to_owned()));
            return;
        }
        run(app, flow, app.call(&ResumeRekey { new }));
    };
    let cancel = move |_| {
        spawn_local(async move {
            match app.call(&CancelRekey).await {
                Ok(status) => {
                    flow.status.set(status);
                    flow.close();
                    app.toasts
                        .show("Re-key cancelled. Your vault is as it was.");
                },
                Err(error) => flow.error.set(Some(reason(&error))),
            }
        });
    };
    view! {
        <p class="wa-attempt__error" role="alert">{problem}</p>
        <p class="wa-dialog__body">"Your vault is unchanged. Type the new passphrase you chose to go on where it stopped, or cancel to keep the old one."</p>
        <TextField label="New passphrase" value=flow.pair.first kind=FieldKind::Password autocomplete="off" />
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=cancel>"Cancel re-key"</Button>
            <Button variant=ButtonStyle::Text on:click=resume>"Resume"</Button>
        </div>
    }
}
