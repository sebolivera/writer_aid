//! Export: the plain-text backup out and back in (after a warning), and the compiled manuscript.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, Get, GetUntracked, IntoView,
    PropAttribute, RwSignal, Set, component, view,
};
use leptos::task::spawn_local;
use wa_api::{Binder, CompileManuscript};
use wa_domain::PageId;

use super::backup::{Ask, BackupDialog};
use super::row::{Row, Section};
use crate::backend::LocalFuture;
use crate::components::{Button, ButtonStyle, Dialog};
use crate::state::{AppState, use_app};
use crate::{platform, start};

/// The export section.
#[component]
pub fn Export() -> impl IntoView {
    view! {
        <Section id="export" title="Export">
            {(!platform::is_android()).then(|| view! { <Backup /> })}
            <Compile />
        </Section>
    }
}

/// The plain-text backup: export every page, or import a backup as new pages.
///
/// `?backup=export` or `?backup=import` opens the dialog at start (for screenshots).
#[component]
fn Backup() -> impl IntoView {
    let ask = RwSignal::new(start_ask());
    view! {
        <Row title="Plain-text backup" detail="Every page and snapshot as Markdown files, for Obsidian or any editor. Not encrypted.">
            <Button variant=ButtonStyle::Outlined icon="ios_share" on:click=move |_| ask.set(Some(Ask::Export(None)))>"Export…"</Button>
        </Row>
        <Row title="Import a backup" detail="Adds the pages of a backup folder as new pages; nothing here is changed.">
            <Button variant=ButtonStyle::Outlined icon="folder" on:click=move |_| ask.set(Some(Ask::Import(None)))>"Import…"</Button>
        </Row>
        <BackupDialog ask=ask />
    }
}

/// The dialog the address bar asks for, if any.
fn start_ask() -> Option<Ask> {
    let search = start::search();
    let wanted = start::pairs(&search).find(|(key, _value)| *key == "backup")?;
    match wanted.1 {
        "export" => Some(Ask::Export(None)),
        "import" => Some(Ask::Import(None)),
        _ => None,
    }
}

/// The first book as one Markdown document, shown in a dialog with Copy.
#[component]
fn Compile() -> impl IntoView {
    let app = use_app();
    let text = RwSignal::new(String::new());
    let open = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let compile = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            match compile_first_book(app).await {
                Some(manuscript) => {
                    text.set(manuscript);
                    open.set(true);
                },
                None => app.toasts.show("There is no book to compile yet."),
            }
            busy.set(false);
        });
    };
    view! {
        <Row title="Compile manuscript" detail="Your book as one Markdown document, to read through or send.">
            <Button variant=ButtonStyle::Tonal icon="article" on:click=compile attr:disabled=move || busy.get()>
                "Compile"
            </Button>
        </Row>
        <Dialog open=open headline="Manuscript" icon="article">
            <textarea class="wa-compiled" readonly rows="12" aria-label="Manuscript" prop:value=move || text.get()></textarea>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| platform::copy_text(app, &text.get_untracked())>
                    "Copy"
                </Button>
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Close"</Button>
            </div>
        </Dialog>
    }
}

/// Compiles the first book of the binder; `None` when there is none.
fn compile_first_book(app: AppState) -> LocalFuture<Option<String>> {
    Box::pin(async move {
        let tree = app.call(&Binder).await.ok()?;
        let root: PageId = tree.first()?.page.id;
        match app.call(&CompileManuscript { root }).await {
            Ok(manuscript) => Some(manuscript),
            Err(error) => {
                app.toasts.error(&error);
                None
            },
        }
    })
}
