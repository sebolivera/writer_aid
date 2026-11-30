//! The open vault: its decrypted workspace and what lives only until the next lock.

use std::collections::BTreeSet;
use std::sync::Arc;

use wa_domain::{Page, PageId, PageRecord};
use wa_sync::Remote;
use wa_vault::{ObjectKind, Vault};
use wa_workspace::Workspace;

use crate::error::AppError;
use crate::files::DeviceInfo;
use crate::load::{self, Object};
use crate::store::VaultStore;

/// Tag the workspace puts on every conflict copy.
const CONFLICT_TAG: &str = "conflict";

/// The open vault. Dropping it drops the vault keys: that is locking.
pub(crate) struct Unlocked {
    /// Pages, snapshots and device states; owns the vault through its store.
    pub(crate) workspace: Workspace<VaultStore>,
    /// Conflict copies not dealt with yet.
    pub(crate) conflicts: BTreeSet<PageId>,
    /// The remote, kept between rounds so it keeps its access token.
    pub(crate) live: Option<Box<dyn Remote + Send>>,
}

impl Unlocked {
    /// Reads the whole vault and opens the workspace as `device`.
    pub(crate) fn load(
        vault: Arc<Vault>,
        device: &DeviceInfo,
        pending: u32,
    ) -> Result<Self, AppError> {
        let (loaded, skipped) = load::load_all(&vault)?;
        if skipped > 0 {
            log::warn!("{skipped} vault files could not be read and were skipped");
        }
        log::info!(
            "vault read: {} pages, {} snapshots, {} devices",
            loaded.pages.len(),
            loaded.snapshots.len(),
            loaded.devices.len()
        );
        let conflicts = loaded
            .pages
            .iter()
            .filter(|page| is_open_conflict(page))
            .map(|page| page.id)
            .collect();
        let store = VaultStore::new(vault, pending);
        let workspace = Workspace::open(loaded, device.id, device.name.clone(), store);
        Ok(Self {
            workspace,
            conflicts,
            live: None,
        })
    }

    /// The unlocked vault.
    pub(crate) fn vault(&self) -> &Vault {
        self.workspace.store().vault()
    }

    /// Rebuilds the workspace from disk, for example after sync deleted files.
    pub(crate) fn reload(&mut self, device: &DeviceInfo) -> Result<(), AppError> {
        self.replace_vault(self.workspace.store().shared(), device)
    }

    /// Rebuilds the workspace around `vault` (this vault, or it with a re-read header).
    pub(crate) fn replace_vault(
        &mut self,
        vault: Arc<Vault>,
        device: &DeviceInfo,
    ) -> Result<(), AppError> {
        let fresh = Self::load(vault, device, self.workspace.store().pending())?;
        self.workspace = fresh.workspace;
        self.conflicts = fresh.conflicts;
        Ok(())
    }

    /// Reads one object again and folds it into the workspace; false if it was unreadable.
    pub(crate) fn fold(&mut self, object: Object) -> bool {
        let vault = self.workspace.store().shared();
        match object.kind {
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
            ObjectKind::Secret => true,
        }
    }
}

/// Whether `page` is a conflict copy nobody has dealt with yet.
pub(crate) fn is_open_conflict(page: &Page) -> bool {
    page.meta.trashed.is_none() && page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)
}
