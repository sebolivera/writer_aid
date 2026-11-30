//! The storage port: every change leaves the workspace through a [`Store`].

use core::fmt;
use std::collections::BTreeMap;

use wa_api::ApiError;
use wa_domain::{DeviceId, DeviceState, Page, PageId, Snapshot, SnapshotId, Tombstone};

use crate::workspace::Loaded;

/// Persists changes, one file per call. The app's store encrypts before writing.
pub trait Store {
    /// Saves a page, replacing its previous version.
    ///
    /// # Errors
    /// Returns a [`StoreError`] if the page could not be saved.
    fn put_page(&mut self, page: &Page) -> Result<(), StoreError>;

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

    /// Saves a device's state: always this device's, except when seeding the demo.
    ///
    /// # Errors
    /// Returns a [`StoreError`] if the state could not be saved.
    fn put_device(&mut self, device: &DeviceState) -> Result<(), StoreError>;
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
    /// Every snapshot.
    pub snapshots: BTreeMap<SnapshotId, Snapshot>,
    /// Latest state of each device.
    pub devices: BTreeMap<DeviceId, DeviceState>,
    /// Number of files written so far.
    pub writes: usize,
    /// When `true`, every write fails, to exercise error paths.
    pub refuse: bool,
}

impl MemoryStore {
    /// What a later unlock would read back.
    pub fn loaded(&self) -> Loaded {
        Loaded {
            pages: self.pages.values().cloned().collect(),
            tombstones: self.tombstones.values().copied().collect(),
            snapshots: self.snapshots.values().cloned().collect(),
            devices: self.devices.values().cloned().collect(),
        }
    }

    fn accept(&mut self) -> Result<(), StoreError> {
        if self.refuse {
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

    fn put_tombstone(&mut self, tombstone: &Tombstone) -> Result<(), StoreError> {
        self.accept()?;
        self.pages.remove(&tombstone.id);
        self.tombstones.insert(tombstone.id, *tombstone);
        Ok(())
    }

    fn put_snapshot(&mut self, snapshot: &Snapshot) -> Result<(), StoreError> {
        self.accept()?;
        self.snapshots.insert(snapshot.id, snapshot.clone());
        Ok(())
    }

    fn put_device(&mut self, device: &DeviceState) -> Result<(), StoreError> {
        self.accept()?;
        self.devices.insert(device.device, device.clone());
        Ok(())
    }
}

impl fmt::Debug for MemoryStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryStore")
            .field("pages", &self.pages.len())
            .field("tombstones", &self.tombstones.len())
            .field("snapshots", &self.snapshots.len())
            .field("devices", &self.devices.len())
            .field("writes", &self.writes)
            .field("refuse", &self.refuse)
            .finish()
    }
}
