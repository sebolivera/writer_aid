//! Organizing pages: move, trash, restore, purge, and the title list for links.

use serde::{Deserialize, Serialize};
use wa_domain::{KindKey, PageId};

use crate::Call;

/// Moves a page under `parent`, between two siblings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovePage {
    /// The page to move.
    pub id: PageId,
    /// New parent; `None` for top level.
    pub parent: Option<PageId>,
    /// Sibling that should come right after it; `None` means last.
    pub before: Option<PageId>,
}

impl Call for MovePage {
    const NAME: &'static str = "page.move";
    type Reply = ();
}

/// Moves a page (and its children) to the trash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashPage {
    /// The page.
    pub id: PageId,
}

impl Call for TrashPage {
    const NAME: &'static str = "page.trash";
    type Reply = ();
}

/// Takes a page back out of the trash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestorePage {
    /// The page.
    pub id: PageId,
}

impl Call for RestorePage {
    const NAME: &'static str = "page.restore";
    type Reply = ();
}

/// Deletes a trashed page for good (leaves a tombstone so it syncs).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurgePage {
    /// The page; must already be in the trash.
    pub id: PageId,
}

impl Call for PurgePage {
    const NAME: &'static str = "page.purge";
    type Reply = ();
}

/// A link target for autocomplete and link pills.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TitleEntry {
    /// The page.
    pub id: PageId,
    /// Its title.
    pub title: String,
    /// Its kind.
    pub kind: KindKey,
    /// Its aliases.
    pub aliases: Vec<String>,
}

/// Asks for every live page's title (the editor caches this list).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllTitles;

impl Call for AllTitles {
    const NAME: &'static str = "pages.titles";
    type Reply = Vec<TitleEntry>;
}

/// What a link's peek card shows about the page it points to. Plain text, never stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PagePeek {
    /// The page.
    pub id: PageId,
    /// Its title.
    pub title: String,
    /// Its kind.
    pub kind: KindKey,
    /// Whether it is in the trash.
    pub trashed: bool,
    /// Its synopsis, else a `summary` or `description` text field; empty when it has none.
    pub summary: String,
    /// The start of its text, links shown as words, about two lines; empty when `summary` is set.
    pub excerpt: String,
}

/// Asks what a link's peek card shows. Read-only; `NotFound` when no such page exists.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeekPage {
    /// The page.
    pub id: PageId,
}

impl Call for PeekPage {
    const NAME: &'static str = "page.peek";
    type Reply = PagePeek;
}
