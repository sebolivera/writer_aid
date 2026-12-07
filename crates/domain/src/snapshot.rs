//! Snapshots: frozen copies of a page, taken before revising or when freezing a draft.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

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

/// Marker left in a snapshot's file once its page was purged (ADR 0016). It holds no
/// writing: no label, details or text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotTombstone {
    /// The snapshot it replaces; also the file name.
    pub id: SnapshotId,
    /// The purged page the snapshot was a copy of.
    pub page: PageId,
    /// When it was written.
    pub deleted: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// What is stored in a snapshot file.
///
/// A live snapshot is stored as it always was, without a `state` key, so files written
/// before tombstones existed read the same. A tombstone has `"state": "gone"`; any other
/// `state` is refused, as a record of a newer version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnapshotRecord {
    /// The snapshot (boxed: it is far larger than a tombstone).
    Live(Box<Snapshot>),
    /// The marker left once its page was purged.
    Gone(Box<SnapshotTombstone>),
}

/// The tagged form of a tombstone, as written.
#[derive(Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum Tagged {
    Gone(Box<SnapshotTombstone>),
}

impl Serialize for SnapshotRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Live(snapshot) => snapshot.serialize(serializer),
            Self::Gone(gone) => Tagged::Gone(gone.clone()).serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for SnapshotRecord {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        if value.get("state").is_some() {
            let Tagged::Gone(gone) = serde_json::from_value(value).map_err(D::Error::custom)?;
            return Ok(Self::Gone(gone));
        }
        serde_json::from_value(value)
            .map(Self::Live)
            .map_err(D::Error::custom)
    }
}

impl SnapshotRecord {
    /// The snapshot's id, whichever state it is in.
    pub const fn id(&self) -> SnapshotId {
        match self {
            Self::Live(snapshot) => snapshot.id,
            Self::Gone(gone) => gone.id,
        }
    }
}
