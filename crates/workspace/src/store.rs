//! The storage port: every change leaves the workspace through a [`Store`].

mod memory;

use wa_api::ApiError;
use wa_domain::{
    DeviceState, MarkRecord, Page, PageId, Relation, RelationTombstone, Snapshot,
    SnapshotTombstone, Tombstone,
};

pub use memory::MemoryStore;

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

    /// Saves a reading mark, or the marker of its deletion (ADR 0019).
    ///
    /// # Errors
    /// Returns a [`StoreError`] if the record could not be saved.
    fn put_mark(&mut self, record: &MarkRecord) -> Result<(), StoreError>;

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
