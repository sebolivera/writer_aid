//! Binder, wiki and page editing calls.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wa_domain::{
    Behavior, FieldKey, FieldValue, KindKey, Page, PageId, PageMeta, Status, StoryDate,
    TemplateSpec, Timestamp,
};

use crate::Call;

/// A page as shown in lists and trees.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageSummary {
    /// The page.
    pub id: PageId,
    /// Its title.
    pub title: String,
    /// Its kind.
    pub kind: KindKey,
    /// Drafting status, for manuscript pages.
    pub status: Option<Status>,
    /// One-line summary.
    pub synopsis: String,
    /// Word count of the body.
    pub words: u32,
    /// Last change.
    pub updated: Timestamp,
}

/// One node of the manuscript binder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeNode {
    /// The page at this node.
    pub page: PageSummary,
    /// Children in rank order.
    pub children: Vec<Self>,
}

/// Asks for the manuscript tree (books at the top), trashed pages excluded.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binder;

impl Call for Binder {
    const NAME: &'static str = "binder.tree";
    type Reply = Vec<TreeNode>;
}

/// Story-bible and note pages of one kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindGroup {
    /// The kind.
    pub kind: KindKey,
    /// Plural label shown as a section title, from the template title.
    pub label: String,
    /// Icon name from the template.
    pub icon: String,
    /// Behavior of the kind.
    pub behavior: Behavior,
    /// Pages of that kind, by title.
    pub pages: Vec<PageSummary>,
}

/// Asks for every non-manuscript kind with its pages (characters, places, lore, notes, templates).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wiki;

impl Call for Wiki {
    const NAME: &'static str = "wiki.list";
    type Reply = Vec<KindGroup>;
}

/// A page that links to the page being viewed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backlink {
    /// The linking page.
    pub from: PageSummary,
    /// The line around the link, trimmed.
    pub context: String,
}

/// One step of the breadcrumb above a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crumb {
    /// Ancestor page.
    pub id: PageId,
    /// Its title.
    pub title: String,
}

/// Everything the editor needs to show one page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageView {
    /// The page itself.
    pub page: Page,
    /// Word count of the body.
    pub words: u32,
    /// The template of its kind, for the sheet.
    pub template: Option<TemplateSpec>,
    /// Pages linking here (body links and link fields).
    pub backlinks: Vec<Backlink>,
    /// Ancestors, root first.
    pub crumbs: Vec<Crumb>,
}

/// Asks for one page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetPage {
    /// The page.
    pub id: PageId,
}

impl Call for GetPage {
    const NAME: &'static str = "page.get";
    type Reply = PageView;
}

/// Like [`GetPage`], but sent by the UI on its own after a sync round: it does not count
/// as activity, so it never delays the auto-lock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshPage {
    /// The page.
    pub id: PageId,
}

impl Call for RefreshPage {
    const NAME: &'static str = "page.refresh";
    type Reply = PageView;
}

/// Creates a page. The body starts from the kind's template skeleton.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreatePage {
    /// Kind of the new page.
    pub kind: KindKey,
    /// Title; may be empty ("Untitled" is shown).
    pub title: String,
    /// Parent in the tree.
    pub parent: Option<PageId>,
    /// Sibling to insert after; `None` appends at the end.
    pub after: Option<PageId>,
}

impl Call for CreatePage {
    const NAME: &'static str = "page.create";
    type Reply = PageId;
}

/// Result of a save.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    /// New word count.
    pub words: u32,
    /// New update time.
    pub updated: Timestamp,
    /// The page was gone here (purged on another device), so the save went into this new
    /// page tagged `conflict`. Later saves of that page belong there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved_to: Option<PageId>,
}

/// Replaces the body (autosave), never dropping a text the writer has not seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveBody {
    /// The page.
    pub id: PageId,
    /// The full new body.
    pub body: String,
    /// The exact body this one was typed over: as put on screen, or as last saved.
    ///
    /// If the page holds any other body, that version is kept as a conflict copy first.
    /// Missing reads as empty, so it never allows a replacement without a copy.
    #[serde(default)]
    pub base: String,
}

impl Call for SaveBody {
    const NAME: &'static str = "page.save_text";
    type Reply = Saved;
}

/// The metadata a writer edits directly.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditableMeta {
    /// Title.
    pub title: String,
    /// Drafting status.
    pub status: Option<Status>,
    /// One-line summary.
    pub synopsis: String,
    /// Tags.
    pub tags: Vec<String>,
    /// Aliases.
    pub aliases: Vec<String>,
    /// Sheet values.
    pub fields: BTreeMap<FieldKey, FieldValue>,
    /// When it happens in the story.
    #[serde(default)]
    pub story_date: Option<StoryDate>,
}

impl EditableMeta {
    /// What the form shows for `meta`.
    pub fn of(meta: &PageMeta) -> Self {
        Self {
            title: meta.title.clone(),
            status: meta.status,
            synopsis: meta.synopsis.clone(),
            tags: meta.tags.clone(),
            aliases: meta.aliases.clone(),
            fields: meta.fields.clone(),
            story_date: meta.story_date.clone(),
        }
    }
}

/// Saves the values that differ between `base` and `meta`; all others stay as they are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveMeta {
    /// The page.
    pub id: PageId,
    /// The form as it is now.
    pub meta: EditableMeta,
    /// The exact form the writer changed: as put on screen, or as last saved.
    ///
    /// If a value changed both here and in the page, the page's version is kept as a
    /// conflict copy first. Missing reads as blank, so it never hides a value.
    #[serde(default)]
    pub base: EditableMeta,
}

impl Call for SaveMeta {
    const NAME: &'static str = "page.save_details";
    type Reply = Saved;
}
