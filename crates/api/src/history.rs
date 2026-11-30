//! Snapshots and draft freezing.

use serde::{Deserialize, Serialize};
use wa_domain::{PageId, SnapshotId, Timestamp};

use crate::Call;

/// A snapshot as listed under a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotInfo {
    /// The snapshot.
    pub id: SnapshotId,
    /// Its label.
    pub label: String,
    /// When it was taken.
    pub taken: Timestamp,
    /// Word count at that time.
    pub words: u32,
}

/// Freezes the current state of one page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeSnapshot {
    /// The page.
    pub id: PageId,
    /// Label, such as "before revision".
    pub label: String,
}

impl Call for TakeSnapshot {
    const NAME: &'static str = "snapshot.take";
    type Reply = SnapshotId;
}

/// Lists a page's snapshots, newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListSnapshots {
    /// The page.
    pub id: PageId,
}

impl Call for ListSnapshots {
    const NAME: &'static str = "snapshot.list";
    type Reply = Vec<SnapshotInfo>;
}

/// Restores a snapshot's text and metadata (the current state is snapshotted first).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreSnapshot {
    /// The snapshot to restore.
    pub snapshot: SnapshotId,
}

impl Call for RestoreSnapshot {
    const NAME: &'static str = "snapshot.restore";
    type Reply = ();
}

/// Snapshots every manuscript page under one label, such as "Draft 1".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreezeDraft {
    /// The label shared by all snapshots.
    pub label: String,
}

impl Call for FreezeDraft {
    const NAME: &'static str = "draft.freeze";
    type Reply = u32;
}
