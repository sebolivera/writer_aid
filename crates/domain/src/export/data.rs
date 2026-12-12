//! The `writer-aid` front matter value: what a page or snapshot holds beyond the readable keys.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::kind::TemplateSpec;
use crate::page::{Extra, FieldValue, PageMeta};
use crate::slug::FieldKey;

/// Front matter key holding [`PageData`] or [`SnapshotData`] as one line of JSON.
pub(crate) const KEY: &str = "writer-aid";

/// Exact sheet values, template definition and unknown keys of a page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PageData {
    /// Sheet values, links by page id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) fields: BTreeMap<FieldKey, FieldValue>,
    /// The kind definition, on template pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) template: Option<TemplateSpec>,
    /// Unknown keys of the metadata.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) meta: Extra,
    /// Unknown keys of the page.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) page: Extra,
}

impl PageData {
    /// Whether there is nothing to write.
    pub(crate) fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// Keys of the metadata for the `meta` map: the unknown ones, and those that builds before
/// 0.4 do not know (story date, calendar), so their import keeps them as unknown keys.
pub(crate) fn later_keys(meta: &PageMeta) -> Extra {
    let mut keys = meta.extra.clone();
    let date = meta.story_date.as_ref().map(serde_json::to_value);
    let calendar = meta.calendar.as_ref().map(serde_json::to_value);
    for (key, value) in [(STORY_DATE, date), (CALENDAR, calendar)] {
        if let Some(Ok(value)) = value {
            keys.insert(key.to_owned(), value);
        }
    }
    keys
}

/// Where `later_keys` puts a story date and a calendar.
pub(crate) const STORY_DATE: &str = "story_date";
/// See [`STORY_DATE`].
pub(crate) const CALENDAR: &str = "calendar";

/// A snapshot's metadata as it was, and its unknown keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SnapshotData {
    /// The page's metadata when the snapshot was taken.
    pub(crate) meta: PageMeta,
    /// Unknown keys of the snapshot.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) snapshot: Extra,
}
