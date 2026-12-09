//! What the app does to relationships around sync (ADR 0018): take in what sync stored,
//! keep versions that lost, and remove those of purged pages.

use core::fmt;
use std::collections::BTreeSet;

use wa_api::ApiError;
use wa_domain::{PageId, Relation, RelationId, RelationRecord, Timestamp};

use crate::store::Store;
use crate::workspace::Workspace;

/// The relationships of a workspace; from [`Workspace::relations`].
pub struct Relations<'a, S> {
    pub(crate) workspace: &'a mut Workspace<S>,
}

impl<S> fmt::Debug for Relations<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.workspace.state.relations.len();
        f.debug_struct("Relations").field("count", &count).finish()
    }
}

impl<S: Store> Relations<'_, S> {
    /// Takes in a relationship or its marker that sync already stored; writes nothing.
    pub fn apply(&mut self, record: RelationRecord) {
        let held = &mut self.workspace.state.relations;
        match record {
            RelationRecord::Live(relation) => {
                held.insert(relation.id, *relation);
            },
            RelationRecord::Gone(gone) => {
                held.remove(&gone.id);
            },
        }
    }

    /// Drops a relationship whose file can no longer be read here; writes nothing, so that
    /// file is never written over.
    pub fn forget(&mut self, id: RelationId) {
        self.workspace.state.relations.remove(&id);
    }

    /// How many live relationships are copies flagged `conflict`, kept from a version that
    /// lost; they count as open conflicts until edited or removed.
    pub fn flagged(&self) -> usize {
        let held = self.workspace.state.relations.values();
        held.filter(|relation| relation.conflict).count()
    }

    /// The live relationship `id`, if there is one.
    pub fn get(&self, id: RelationId) -> Option<&Relation> {
        self.workspace.state.relations.get(&id)
    }

    /// Keeps `version`, which lost a conflict, as the relationship `id`, flagged as a
    /// conflict copy. Answers false and writes nothing if `id` is taken.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn add_copy(
        &mut self,
        id: RelationId,
        version: Relation,
        now: Timestamp,
    ) -> Result<bool, ApiError> {
        if self.workspace.state.relations.contains_key(&id) {
            return Ok(false);
        }
        let copy = Relation {
            id,
            conflict: true,
            created: now,
            updated: now,
            ..version
        };
        self.workspace.cx(now).put_relation(copy)?;
        Ok(true)
    }

    /// Writes the marker of `id` again, after a live version came back over it.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn bury(&mut self, id: RelationId, now: Timestamp) -> Result<(), ApiError> {
        self.workspace.cx(now).remove_relation(id)
    }

    /// Replaces every relationship with a purged page by its marker: those that arrived
    /// after the purge, or that a failed write left. Copies flagged `conflict` stay: they
    /// hold an edit made while the page was purged. Answers how many.
    ///
    /// # Errors
    /// Fails if the store refuses a write; the rest wait for the next call.
    pub fn sweep(&mut self, now: Timestamp) -> Result<usize, ApiError> {
        let mut cx = self.workspace.cx(now);
        let purged: BTreeSet<PageId> = cx.state.tombstones.keys().copied().collect();
        cx.purge_relations(|page| purged.contains(&page))
    }
}
