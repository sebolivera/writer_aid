//! Pages: the single unit of content, stored as one encrypted file each.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::calendar::StoryCalendar;
use crate::ids::PageId;
use crate::kind::TemplateSpec;
use crate::rank::Rank;
use crate::slug::{FieldKey, KindKey};
use crate::story_date::StoryDate;
use crate::time::Timestamp;

/// Unknown keys of a stored object, kept as JSON. Every stored struct has them, so what a
/// newer app version adds survives an edit by this one (ADR 0014).
pub type Extra = BTreeMap<String, serde_json::Value>;

/// One page of the vault: a scene, a character sheet, a note, a template…
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    /// Random id; also the page's file name.
    pub id: PageId,
    /// Everything except the text.
    pub meta: PageMeta,
    /// The text, in Markdown with `[[links]]`, `TK` markers and `%%comments%%`.
    pub body: String,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Page metadata. Unknown keys written by newer app versions are kept in [`PageMeta::extra`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageMeta {
    /// Kind of the page, such as `scene`.
    pub kind: KindKey,
    /// Title shown everywhere; links follow the id, so renaming is free.
    pub title: String,
    /// Parent page in the tree; `None` for top-level pages.
    #[serde(default)]
    pub parent: Option<PageId>,
    /// Position among siblings.
    pub rank: Rank,
    /// Drafting status, for manuscript pages.
    #[serde(default)]
    pub status: Option<Status>,
    /// One-line summary shown in the binder.
    #[serde(default)]
    pub synopsis: String,
    /// Free tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Other names (e.g. "the Captain"), used by search and link suggestions.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Sheet values, keyed by the template's field keys.
    #[serde(default)]
    pub fields: BTreeMap<FieldKey, FieldValue>,
    /// Present only on template pages.
    #[serde(default)]
    pub template: Option<TemplateSpec>,
    /// When the page was created.
    pub created: Timestamp,
    /// When the page last changed.
    pub updated: Timestamp,
    /// When the page was moved to the trash, if it was.
    #[serde(default)]
    pub trashed: Option<Timestamp>,
    /// When it happens in the story (a scene), or a life span (a character). Added in 0.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub story_date: Option<StoryDate>,
    /// Present only on the story calendar page (kind `calendar`). Added in 0.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar: Option<StoryCalendar>,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Drafting status of a manuscript page, shown as a colored dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Only an idea so far.
    Idea,
    /// First draft written.
    Draft,
    /// Revised at least once.
    Revised,
    /// Done.
    Final,
}

/// A value stored in a sheet field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum FieldValue {
    /// Short free text.
    Text(String),
    /// Whole number.
    Number(i64),
    /// One option of a choice field.
    Choice(String),
    /// Link to one page.
    Link(PageId),
    /// Links to several pages.
    Links(Vec<PageId>),
}

/// What is stored in a page file: a live page or the marker left by a deletion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PageRecord {
    /// A live page (boxed: it is far larger than a tombstone).
    Live(Box<Page>),
    /// A permanently deleted page; kept so deletions sync to every device.
    Gone(Box<Tombstone>),
}

/// Marker left by a permanent deletion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tombstone {
    /// The deleted page.
    pub id: PageId,
    /// When it was deleted.
    pub deleted: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

#[cfg(test)]
mod tests {
    use super::{PageMeta, PageRecord};

    const STORED: &str = r#"{"kind":"scene","title":"Night","rank":"V","created":1,"updated":2,
        "mood":{"weather":"rain"},"pov":["a","b"]}"#;

    #[test]
    fn unknown_keys_survive_a_round_trip() {
        let meta: PageMeta = serde_json::from_str(STORED).unwrap();
        assert_eq!(meta.extra.len(), 2, "both unknown keys are kept");
        let written = serde_json::to_value(&meta).unwrap();
        assert_eq!(
            written["mood"]["weather"], "rain",
            "nested unknown value is written back"
        );
        assert_eq!(written["pov"][1], "b", "unknown list is written back");
        let again: PageMeta = serde_json::from_value(written).unwrap();
        assert_eq!(again, meta, "a second read sees the same metadata");
    }

    #[test]
    fn tombstones_are_tagged() {
        let text = r#"{"state":"gone","id":"00000000000000000000000001","deleted":5}"#;
        let record: PageRecord = serde_json::from_str(text).unwrap();
        assert!(
            matches!(record, PageRecord::Gone(_)),
            "state tag selects the variant"
        );
        assert_eq!(
            serde_json::to_string(&record).unwrap(),
            text,
            "written back unchanged"
        );
    }
}
