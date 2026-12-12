//! Reading and marking: the reading view's pages, marks on passages, the revision queue.

use serde::{Deserialize, Serialize};
use wa_domain::{KindKey, MarkId, MarkKind, PageId, Timestamp};

use crate::Call;

/// A mark as the reading view and the editor highlight it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkSpan {
    /// The mark.
    pub id: MarkId,
    /// What to do.
    pub kind: MarkKind,
    /// The writer's note.
    pub note: String,
    /// UTF-8 byte range of the passage in the page's body now.
    pub from: u32,
    /// End of that range.
    pub to: u32,
}

/// One page of the reading view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadPage {
    /// The page.
    pub id: PageId,
    /// Its title.
    pub title: String,
    /// Its kind.
    pub kind: KindKey,
    /// Its text, as stored.
    pub body: String,
    /// Its open marks that are attached, in text order.
    pub marks: Vec<MarkSpan>,
}

/// The pages to read: one page and the manuscript pages under it in binder order, or the
/// whole manuscript. Trashed pages are left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadPages {
    /// Where to start; `None` for the whole manuscript.
    pub root: Option<PageId>,
}

impl Call for ReadPages {
    const NAME: &'static str = "read.pages";
    type Reply = Vec<ReadPage>;
}

/// The open, attached marks of one page, for the editor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageMarks {
    /// The page.
    pub id: PageId,
}

impl Call for PageMarks {
    const NAME: &'static str = "mark.page";
    type Reply = Vec<MarkSpan>;
}

/// Marks a passage of a page. Its text is never changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddMark {
    /// The page.
    pub page: PageId,
    /// UTF-8 byte offset where the passage starts in the body.
    pub from: u32,
    /// Where it ends.
    pub to: u32,
    /// What to do.
    pub kind: MarkKind,
    /// An optional note.
    pub note: String,
}

impl Call for AddMark {
    const NAME: &'static str = "mark.add";
    type Reply = MarkId;
}

/// Changes a mark's kind and note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditMark {
    /// The mark.
    pub id: MarkId,
    /// What to do.
    pub kind: MarkKind,
    /// The note.
    pub note: String,
}

impl Call for EditMark {
    const NAME: &'static str = "mark.edit";
    type Reply = ();
}

/// Marks a mark done (kept, hidden) or open again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetMarkDone {
    /// The mark.
    pub id: MarkId,
    /// Done, or open again.
    pub done: bool,
}

impl Call for SetMarkDone {
    const NAME: &'static str = "mark.done";
    type Reply = ();
}

/// Deletes a mark: its file keeps a marker, so the deletion reaches every device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteMark {
    /// The mark.
    pub id: MarkId,
}

impl Call for DeleteMark {
    const NAME: &'static str = "mark.delete";
    type Reply = ();
}

/// A mark in the revision queue.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkRow {
    /// The mark.
    pub id: MarkId,
    /// What to do.
    pub kind: MarkKind,
    /// The note.
    pub note: String,
    /// The passage as it was marked.
    pub quote: String,
    /// Its page.
    pub page: PageId,
    /// The page's title.
    pub page_title: String,
    /// The chapter holding the page (or the page itself), if any.
    pub chapter: Option<PageId>,
    /// That chapter's title.
    pub chapter_title: String,
    /// Where the passage is now; `None` if it can no longer be found (detached).
    pub at: Option<u32>,
    /// When it was done; `None` while open.
    pub done: Option<Timestamp>,
    /// When it was made.
    pub created: Timestamp,
    /// A version sync kept as another mark: two devices changed it, or one deleted it or
    /// purged its page meanwhile.
    #[serde(default)]
    pub conflict: bool,
    /// Its page was purged; then the titles are empty and `at` is `None`.
    #[serde(default)]
    pub page_gone: bool,
}

/// Every mark on a page outside the trash: manuscript order, then other pages by title,
/// then by place in the page, then kept versions whose page is gone. Done ones included;
/// the UI hides them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListMarks;

impl Call for ListMarks {
    const NAME: &'static str = "mark.list";
    type Reply = Vec<MarkRow>;
}
