//! One call's access to the workspace: its state, the store and the current time.

use wa_api::ApiError;
use wa_domain::{
    DeviceState, Extra, Mark, MarkRecord, MarkTombstone, Page, PageId, Relation, RelationId,
    RelationTombstone, Snapshot, SnapshotTombstone, Timestamp, Tombstone,
};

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

    /// Deletes a page for good, leaving a tombstone so the deletion syncs, then its
    /// snapshots, each leaving its own. Only the page's tombstone can fail the purge: a
    /// marker that could not be written is left to `Workspace::purge_leftover_snapshots`.
    pub(crate) fn purge(&mut self, id: PageId) -> Result<(), ApiError> {
        let tombstone = Tombstone {
            id,
            deleted: self.now,
            extra: Extra::new(),
        };
        self.store.put_tombstone(&tombstone)?;
        self.state.forget(id);
        self.state.tombstones.insert(id, tombstone);
        let _later = self.purge_snapshots(|page| page == id);
        let now = self.now;
        let _marks_later = self.purge_marks(|page| (page == id).then_some(now));
        let _also_later = self.purge_relations(|page| page == id);
        Ok(())
    }

    /// Replaces every relationship with a page `purged` says yes to by its marker, like
    /// [`Ctx::purge_snapshots`]: a failed write skips only that one, answered at the end.
    /// A copy flagged `conflict` holds an edit made meanwhile: it is never marked here and
    /// stays visible until the writer removes it (ADR 0018).
    pub(crate) fn purge_relations(
        &mut self,
        purged: impl Fn(PageId) -> bool,
    ) -> Result<usize, ApiError> {
        let doomed: Vec<RelationId> = self
            .state
            .relations
            .values()
            .filter(|relation| !relation.conflict && (purged(relation.from) || purged(relation.to)))
            .map(|relation| relation.id)
            .collect();
        let (mut written, mut failed) = (0, None);
        for id in doomed {
            match self.remove_relation(id) {
                Ok(()) => written += 1,
                Err(err) => failed = failed.or(Some(err)),
            }
        }
        failed.map_or(Ok(written), Err)
    }

    /// Saves a relationship.
    pub(crate) fn put_relation(&mut self, relation: Relation) -> Result<(), ApiError> {
        self.store.put_relation(&relation)?;
        self.state.relations.insert(relation.id, relation);
        Ok(())
    }

    /// Replaces a relationship by the marker of its removal.
    pub(crate) fn remove_relation(&mut self, id: RelationId) -> Result<(), ApiError> {
        let tombstone = RelationTombstone {
            id,
            deleted: self.now,
            extra: Extra::new(),
        };
        self.store.put_relation_tombstone(&tombstone)?;
        self.state.relations.remove(&id);
        Ok(())
    }

    /// Replaces every snapshot of a page `purged` says yes to by its marker; answers how
    /// many. A write that fails skips only that snapshot, which stays for a later call;
    /// the first such error is answered once all were tried.
    pub(crate) fn purge_snapshots(
        &mut self,
        purged: impl Fn(PageId) -> bool,
    ) -> Result<usize, ApiError> {
        let doomed: Vec<_> = self
            .state
            .snapshots
            .values()
            .filter(|snapshot| purged(snapshot.page))
            .map(|snapshot| (snapshot.id, snapshot.page))
            .collect();
        let (mut written, mut failed) = (0, None);
        for (id, page) in doomed {
            let tombstone = SnapshotTombstone {
                id,
                page,
                deleted: self.now,
                extra: Extra::new(),
            };
            match self.store.put_snapshot_tombstone(&tombstone) {
                Ok(()) => {
                    self.state.snapshots.remove(&id);
                    written += 1;
                },
                Err(err) => failed = failed.or(Some(err)),
            }
        }
        failed.map_or(Ok(written), |err| Err(err.into()))
    }

    /// Replaces every live mark on a page `purged_at` names a purge time for by its marker;
    /// answers how many. Like [`Self::purge_snapshots`], a failed write skips only that mark.
    /// Versions sync kept (`conflict`) are never swept, and a mark changed after the purge
    /// becomes one: the writer sees it in the queue (ADR 0019).
    pub(crate) fn purge_marks(
        &mut self,
        purged_at: impl Fn(PageId) -> Option<Timestamp>,
    ) -> Result<usize, ApiError> {
        let doomed: Vec<(Mark, Timestamp)> = self
            .state
            .marks
            .values()
            .filter_map(|record| match record {
                MarkRecord::Live(mark) if !mark.conflict => {
                    Some(((**mark).clone(), purged_at(mark.page)?))
                },
                MarkRecord::Live(_) | MarkRecord::Gone(_) => None,
            })
            .collect();
        let (mut written, mut failed) = (0, None);
        for (mark, purged) in doomed {
            let swept = mark.updated <= purged;
            let record = if swept {
                MarkRecord::Gone(Box::new(MarkTombstone {
                    id: mark.id,
                    page: mark.page,
                    deleted: self.now,
                    extra: Extra::new(),
                }))
            } else {
                MarkRecord::Live(Box::new(Mark {
                    conflict: true,
                    ..mark
                }))
            };
            match self.put_mark(record) {
                Ok(()) => written += usize::from(swept),
                Err(err) => failed = failed.or(Some(err)),
            }
        }
        failed.map_or(Ok(written), Err)
    }

    /// Saves a mark or its marker.
    pub(crate) fn put_mark(&mut self, record: MarkRecord) -> Result<(), ApiError> {
        self.store.put_mark(&record)?;
        self.state.marks.insert(record.id(), record);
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

    /// Changes this device's state and saves it, with this build and the time (ADR 0020).
    pub(crate) fn update_device(
        &mut self,
        change: impl FnOnce(&mut DeviceState),
    ) -> Result<(), ApiError> {
        let mut device = self.state.my_device();
        change(&mut device);
        device.build = Some(env!("CARGO_PKG_VERSION").to_owned());
        device.seen = Some(self.now);
        if let Some((vault, _rekeyed)) = self.state.vault {
            device.vault = Some(vault);
        }
        self.put_device(device)
    }
}
