//! Plain-text export (the escape hatch: your words are never locked in).

use serde::{Deserialize, Serialize};
use wa_domain::PageId;

use crate::Call;

/// Files produced by an export.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportedFiles {
    /// Relative paths and contents.
    pub files: Vec<(String, String)>,
}

/// Builds the Obsidian-compatible Markdown export in memory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportMarkdown;

impl Call for ExportMarkdown {
    const NAME: &'static str = "export.markdown";
    type Reply = ExportedFiles;
}

/// Writes the Markdown export into a folder (desktop). Plaintext: the UI warns first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportToFolder {
    /// Absolute path of an empty or new folder.
    pub path: String,
}

impl Call for ExportToFolder {
    const NAME: &'static str = "export.to_folder";
    type Reply = u32;
}

/// Compiles the manuscript under `root` into one Markdown document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompileManuscript {
    /// The book (or part) to compile.
    pub root: PageId,
}

impl Call for CompileManuscript {
    const NAME: &'static str = "export.compile";
    type Reply = String;
}
