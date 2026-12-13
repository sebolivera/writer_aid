//! The workspace: decrypted pages in memory, answering calls and persisting each change.

use core::fmt;

use serde_json::Value;
use wa_api::{ApiError, Request};
use wa_domain::{
    DeviceId, DeviceState, MarkRecord, Page, PageId, PageRecord, Relation, Snapshot, SnapshotId,
    SnapshotRecord, Timestamp, Tombstone,
};

use crate::ctx::Ctx;
use crate::marks::Marks;
use crate::relations::Relations;
use crate::state::State;
use crate::store::Store;
use crate::{dispatch, hooks, seed};

/// Everything read from the vault at unlock, already decrypted.
#[derive(Clone, Default)]
pub struct Loaded {
    /// Pages, trashed ones included.
    pub pages: Vec<Page>,
    /// Markers of purged pages; a page that has one is dropped.
    pub tombstones: Vec<Tombstone>,
    /// Every snapshot.
    pub snapshots: Vec<Snapshot>,
    /// Every device's state.
    pub devices: Vec<DeviceState>,
    /// Every reading mark, and markers of deleted ones.
    pub marks: Vec<MarkRecord>,
    /// Live relationships; removed ones are left out.
    pub relations: Vec<Relation>,
}

/// The decrypted vault in memory: answers calls and writes every change to its [`Store`].
///
/// It never reads a clock or touches the disk: callers pass `now`, the store persists.
pub struct Workspace<S> {
    pub(crate) state: State,
    pub(crate) store: S,
}

impl<S: Store> Workspace<S> {
    /// Opens what the vault held at unlock, for the device `me` called `device_name`.
    pub fn open(loaded: Loaded, me: DeviceId, device_name: String, store: S) -> Self {
        Self {
            state: State::load(loaded, me, device_name),
            store,
        }
    }

    /// Starts a new vault: starter templates and "My Book" › "Chapter 1" › "Scene 1".
    ///
    /// # Errors
    /// Fails if the store refuses a write or no randomness is available for ids.
    pub fn create_new(
        me: DeviceId,
        device_name: String,
        store: S,
        now: Timestamp,
    ) -> Result<Self, ApiError> {
        let mut workspace = Self::open(Loaded::default(), me, device_name, store);
        seed::starter(&mut workspace.cx(now))?;
        Ok(workspace)
    }

    /// The synthetic demo world, with stable ids (see [`crate::demo_page_id`]).
    ///
    /// Every page and both devices' states are written through `store`.
    ///
    /// # Errors
    /// Fails if the store refuses a write or no randomness is available.
    #[cfg(feature = "demo")]
    pub fn demo(store: S, now: Timestamp) -> Result<Self, ApiError> {
        let demo = crate::demo::build(now)?;
        let mut workspace = Self::open(Loaded::default(), demo.me, demo.name.clone(), store);
        crate::demo::write(&mut workspace.cx(now), demo)?;
        Ok(workspace)
    }

    /// Answers one call by its name; see `crates/api` for the shapes.
    ///
    /// # Errors
    /// [`ApiError::UnknownCall`] for calls the app answers itself, [`ApiError::NotFound`]
    /// or [`ApiError::Invalid`] for bad requests, [`ApiError::Storage`] when a write fails.
    pub fn handle(&mut self, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
        dispatch::handle(&mut self.cx(now), request)
    }

    /// Keeps a version that lost a conflict as the page `id`, right after the original.
    ///
    /// It gets the title "… (conflict copy)" and the tag `conflict`. Answers false and
    /// writes nothing if `id` was used before, so keeping a version again adds nothing.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn add_conflict_copy(
        &mut self,
        id: PageId,
        version: Page,
        now: Timestamp,
    ) -> Result<bool, ApiError> {
        hooks::copy_once(&mut self.cx(now), id, version)
    }

    /// The conflict copies that saves made since the last time this was asked.
    pub fn take_copies(&mut self) -> Vec<PageId> {
        core::mem::take(&mut self.state.copies)
    }

    /// Replaces the page `id` with a tombstone again, after it came back by mistake.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn bury(&mut self, id: PageId, now: Timestamp) -> Result<(), ApiError> {
        self.cx(now).purge(id)
    }

    /// Takes in a page version or deletion that sync already stored; writes nothing.
    pub fn apply_page(&mut self, record: PageRecord) {
        self.state.apply(record);
    }

    /// Takes in a snapshot or its marker that sync already stored; writes nothing.
    pub fn apply_snapshot(&mut self, record: SnapshotRecord) {
        match record {
            SnapshotRecord::Live(snapshot) => {
                self.state.snapshots.insert(snapshot.id, *snapshot);
            },
            SnapshotRecord::Gone(gone) => {
                self.state.snapshots.remove(&gone.id);
            },
        }
    }

    /// Drops a snapshot whose file can no longer be read here (damaged, or from a newer
    /// app); writes nothing, so that file is never written over.
    pub fn forget_snapshot(&mut self, id: SnapshotId) {
        self.state.snapshots.remove(&id);
    }

    /// Replaces every snapshot whose page is purged by its marker: those that arrived
    /// after the purge, or that a failed write left. Answers how many.
    ///
    /// # Errors
    /// Fails if the store refuses a write; the rest wait for the next call.
    pub fn purge_leftover_snapshots(&mut self, now: Timestamp) -> Result<usize, ApiError> {
        let mut cx = self.cx(now);
        let purged: std::collections::BTreeSet<PageId> =
            cx.state.tombstones.keys().copied().collect();
        cx.purge_snapshots(|page| purged.contains(&page))
    }

    /// Takes in a device's state that sync already stored; writes nothing.
    pub fn apply_device(&mut self, device: DeviceState) {
        self.state.devices.insert(device.device, device);
    }

    /// This device's state file and requests to lock, for the app (ADR 0020).
    pub const fn devices(&mut self) -> crate::devices::Devices<'_, S> {
        crate::devices::Devices { workspace: self }
    }

    /// The reading marks, for sync and the app (ADR 0019).
    pub const fn marks(&mut self) -> Marks<'_, S> {
        Marks { workspace: self }
    }

    /// The relationships, for sync and the app (ADR 0018).
    pub const fn relations(&mut self) -> Relations<'_, S> {
        Relations { workspace: self }
    }

    /// The store, for the app to inspect (pending uploads, for example).
    pub const fn store(&self) -> &S {
        &self.store
    }

    /// The store, mutably.
    pub const fn store_mut(&mut self) -> &mut S {
        &mut self.store
    }

    pub(crate) fn cx(&mut self, now: Timestamp) -> Ctx<'_> {
        Ctx {
            state: &mut self.state,
            store: &mut self.store,
            now,
        }
    }
}

impl fmt::Debug for Loaded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Loaded")
            .field("pages", &self.pages.len())
            .field("tombstones", &self.tombstones.len())
            .field("snapshots", &self.snapshots.len())
            .field("devices", &self.devices.len())
            .field("marks", &self.marks.len())
            .field("relations", &self.relations.len())
            .finish()
    }
}

impl<S> fmt::Debug for Workspace<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Workspace")
            .field("pages", &self.state.pages.len())
            .field("snapshots", &self.state.snapshots.len())
            .field("devices", &self.state.devices.len())
            .field("marks", &self.state.marks.len())
            .field("relations", &self.state.relations.len())
            .finish_non_exhaustive()
    }
}
