//! Binder, wiki and page editing calls.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wa_domain::{
    Behavior, FieldKey, FieldValue, KindKey, Page, PageId, Status, TemplateSpec, Timestamp,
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
}

/// Replaces the body (autosave).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveBody {
    /// The page.
    pub id: PageId,
    /// The full new body.
    pub body: String,
}

impl Call for SaveBody {
    const NAME: &'static str = "page.save_body";
    type Reply = Saved;
}

/// Replaces the body (autosave), keeping a version sync brought in after `base`.
///
/// Same call name as [`SaveBody`], which it replaces: `base` missing reads as `None`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveBodySince {
    /// The page.
    pub id: PageId,
    /// The full new body.
    pub body: String,
    /// The page's `updated` when the editor loaded it, then the last [`Saved::updated`].
    ///
    /// If sync replaced the page after it, that version is kept as a conflict copy.
    /// `None` skips the check.
    #[serde(default)]
    pub base: Option<Timestamp>,
}

impl Call for SaveBodySince {
    const NAME: &'static str = SaveBody::NAME;
    type Reply = Saved;
}

/// The metadata a writer edits directly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
}

/// Replaces the editable metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveMeta {
    /// The page.
    pub id: PageId,
    /// New values.
    pub meta: EditableMeta,
}

impl Call for SaveMeta {
    const NAME: &'static str = "page.save_meta";
    type Reply = Saved;
}
