//! What binder rows do: create pages, move them, set their status, move them to the trash.

use std::rc::Rc;

use leptos::prelude::{Callback, GetUntracked};
use leptos::task::spawn_local;
use wa_api::{CreatePage, EditableMeta, GetPage, MovePage, RestorePage, SaveMeta, TrashPage};
use wa_domain::{PageId, Status};

use crate::screens::page::changes;
use crate::state::AppState;

/// Goes to an address inside the app.
pub type Go = Rc<dyn Fn(&str)>;

/// Creates a page, then opens it so the writer can name it.
pub fn create(app: AppState, call: CreatePage, go: Go) {
    spawn_local(async move {
        match app.call(&call).await {
            Ok(id) => {
                changes::bump();
                app.refresh_titles();
                go(&format!("/page/{id}"));
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Moves a page in the tree.
pub fn shift(app: AppState, call: MovePage) {
    spawn_local(async move {
        match app.call(&call).await {
            Ok(()) => changes::bump(),
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Sets a page's status; the open page changes through the page screen.
pub fn set_status(app: AppState, id: PageId, status: Status) {
    if app.current_page.get_untracked() == Some(id) {
        changes::ask_status(id, status);
        return;
    }
    spawn_local(async move {
        let saved = match app.call(&GetPage { id }).await {
            Ok(view) => {
                let base = EditableMeta::of(&view.page.meta);
                let mut meta = base.clone();
                meta.status = Some(status);
                app.call(&SaveMeta { id, meta, base })
                    .await
                    .map(|_saved| ())
            },
            Err(error) => Err(error),
        };
        match saved {
            Ok(()) => changes::bump(),
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Moves a page and what is below it to the trash, with Undo; leaves it if it was open
/// (`open_below` says whether the open page is it or inside it).
pub fn trash(app: AppState, id: PageId, open_below: bool, go: Go) {
    spawn_local(async move {
        match app.call(&TrashPage { id }).await {
            Ok(()) => {
                changes::bump();
                app.refresh_titles();
                let undo = Callback::new(move |()| restore(app, id));
                app.toasts.with_action("Moved to trash", "Undo", undo);
                if open_below {
                    go("/binder");
                }
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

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
