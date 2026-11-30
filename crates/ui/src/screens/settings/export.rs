//! Export: the Markdown folder (plaintext, after a warning) and the compiled manuscript.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, Get, GetUntracked, IntoView,
    PropAttribute, RwSignal, Set, component, view,
};
use leptos::task::spawn_local;
use wa_api::{Binder, CompileManuscript, ExportToFolder};
use wa_domain::PageId;

use super::folder::FolderField;
use super::row::{Row, Section};
use crate::backend::LocalFuture;
use crate::components::{Button, ButtonStyle, Dialog};
use crate::platform;
use crate::state::{AppState, use_app};

/// The export section.
#[component]
pub fn Export() -> impl IntoView {
    view! {
        <Section id="export" title="Export">
            {(!platform::is_android()).then(|| view! { <MarkdownFolder /> })}
            <Compile />
        </Section>
    }
}

/// Every page as a Markdown file in a folder, after the plaintext warning.
#[component]
fn MarkdownFolder() -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    let path = RwSignal::new(String::new());
    let export = move |_| {
        let target = path.get_untracked();
        if target.trim().is_empty() {
            return;
        }
        open.set(false);
        spawn_local(async move {
            match app.call(&ExportToFolder { path: target }).await {
                Ok(files) => app.toasts.show(format!("Exported {files} files.")),
                Err(error) => app.toasts.error(&error),
            }
        });
    };
    view! {
        <Row title="Markdown folder" detail="Every page as a plain Markdown file, for Obsidian or any editor.">
            <Button variant=ButtonStyle::Outlined icon="folder" on:click=move |_| open.set(true)>"Export…"</Button>
        </Row>
        <Dialog open=open headline="Plain text ahead" icon="visibility">
            <p class="wa-dialog__body">
                "This writes your words to a folder without encryption. Anyone who can open that folder can read them."
            </p>
            <FolderField value=path picker_title="Choose where to export" />
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=export>"Export"</Button>
            </div>
        </Dialog>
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
