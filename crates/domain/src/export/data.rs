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

/// A snapshot's metadata as it was, and its unknown keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SnapshotData {
    /// The page's metadata when the snapshot was taken.
    pub(crate) meta: PageMeta,
    /// Unknown keys of the snapshot.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) snapshot: Extra,
}
