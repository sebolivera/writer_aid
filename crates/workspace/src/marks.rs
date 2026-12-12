//! What the app does to reading marks around sync (ADR 0019): take in what sync stored,
//! keep versions that lost, and sweep those of purged pages.

use core::fmt;
use std::collections::BTreeMap;

use wa_api::ApiError;
use wa_domain::{Extra, Mark, MarkId, MarkRecord, MarkTombstone, PageId, Timestamp};

use crate::store::Store;
use crate::workspace::Workspace;

/// The reading marks of a workspace; from [`Workspace::marks`].
pub struct Marks<'a, S> {
    pub(crate) workspace: &'a mut Workspace<S>,
}

impl<S> fmt::Debug for Marks<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.workspace.state.marks.len();
        f.debug_struct("Marks").field("count", &count).finish()
    }
}

impl<S: Store> Marks<'_, S> {
    /// Takes in a mark or its marker that sync already stored; writes nothing.
    pub fn apply(&mut self, record: MarkRecord) {
        self.workspace.state.marks.insert(record.id(), record);
    }

    /// Drops a mark whose file can no longer be read here; writes nothing.
    pub fn forget(&mut self, id: MarkId) {
        self.workspace.state.marks.remove(&id);
    }

    /// Keeps a version of a mark that lost a conflict as the new mark `id`. Answers false
    /// and writes nothing if `id` was used before, so keeping it again adds nothing.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn add_copy(&mut self, id: MarkId, version: Mark) -> Result<bool, ApiError> {
        if self.workspace.state.marks.contains_key(&id) {
            return Ok(false);
        }
        let copy = Mark {
            id,
            conflict: true,
            ..version
        };
        self.workspace
            .cx(copy.updated)
            .put_mark(MarkRecord::Live(Box::new(copy)))?;
        Ok(true)
    }

    /// Writes the marker of `id` again, after a live version came back over it.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn bury(&mut self, id: MarkId, now: Timestamp) -> Result<(), ApiError> {
        let Some(MarkRecord::Live(mark)) = self.workspace.state.marks.get(&id) else {
            return Ok(());
        };
        let gone = MarkTombstone {
            id,
            page: mark.page,
            deleted: now,
            extra: Extra::new(),
        };
        self.workspace
            .cx(now)
            .put_mark(MarkRecord::Gone(Box::new(gone)))
    }

    /// How many marks sync kept as conflicts wait for the writer.
    pub fn open_conflicts(&self) -> usize {
        crate::calls::reading::open_conflicts(&self.workspace.state)
    }

    /// Replaces every mark whose page is purged by its marker: those that arrived after
    /// the purge, or that a failed write left. A mark changed after the purge is kept as
    /// a conflict instead. Answers how many markers were written.
    ///
    /// # Errors
    /// Fails if the store refuses a write; the rest wait for the next call.
    pub fn sweep(&mut self, now: Timestamp) -> Result<usize, ApiError> {
        let mut cx = self.workspace.cx(now);
        let purged: BTreeMap<PageId, Timestamp> = cx
            .state
            .tombstones
            .values()
            .map(|it| (it.id, it.deleted))
            .collect();
        cx.purge_marks(|page| purged.get(&page).copied())
    }
}
