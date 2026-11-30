//! Quick capture and inbox triage.

use serde::{Deserialize, Serialize};
use wa_domain::PageId;

use crate::Call;
use crate::pages::PageSummary;

/// Saves a quick capture to the inbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capture {
    /// The captured text; its first line becomes the title.
    pub text: String,
}

impl Call for Capture {
    const NAME: &'static str = "inbox.capture";
    type Reply = PageId;
}

/// Asks for the captures waiting in the inbox, newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListInbox;

impl Call for ListInbox {
    const NAME: &'static str = "inbox.list";
    type Reply = Vec<PageSummary>;
}

/// Where a filed capture goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileMode {
    /// Append the text to the end of the target page, then trash the capture.
    Append,
    /// Turn the capture into a note placed under the target page.
    AsChildNote,
}

/// Files a capture into a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileCapture {
    /// The capture.
    pub capture: PageId,
    /// The page receiving it.
    pub target: PageId,
    /// How to file it.
    pub mode: FileMode,
}

impl Call for FileCapture {
    const NAME: &'static str = "inbox.file";
    type Reply = ();
}
