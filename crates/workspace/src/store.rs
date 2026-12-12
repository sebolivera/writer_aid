//! The storage port: every change leaves the workspace through a [`Store`].

use core::fmt;
use core::hash::{Hash as _, Hasher as _};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::DefaultHasher;

use wa_api::ApiError;
use wa_domain::{
    DeviceId, DeviceState, Page, PageId, Relation, RelationId, RelationTombstone, Snapshot,
    SnapshotId, SnapshotTombstone, Tombstone,
};

use crate::workspace::Loaded;

/// Persists changes, one file per call. The app's store encrypts before writing.
pub trait Store {
    /// Saves a page, replacing its previous version.
    ///
    /// # Errors
    /// Returns a [`StoreError`] if the page could not be saved.
    fn put_page(&mut self, page: &Page) -> Result<(), StoreError>;

    /// Saves a page that is not built on the version it replaces, because its writer had
    /// not seen that one. The caller kept that version as a copy; the new one must not
    /// claim it, or the claim could outlive the copy (ADR 0013).
    ///
    /// # Errors
    /// Returns a [`StoreError`] if the page could not be saved.
    fn put_unrelated(&mut self, page: &Page) -> Result<(), StoreError>;

    /// The id of conflict copy number `attempt` of the version of `page` stored now: the
    /// same on every device that keeps this version.
    ///
    /// # Errors
    /// Returns a [`StoreError`] if no version of the page is known.
    fn copy_id(&self, page: PageId, attempt: u32) -> Result<PageId, StoreError>;

    /// Replaces a page by the marker of its permanent deletion.
    ///
    /// # Errors
    /// Returns a [`StoreError`] if the marker could not be saved.
    fn put_tombstone(&mut self, tombstone: &Tombstone) -> Result<(), StoreError>;

    /// Saves a new snapshot.
    ///
    /// # Errors
    /// Returns a [`StoreError`] if the snapshot could not be saved.
    fn put_snapshot(&mut self, snapshot: &Snapshot) -> Result<(), StoreError>;

    /// Replaces a snapshot of a purged page by its marker, built on the snapshot it
    /// replaces (ADR 0016).
    ///
    /// # Errors
    /// Returns a [`StoreError`] if the marker could not be saved.
    fn put_snapshot_tombstone(&mut self, tombstone: &SnapshotTombstone) -> Result<(), StoreError>;

    /// Saves a device's state: always this device's, except when seeding the demo.
    ///
    /// # Errors
    /// Returns a [`StoreError`] if the state could not be saved.
    fn put_device(&mut self, device: &DeviceState) -> Result<(), StoreError>;

    /// Saves a relationship, replacing its previous version.
    ///
    /// # Errors
    /// Returns a [`StoreError`] if the relationship could not be saved.
    fn put_relation(&mut self, relation: &Relation) -> Result<(), StoreError>;

    /// Replaces a relationship by the marker of its removal (ADR 0018).
    ///
    /// # Errors
    /// Returns a [`StoreError`] if the marker could not be saved.
    fn put_relation_tombstone(&mut self, tombstone: &RelationTombstone) -> Result<(), StoreError>;
}

/// Why a change could not be persisted. Messages never contain writing.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    /// The vault is locked, so nothing can be encrypted.
    #[error("the vault is locked")]
    Locked,
    /// Writing failed, for example because the disk is full.
    #[error("could not save: {0}")]
    Write(String),
}

impl From<StoreError> for ApiError {
    fn from(value: StoreError) -> Self {
        match value {
            StoreError::Locked => Self::Locked,
            StoreError::Write(reason) => Self::Storage(reason),
        }
    }
}

/// A [`Store`] keeping the latest version of everything in memory, for tests and the demo.
#[derive(Default)]
pub struct MemoryStore {
    /// Latest version of each page that is not purged.
    pub pages: BTreeMap<PageId, Page>,
    /// Markers of purged pages.
    pub tombstones: BTreeMap<PageId, Tombstone>,
    /// Every snapshot that is not replaced by its marker.
    pub snapshots: BTreeMap<SnapshotId, Snapshot>,
    /// Markers of snapshots whose page was purged.
    pub snapshot_tombstones: BTreeMap<SnapshotId, SnapshotTombstone>,
    /// Latest state of each device.
    pub devices: BTreeMap<DeviceId, DeviceState>,
    /// Relationships that are not removed.
    pub relations: BTreeMap<RelationId, Relation>,
    /// Markers of removed relationships.
    pub relation_tombstones: BTreeMap<RelationId, RelationTombstone>,
    /// Number of files written so far.
    pub writes: usize,
    /// When `true`, every write fails, to exercise error paths.
    pub refuse: bool,
    /// Snapshots whose file this store refuses to write, like one the app cannot read.
    pub refuse_snapshots: BTreeSet<SnapshotId>,
    /// Relationships whose marker this store refuses to write.
    pub refuse_relations: BTreeSet<RelationId>,
    /// How many more writes succeed; `None` for all of them.
    pub accept_only: Option<usize>,
}

impl MemoryStore {
    /// What a later unlock would read back.
    pub fn loaded(&self) -> Loaded {
        Loaded {
            pages: self.pages.values().cloned().collect(),
            tombstones: self.tombstones.values().cloned().collect(),
            snapshots: self.snapshots.values().cloned().collect(),
            devices: self.devices.values().cloned().collect(),
            relations: self.relations.values().cloned().collect(),
        }
    }

    fn accept(&mut self) -> Result<(), StoreError> {
        let full = self.accept_only == Some(0);
        self.accept_only = self.accept_only.map(|left| left.saturating_sub(1));
        if self.refuse || full {
            return Err(StoreError::Write(
                "this memory store refuses writes".to_owned(),
            ));
        }
        self.writes = self.writes.saturating_add(1);
        Ok(())
    }
}

impl Store for MemoryStore {
    fn put_page(&mut self, page: &Page) -> Result<(), StoreError> {
        self.accept()?;
        self.tombstones.remove(&page.id);
        self.pages.insert(page.id, page.clone());
        Ok(())
    }

    fn put_unrelated(&mut self, page: &Page) -> Result<(), StoreError> {
        self.put_page(page)
    }

    fn copy_id(&self, page: PageId, attempt: u32) -> Result<PageId, StoreError> {
        let held = self.pages.get(&page);
        let held = held.ok_or_else(|| StoreError::Write("no such page".to_owned()))?;
        let half = |salt: u8| {
            let mut hasher = DefaultHasher::new();
            (salt, page.as_bytes(), &held.body, attempt).hash(&mut hasher);
            format!("{:?}", held.meta).hash(&mut hasher);
            u128::from(hasher.finish())
        };
        let id = (half(0) << 64_u32) | half(1);
        Ok(PageId::from_bytes(id.to_be_bytes()))
    }

    fn put_tombstone(&mut self, tombstone: &Tombstone) -> Result<(), StoreError> {
        self.accept()?;
        self.pages.remove(&tombstone.id);
        self.tombstones.insert(tombstone.id, tombstone.clone());
        Ok(())
    }

    fn put_snapshot(&mut self, snapshot: &Snapshot) -> Result<(), StoreError> {
        self.accept()?;
        self.snapshots.insert(snapshot.id, snapshot.clone());
        Ok(())
    }

    fn put_snapshot_tombstone(&mut self, tombstone: &SnapshotTombstone) -> Result<(), StoreError> {
        if self.refuse_snapshots.contains(&tombstone.id) {
            return Err(StoreError::Write(
                "this snapshot file is refused".to_owned(),
            ));
        }
        self.accept()?;
        self.snapshots.remove(&tombstone.id);
        self.snapshot_tombstones
            .insert(tombstone.id, tombstone.clone());
        Ok(())
    }

    fn put_device(&mut self, device: &DeviceState) -> Result<(), StoreError> {
        self.accept()?;
        self.devices.insert(device.device, device.clone());
        Ok(())
    }

    fn put_relation(&mut self, relation: &Relation) -> Result<(), StoreError> {
        self.accept()?;
        self.relation_tombstones.remove(&relation.id);
        self.relations.insert(relation.id, relation.clone());
        Ok(())
    }

    fn put_relation_tombstone(&mut self, tombstone: &RelationTombstone) -> Result<(), StoreError> {
        if self.refuse_relations.contains(&tombstone.id) {
            return Err(StoreError::Write(
                "this relationship file is refused".to_owned(),
            ));
        }
        self.accept()?;
        self.relations.remove(&tombstone.id);
        self.relation_tombstones
            .insert(tombstone.id, tombstone.clone());
        Ok(())
    }
}

impl fmt::Debug for MemoryStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryStore")
            .field("pages", &self.pages.len())
            .field("tombstones", &self.tombstones.len())
            .field("snapshots", &self.snapshots.len())
            .field("snapshot_tombstones", &self.snapshot_tombstones.len())
            .field("devices", &self.devices.len())
            .field("relations", &self.relations.len())
            .field("relation_tombstones", &self.relation_tombstones.len())
            .field("writes", &self.writes)
            .field("refuse", &self.refuse)
            .field("refuse_snapshots", &self.refuse_snapshots.len())
            .field("refuse_relations", &self.refuse_relations.len())
            .field("accept_only", &self.accept_only)
            .finish()
    }
}
