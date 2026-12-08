//! Relationships between pages: listed per page or for the whole vault, saved, removed.

use serde::{Deserialize, Serialize};
use wa_domain::{KindKey, PageId, RelationId};

use crate::Call;

/// What the writer edits in a relationship.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationDraft {
    /// One page.
    pub from: Option<PageId>,
    /// The other page.
    pub to: Option<PageId>,
    /// What `from` is to `to`, such as "mentor of".
    pub label: String,
    /// What `to` is to `from`, such as "student of".
    pub back: String,
    /// A free note.
    pub note: String,
    /// The story day it begins on, reserved for the story calendar; kept as it is.
    pub start: Option<i64>,
    /// The story day it ends on, reserved like `start`.
    pub end: Option<i64>,
}

/// One relationship as seen from one page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationRow {
    /// The relationship.
    pub id: RelationId,
    /// The page at the other end.
    pub other: PageId,
    /// Its title; empty when that page is not here.
    pub title: String,
    /// Its kind, when it is here.
    pub kind: Option<KindKey>,
    /// What the other page is to this one, such as "sister of".
    pub role: String,
    /// Whether sync kept it from a version that lost a conflict.
    pub conflict: bool,
    /// The relationship as stored: what an edit starts from and is checked against.
    pub draft: RelationDraft,
}

/// One page and its relationships, for the vault-wide list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationGroup {
    /// The page.
    pub page: PageId,
    /// Its title.
    pub title: String,
    /// Its kind.
    pub kind: KindKey,
    /// Its relationships, by the other page's title.
    pub rows: Vec<RelationRow>,
}

/// Lists the relationships of one page, by the other page's title. Relationships with a
/// page in the trash are left out until it is restored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListRelations {
    /// The page.
    pub page: PageId,
}

impl Call for ListRelations {
    const NAME: &'static str = "relation.list";
    type Reply = Vec<RelationRow>;
}

/// Lists every page that has relationships, characters first, then by title.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllRelations;

impl Call for AllRelations {
    const NAME: &'static str = "relation.all";
    type Reply = Vec<RelationGroup>;
}

/// Adds a relationship (`id` none) or changes one. A change needs `base`, the relationship
/// as the writer saw it; if it changed since, nothing is saved and `Invalid` is answered.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveRelation {
    /// The relationship to change, or none for a new one.
    pub id: Option<RelationId>,
    /// What the writer started from.
    pub base: Option<RelationDraft>,
    /// What it should say now. Both pages are needed, different and not in the trash.
    pub draft: RelationDraft,
}

impl Call for SaveRelation {
    const NAME: &'static str = "relation.save";
    type Reply = RelationId;
}

/// Removes a relationship for good; a marker takes its place so every device removes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveRelation {
    /// The relationship.
    pub id: RelationId,
}

impl Call for RemoveRelation {
    const NAME: &'static str = "relation.remove";
    type Reply = ();
}
