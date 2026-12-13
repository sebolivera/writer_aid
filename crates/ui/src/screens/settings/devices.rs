//! Devices: every device that wrote to this vault, and "Lock other devices" (ADR 0020).
//!
//! The list reloads after every sync round, so answers show up as they arrive. `?asked`
//! (demo: the phone answered, the old tablet did not) scrolls here; `?asked=dialog` also
//! opens the dialog.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, Effect, ElementChild, Get, IntoView, RwSignal, Set,
    Signal, Track, With, component, document, request_animation_frame, view,
};
use leptos::task::spawn_local;
use wa_api::{DeviceList, DeviceRow, ListDevices, LockAnswer, LockOthers, SessionState, SyncNow};
use wa_domain::Timestamp;

use super::row::{Row, Section};
use crate::clock;
use crate::components::{Button, ButtonStyle, Dialog};
use crate::platform::focus;
use crate::start;
use crate::state::{AppState, use_app};

/// The "Devices" section.
#[component]
pub fn Devices() -> impl IntoView {
    let app = use_app();
    let list = RwSignal::new(DeviceList::default());
    let search = start::search();
    let preview = start::pairs(&search).find(|(key, _value)| *key == "asked");
    let open = RwSignal::new(preview.is_some_and(|(_key, value)| value == "dialog"));
    let reveal = preview.is_some();
    Effect::new(move |_| {
        if reveal && !list.with(|found| found.devices.is_empty()) {
            request_animation_frame(|| {
                if let Some(section) = document().get_element_by_id("devices") {
                    focus::reveal(&section);
                }
            });
        }
    });
    Effect::new(move |_| {
        app.sync.track();
        if app.unlocked() {
            reload(app, list);
        }
    });
    let rows = move || {
        let now = clock::now();
        list.get()
            .devices
            .iter()
            .map(|device| {
                let (title, detail, answer) = describe(device, now);
                view! {
                    <Row title=title detail=detail>
                        {answer.map(|text| view! { <span class="wa-device__answer">{text}</span> })}
                    </Row>
                }
            })
            .collect_view()
    };
    let asked = move || {
        list.get()
            .asked
            .map(|at| format!("Asked {}.", clock::ago(clock::now(), at)))
    };
    view! {
        <Section id="devices" title="Devices">
            {rows}
            <Row title="Lock other devices" detail=Signal::derive(move || asked().unwrap_or_else(|| "Each other device saves its work and locks at its next sync.".to_owned()))>
                <Button variant=ButtonStyle::Tonal icon="lock" on:click=move |_| open.set(true)>"Lock others…"</Button>
            </Row>
        </Section>
        <LockDialog open=open list=list />
    }
}

/// A device's title, its line of detail and, once asked, its answer.
pub fn describe(device: &DeviceRow, now: Timestamp) -> (String, String, Option<&'static str>) {
    let title = if device.this_device {
        format!("{} (this device)", device.name)
    } else {
        device.name.clone()
    };
    let version = device.build.as_ref().map_or_else(
        || "an older version of the app".to_owned(),
        |build| format!("version {build}"),
    );
    let detail = match device.seen {
        Some(seen) => format!("Active {}, {version}.", clock::ago(now, seen)),
        None => format!("Not seen yet, {version}."),
    };
    let answer = match device.answer {
        LockAnswer::NotAsked => None,
        LockAnswer::Waiting => Some("Waiting"),
        LockAnswer::Locked => Some("Locked"),
        LockAnswer::StillOpen => Some("Answered, still open"),
    };
    (title, detail, answer)
}

/// Explains what the request can and cannot do, then sends it.
#[component]
fn LockDialog(open: RwSignal<bool>, list: RwSignal<DeviceList>) -> impl IntoView {
    let app = use_app();
    let send = move |_| {
        open.set(false);
        spawn_local(async move {
            match app.call(&LockOthers).await {
                Ok(found) => {
                    list.set(found);
                    app.toasts.show("Asked the other devices to lock");
                    if let Ok(status) = app.call(&SyncNow).await {
                        app.sync.set(Some(status));
                    }
                },
                Err(error) => app.toasts.error(&error),
            }
        });
    };
    view! {
        <Dialog open=open headline="Lock the other devices?" icon="lock">
            <p class="wa-dialog__body">"Each other device saves its open text, sends it, and locks at its next sync. You see here when it has."</p>
            <p class="wa-dialog__body">"A device that is offline, or runs version 0.4.1 or older, cannot hear this: it locks only on its own timer."</p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=send>"Lock others"</Button>
            </div>
        </Dialog>
    }
}

fn reload(app: AppState, list: RwSignal<DeviceList>) {
    if app.session_state() != Some(SessionState::Unlocked) {
        return;
    }
    spawn_local(async move {
        if let Ok(found) = app.call(&ListDevices).await {
            list.set(found);
        }
    });
}

#[cfg(test)]
mod tests {
    use wa_api::{DeviceRow, LockAnswer};
    use wa_domain::{DeviceId, Timestamp};

    use super::describe;

    fn row(this_device: bool, build: Option<&str>, answer: LockAnswer) -> DeviceRow {
        DeviceRow {
            id: DeviceId::from_bytes([1; 16]),
            name: "Phone".to_owned(),
            this_device,
            build: build.map(str::to_owned),
            seen: Some(Timestamp::from_millis(0)),
            answer,
            followed: None,
        }
    }

    #[test]
    fn each_device_says_what_it_runs_and_how_it_answered() {
        let now = Timestamp::from_millis(2 * 3_600_000);
        let (title, detail, answer) =
            describe(&row(true, Some("0.5.0"), LockAnswer::NotAsked), now);
        assert_eq!(title, "Phone (this device)");
        assert_eq!(detail, "Active 2 hours ago, version 0.5.0.");
        assert_eq!(answer, None, "nothing asked");
        let (_, older, waiting) = describe(&row(false, None, LockAnswer::Waiting), now);
        assert!(older.ends_with("an older version of the app."), "{older}");
        assert_eq!(waiting, Some("Waiting"));
        let (_, _, locked) = describe(&row(false, None, LockAnswer::Locked), now);
        assert_eq!(locked, Some("Locked"));
        let (_, _, open) = describe(&row(false, None, LockAnswer::StillOpen), now);
        assert_eq!(open, Some("Answered, still open"));
    }
}
