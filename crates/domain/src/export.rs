//! Plain-text export: Obsidian-compatible Markdown files and the compiled manuscript.
//!
//! Layout of [`export_markdown`]:
//! - binder pages go under `Manuscript/` as `NN Title.md`, numbered by rank among
//!   siblings; a page with children becomes a folder `NN Title/` holding its own
//!   `NN Title.md` (a folder note) and its children;
//! - template pages go under `Templates/`, other pages under a folder named after
//!   their kind's template title (`Characters/`), or after the kind key;
//! - names drop `/ \ : * ? " < > | # ^ [ ]`, keep at most 80 characters and never
//!   repeat across the export, ignoring case (` (2)` is added), so a link
//!   `[[name]]` always finds one file;
//! - trashed pages, and pages under a trashed page, are left out.

mod compile;
mod front;
mod paths;
mod tree;

use std::collections::BTreeMap;

pub use self::compile::compile_manuscript;
use crate::ids::PageId;
use crate::page::Page;

/// One exported file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportFile {
    /// Relative path inside the export folder, using `/`.
    pub path: String,
    /// File contents.
    pub content: String,
}

/// Every live page as Markdown with YAML front matter, sorted by path.
///
/// Front matter holds title, kind, status, synopsis, tags, aliases and the sheet
/// fields in template order (link fields as `"[[name]]"`). Id links become `[[name]]` or
/// `[[name|text]]`, where `name` is the target's file name and `text` its label
/// or title; links to pages left out become plain text. Title links and comments
/// are kept as written.
pub fn export_markdown(pages: &BTreeMap<PageId, Page>) -> Vec<ExportFile> {
    let vault = tree::Vault::new(pages);
    let places = paths::assign(&vault);
    let links = front::Links::new(pages, &places);
    let mut files: Vec<ExportFile> = places
        .iter()
        .filter_map(|(id, place)| {
            let page = pages.get(id)?;
            let content = front::render(page, vault.spec(page), &links);
            Some(ExportFile {
                path: place.path(),
                content,
            })
        })
        .collect();
    files.sort_by(|left, right| left.path.cmp(&right.path));
    files
}
