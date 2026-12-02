//! One call's access to the workspace: its state, the store and the current time.

use wa_api::ApiError;
use wa_domain::{DeviceState, Extra, Page, PageId, Snapshot, Timestamp, Tombstone};

use crate::state::State;
use crate::store::Store;

/// What a handler may touch while answering one call.
///
/// Every write goes to the store first; memory changes only once the store accepted it.
pub(crate) struct Ctx<'a> {
    pub(crate) state: &'a mut State,
    pub(crate) store: &'a mut dyn Store,
    pub(crate) now: Timestamp,
}

impl Ctx<'_> {
    /// Saves a page, then updates memory, the index and derived data.
    pub(crate) fn put_page(&mut self, page: Page) -> Result<(), ApiError> {
        self.store.put_page(&page)?;
        self.state.commit(page);
        Ok(())
    }

    /// Saves a page over a version its writer had not seen, which must be kept as a copy.
    pub(crate) fn put_unrelated(&mut self, page: Page) -> Result<(), ApiError> {
        self.store.put_unrelated(&page)?;
        self.state.commit(page);
        Ok(())
    }

    /// Deletes a page for good, leaving a tombstone so the deletion syncs.
    pub(crate) fn purge(&mut self, id: PageId) -> Result<(), ApiError> {
        let tombstone = Tombstone {
            id,
            deleted: self.now,
            extra: Extra::new(),
        };
        self.store.put_tombstone(&tombstone)?;
        self.state.forget(id);
        self.state.tombstones.insert(id, tombstone);
        Ok(())
    }

    /// Saves a new snapshot.
    pub(crate) fn put_snapshot(&mut self, snapshot: Snapshot) -> Result<(), ApiError> {
        self.store.put_snapshot(&snapshot)?;
        self.state.snapshots.insert(snapshot.id, snapshot);
        Ok(())
    }

    /// Saves a device's state.
    pub(crate) fn put_device(&mut self, device: DeviceState) -> Result<(), ApiError> {
        self.store.put_device(&device)?;
        self.state.devices.insert(device.device, device);
        Ok(())
    }

    /// Changes this device's state and saves it.
    pub(crate) fn update_device(
        &mut self,
        change: impl FnOnce(&mut DeviceState),
    ) -> Result<(), ApiError> {
        let mut device = self.state.my_device();
        change(&mut device);
        self.put_device(device)
    }
}
