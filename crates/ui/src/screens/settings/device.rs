//! This device: forget the vault here (its copy and settings), keeping it in the sync place.
//!
//! `?forget` opens the dialog at start (for screenshots).

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoView, RwSignal, Set,
    component, view,
};
use leptos::task::spawn_local;
use wa_api::{CheckForget, FORGET_WORD, ForgetCheck, ForgetVault, RemoteKind, SyncNow};

use super::row::{Row, Section};
use crate::components::{Button, ButtonStyle, Dialog, FieldKind, Icon, TextField};
use crate::start;
use crate::state::{AppState, use_app};

/// The "This device" section.
#[component]
pub fn ThisDevice() -> impl IntoView {
    let search = start::search();
    let open = RwSignal::new(start::pairs(&search).any(|(key, _value)| key == "forget"));
    view! {
        <Section id="device" title="This device">
            <Row title="Forget this vault on this device" detail="Removes this device's copy and its settings. The vault stays in your sync place.">
                <Button variant=ButtonStyle::Outlined icon="delete" on:click=move |_| open.set(true)>"Forget…"</Button>
            </Row>
        </Section>
        <ForgetDialog open=open />
    }
}

/// What the dialog says about the copy elsewhere: the warning, if any, and the reassurance.
pub fn explain(check: &ForgetCheck) -> (Option<String>, String) {
    let place = match check.remote {
        RemoteKind::Dropbox => "Dropbox",
        RemoteKind::Folder => "your sync folder",
        RemoteKind::None => {
            return (
                Some("This device holds the only copy of this vault: forgetting it deletes your writing for good. Export a backup first, or connect sync.".to_owned()),
                "Nothing else holds this vault.".to_owned(),
            );
        },
    };
    let warning = (check.unsynced > 0).then(|| {
        let files = if check.unsynced == 1 {
            "change has"
        } else {
            "changes have"
        };
        format!(
            "{} {files} not reached {place} yet and will be lost. Sync first if you can.",
            check.unsynced
        )
    });
    let safe = format!(
        "Your vault stays safe in {place}. To use it here again, connect to it and unlock with your passphrase."
    );
    (warning, safe)
}

/// Checks what would be lost, then asks for the typed word.
#[component]
fn ForgetDialog(open: RwSignal<bool>) -> impl IntoView {
    let app = use_app();
    let check = RwSignal::new(None::<ForgetCheck>);
    let typed = RwSignal::new(String::new());
    Effect::new(move |_| {
        if open.get() {
            typed.set(String::new());
            recheck(app, check);
        }
    });
    let ready =
        move || typed.get().trim().eq_ignore_ascii_case(FORGET_WORD) && check.get().is_some();
    let words = move || check.get().map(|found| explain(&found));
    let warning = move || {
        words().and_then(|(warning, _safe)| warning).map(|text| {
            view! { <p class="wa-dialog__body wa-backup__warning"><Icon name="sync_problem" /><span>{text}</span></p> }
        })
    };
    let unsynced = move || {
        check
            .get()
            .is_some_and(|found| found.unsynced > 0 && found.remote != RemoteKind::None)
    };
    let sync = move |_| {
        spawn_local(async move {
            if let Err(error) = app.call(&SyncNow).await {
                app.toasts.error(&error);
            }
            recheck(app, check);
        });
    };
    view! {
        <Dialog open=open headline="Forget this vault on this device?" icon="delete">
            {warning}
            <p class="wa-dialog__body">
                {move || words().map_or_else(|| "Checking what has synced…".to_owned(), |(_warning, safe)| safe)}
            </p>
            <TextField label="Type forget to confirm" value=typed kind=FieldKind::Exact autocomplete="off" />
            <div class="wa-dialog__actions">
                {move || unsynced().then(|| view! { <Button variant=ButtonStyle::Text on:click=sync>"Sync now"</Button> })}
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text class="wa-btn--danger" attr:disabled=move || !ready() on:click=move |_| forget(app, open, check, typed)>"Forget"</Button>
            </div>
        </Dialog>
    }
}

fn recheck(app: AppState, check: RwSignal<Option<ForgetCheck>>) {
    check.set(None);
    spawn_local(async move {
        match app.call(&CheckForget).await {
            Ok(found) => check.set(Some(found)),
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Forgets the vault here; the session guard then shows the welcome screen.
fn forget(
    app: AppState,
    open: RwSignal<bool>,
    check: RwSignal<Option<ForgetCheck>>,
    typed: RwSignal<String>,
) {
    let Some(found) = check.get_untracked() else {
        return;
    };
    let call = ForgetVault {
        confirm: typed.get_untracked(),
        lose_unsynced: found.unsynced > 0,
    };
    spawn_local(async move {
        match app.call(&call).await {
            Ok(status) => {
                open.set(false);
                app.sync.set(status.sync.clone());
                app.session.set(Some(status));
                app.load_settings();
                app.toasts.show("This device forgot the vault");
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

#[cfg(test)]
mod tests {
    use wa_api::{ForgetCheck, RemoteKind};

    use super::explain;

    #[test]
    fn the_dialog_warns_before_anything_is_lost() {
        let check = |remote, unsynced| explain(&ForgetCheck { remote, unsynced });
        let (calm, safe) = check(RemoteKind::Dropbox, 0);
        assert!(calm.is_none(), "all synced");
        assert!(safe.contains("stays safe in Dropbox"), "{safe}");
        let unsynced = check(RemoteKind::Folder, 2).0.unwrap();
        assert!(
            unsynced.starts_with("2 changes have not reached"),
            "{unsynced}"
        );
        let only = check(RemoteKind::None, 9).0.unwrap();
        assert!(only.contains("only copy"), "no sync place");
    }
}
