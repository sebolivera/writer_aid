//! The plain-text backup dialogs: export the vault or a page with what is under it, and
//! import a backup as new pages. Both say first that the files are not encrypted.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, Effect, ElementChild, Get, GetUntracked, IntoView,
    RwSignal, Set, With, WithUntracked, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ExportToFolder, ImportFromFolder, ImportReport};
use wa_domain::{ExportScope, PageId, SkippedFile};

use super::folder::FolderField;
use crate::components::{Button, ButtonStyle, Dialog, Icon};
use crate::state::{AppState, use_app};

/// What the dialog is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Export the whole vault (`None`) or one page and everything under it.
    Export(Option<PageId>),
    /// Import a backup at the top level (`None`) or under a page.
    Import(Option<PageId>),
}

/// The one-line warning, for both directions.
const WARNING: &str =
    "These files are not encrypted: anyone who can open the folder can read them.";

/// The backup dialog, open while `ask` holds a request.
#[component]
pub fn BackupDialog(
    /// The request; set back to `None` when the dialog closes.
    ask: RwSignal<Option<Ask>>,
) -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    let path = RwSignal::new(String::new());
    let skipped = RwSignal::new(Vec::<SkippedFile>::new());
    Effect::new(move |_| {
        let wanted = ask.with(Option::is_some);
        if open.get_untracked() != wanted {
            open.set(wanted);
        }
    });
    Effect::new(move |_| {
        if !open.get() && ask.with_untracked(Option::is_some) {
            ask.set(None);
        }
    });
    let words = move || texts(ask.get());
    let go = move |_| {
        let (Some(request), target) = (ask.get_untracked(), path.get_untracked()) else {
            return;
        };
        if target.trim().is_empty() {
            return;
        }
        open.set(false);
        run(app, request, target, skipped);
    };
    view! {
        <Dialog open=open headline=move || words().0 icon="lock_open">
            <p class="wa-dialog__body wa-backup__warning">
                <Icon name="visibility" />
                <span>{WARNING}</span>
            </p>
            <p class="wa-dialog__body">{move || words().1}</p>
            <FolderField value=path picker_title="Choose the backup folder" />
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=go>{move || words().2}</Button>
            </div>
        </Dialog>
        <Skipped files=skipped />
    }
}

/// The headline, the line under the warning and the button, for a request.
const fn texts(ask: Option<Ask>) -> (&'static str, &'static str, &'static str) {
    const EXPORT: &str = "Every page with its snapshots, as Markdown files with their details.";
    match ask {
        Some(Ask::Export(None)) | None => ("Export a plain-text backup", EXPORT, "Export"),
        Some(Ask::Export(Some(_))) => ("Export this part as plain text", EXPORT, "Export"),
        Some(Ask::Import(_)) => (
            "Import a plain-text backup",
            "Its pages are added as new pages. Nothing already here changes.",
            "Import",
        ),
    }
}

/// Sends the call; tells the writer how it went.
fn run(app: AppState, ask: Ask, path: String, skipped: RwSignal<Vec<SkippedFile>>) {
    spawn_local(async move {
        match ask {
            Ask::Export(root) => {
                let scope = root.map_or(ExportScope::Vault, |root| ExportScope::Subtree { root });
                match app.call(&ExportToFolder { path, scope }).await {
                    Ok(files) => app
                        .toasts
                        .show(format!("Exported {files} files, not encrypted.")),
                    Err(error) => app.toasts.error(&error),
                }
            },
            Ask::Import(parent) => match app.call(&ImportFromFolder { path, parent }).await {
                Ok(report) => {
                    app.refresh_titles();
                    app.toasts.show(summary(&report));
                    skipped.set(report.skipped);
                },
                Err(error) => app.toasts.error(&error),
            },
        }
    });
}

/// "Imported 12 pages and 2 snapshots.", with the skipped count when there are any.
pub fn summary(report: &ImportReport) -> String {
    let plural = |n: u32, one: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {one}s")
        }
    };
    let pages = plural(report.pages, "page");
    let snapshots = plural(report.snapshots, "snapshot");
    let mut text = if report.marks == 0 {
        format!("Imported {pages} and {snapshots}.")
    } else {
        let marks = plural(report.marks, "mark");
        format!("Imported {pages}, {snapshots} and {marks}.")
    };
    if let Ok(left) = u32::try_from(report.skipped.len())
        && left > 0
    {
        text = format!("{text} {} left out.", plural(left, "file"));
    }
    text
}

/// The files an import left out, by name, with the reason.
#[component]
fn Skipped(files: RwSignal<Vec<SkippedFile>>) -> impl IntoView {
    let open = RwSignal::new(false);
    Effect::new(move |_| {
        let wanted = files.with(|files| !files.is_empty());
        if open.get_untracked() != wanted {
            open.set(wanted);
        }
    });
    Effect::new(move |_| {
        if !open.get() && files.with_untracked(|files| !files.is_empty()) {
            files.set(Vec::new());
        }
    });
    let rows = move || {
        files
            .get()
            .into_iter()
            .map(|file| view! { <li><span class="wa-backup__file">{file.file}</span>" — "{file.reason}</li> })
            .collect_view()
    };
    view! {
        <Dialog open=open headline="Files left out" icon="folder">
            <p class="wa-dialog__body">"Everything else was imported. These files were not:"</p>
            <ul class="wa-backup__skipped">{rows}</ul>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Close"</Button>
            </div>
        </Dialog>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::ImportReport;
    use wa_domain::SkippedFile;

    use super::summary;

    #[test]
    fn the_summary_counts() {
        let mut report = ImportReport {
            pages: 1,
            snapshots: 2,
            ..ImportReport::default()
        };
        assert_eq!(
            summary(&report),
            "Imported 1 page and 2 snapshots.",
            "plain"
        );
        report.skipped.push(SkippedFile {
            file: "a.md".into(),
            reason: "x".into(),
        });
        assert_eq!(
            summary(&report),
            "Imported 1 page and 2 snapshots. 1 file left out.",
            "left out"
        );
        report.marks = 3;
        report.skipped.clear();
        assert_eq!(
            summary(&report),
            "Imported 1 page, 2 snapshots and 3 marks.",
            "marks"
        );
    }
}
