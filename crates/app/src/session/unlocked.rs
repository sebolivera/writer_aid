//! The open vault: its decrypted workspace and its open conflict copies.

use std::collections::BTreeSet;
use std::sync::Arc;

use wa_domain::{Id, Page, PageId, PageRecord};
use wa_vault::{ObjectKind, Vault};
use wa_workspace::Workspace;

use crate::error::AppError;
use crate::files::DeviceInfo;
use crate::load::{self, Object, Read};
use crate::store::VaultStore;

/// Tag the workspace puts on every conflict copy.
const CONFLICT_TAG: &str = "conflict";

/// The open vault. Dropping it drops the vault keys: that is locking.
pub(crate) struct Unlocked {
    /// Pages, snapshots and device states; owns the vault through its store.
    pub(crate) workspace: Workspace<VaultStore>,
    /// Conflict copies not dealt with yet.
    pub(crate) conflicts: BTreeSet<PageId>,
    /// Versions in `local/conflicts/` that could not be read.
    pub(crate) unreadable: u32,
    /// Which requests to lock came before this session opened (ADR 0020).
    pub(crate) floor: super::obey::Floor,
    /// Vault files that could not be read: damaged, or from a newer app. They are never
    /// written by an edit.
    unread: BTreeSet<(&'static str, [u8; 16])>,
}

impl Unlocked {
    /// Reads the whole vault and opens the workspace as `device`.
    pub(crate) fn load(
        vault: Arc<Vault>,
        device: &DeviceInfo,
        pending: u32,
    ) -> Result<Self, AppError> {
        let load::All {
            loaded,
            lineages,
            skipped,
        } = load::load_all(&vault)?;
        if !skipped.is_empty() {
            log::warn!("{} vault files could not be read", skipped.len());
        }
        log::info!(
            "vault read: {} pages, {} snapshots, {} devices, {} relationships, {} marks",
            loaded.pages.len(),
            loaded.snapshots.len(),
            loaded.devices.len(),
            loaded.relations.len(),
            loaded.marks.len()
        );
        let conflicts = loaded
            .pages
            .iter()
            .filter(|page| is_open_conflict(page))
            .map(|page| page.id)
            .collect();
        let generation = (vault.vault_id(), vault.format() == wa_vault::Format::V3);
        let mut store = VaultStore::new(vault, pending);
        for (object, lineage) in lineages {
            store.holds(object, lineage);
        }
        let mut workspace = Workspace::open(loaded, device.id, device.name.clone(), store);
        workspace.devices().set_vault(generation.0, generation.1);
        let floor = super::obey::Floor::at_unlock(&mut workspace);
        Ok(Self {
            workspace,
            conflicts,
            unreadable: 0,
            floor,
            unread: skipped.into_iter().map(Object::key).collect(),
        })
    }

    /// The unlocked vault.
    pub(crate) fn vault(&self) -> &Vault {
        self.workspace.store().vault()
    }

    /// How many files of any kind could not be read.
    pub(crate) fn unreadable_files(&self) -> u32 {
        let files = u32::try_from(self.unread.len()).unwrap_or(u32::MAX);
        self.unreadable.saturating_add(files)
    }

    /// Reads one object again and folds it into the workspace; false if it was unreadable.
    pub(crate) fn fold(&mut self, object: Object) -> bool {
        let vault = self.workspace.store().shared();
        let read = match object.kind {
            ObjectKind::Page => load::fold_one(&vault, object, |record: PageRecord| {
                if let PageRecord::Live(page) = &record
                    && is_open_conflict(page)
                {
                    self.conflicts.insert(page.id);
                }
                self.workspace.apply_page(record);
            }),
            ObjectKind::Snapshot => load::fold_one(&vault, object, |snapshot| {
                self.workspace.apply_snapshot(snapshot);
            }),
            ObjectKind::Device => load::fold_one(&vault, object, |device| {
                self.workspace.apply_device(device);
            }),
            ObjectKind::Mark => load::fold_one(&vault, object, |mark| {
                self.workspace.marks().apply(mark);
            }),
            ObjectKind::Relation => load::fold_one(&vault, object, |record| {
                self.workspace.relations().apply(record);
            }),
            ObjectKind::Secret => Read::Absent,
        };
        match read {
            Read::Found(lineage) => {
                self.unread.remove(&object.key());
                self.workspace.store_mut().holds(object, lineage);
                true
            },
            Read::Absent => true,
            Read::Newer | Read::Unreadable => {
                self.unread.insert(object.key());
                self.workspace.store_mut().cannot_read(object);
                match object.kind {
                    ObjectKind::Snapshot => {
                        self.workspace.forget_snapshot(Id::from_bytes(object.id));
                    },
                    ObjectKind::Mark => self.workspace.marks().forget(Id::from_bytes(object.id)),
                    ObjectKind::Relation => {
                        self.workspace.relations().forget(Id::from_bytes(object.id));
                    },
                    ObjectKind::Page | ObjectKind::Device | ObjectKind::Secret => {},
                }
                false
            },
        }
    }
}

/// Whether `page` is a conflict copy nobody has dealt with yet.
pub(crate) fn is_open_conflict(page: &Page) -> bool {
    page.meta.trashed.is_none() && page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)
}
