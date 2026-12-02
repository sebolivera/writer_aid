//! Snapshots: frozen copies of a page, taken before revising or when freezing a draft.

use serde::{Deserialize, Serialize};

use crate::ids::{PageId, SnapshotId};
use crate::page::{Extra, PageMeta};
use crate::time::Timestamp;

/// A frozen copy of one page. Never modified after creation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    /// Random id; also the snapshot's file name.
    pub id: SnapshotId,
    /// The page this is a copy of.
    pub page: PageId,
    /// Label such as "Draft 1" or "before cutting the flashback".
    pub label: String,
    /// When it was taken.
    pub taken: Timestamp,
    /// Metadata at that moment.
    pub meta: PageMeta,
    /// Text at that moment.
    pub body: String,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}
