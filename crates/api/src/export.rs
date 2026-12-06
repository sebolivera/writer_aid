//! Plain-text export (the escape hatch: your words are never locked in).

use serde::{Deserialize, Serialize};
use wa_domain::{ExportScope, PageId};

use crate::Call;

/// Files produced by an export.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportedFiles {
    /// Relative paths and contents.
    pub files: Vec<(String, String)>,
}

/// Builds the Obsidian-compatible Markdown export of every live page in memory (no
/// snapshots, no manifest).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportMarkdown;

impl Call for ExportMarkdown {
    const NAME: &'static str = "export.markdown";
    type Reply = ExportedFiles;
}

/// Builds the backup export of `scope` in memory: pages, their snapshots and the manifest.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportBackup {
    /// What to export.
    pub scope: ExportScope,
}

impl Call for ExportBackup {
    const NAME: &'static str = "export.backup";
    type Reply = ExportedFiles;
}

/// Writes the backup export of `scope` into a folder (desktop); answers the file count.
/// Plaintext: the UI warns first. An empty path asks the writer to pick a folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportToFolder {
    /// Absolute path of an empty or new folder, or of an earlier export.
    pub path: String,
    /// What to export; the whole vault when left out.
    #[serde(default)]
    pub scope: ExportScope,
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
