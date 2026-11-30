//! The workspace's store: every change is encrypted into the vault folder at once.

use std::sync::Arc;

use serde::Serialize;
use wa_domain::{DeviceState, Id, Page, PageRecord, Snapshot, Tombstone};
use wa_vault::{ObjectKind, Vault};
use wa_workspace::{Store, StoreError};
use zeroize::Zeroizing;

/// A [`Store`] writing each record as one encrypted, atomically replaced file.
///
/// It owns the unlocked vault: dropping the workspace drops the keys. It also counts the
/// writes not synced yet, for the status chip.
pub(crate) struct VaultStore {
    vault: Arc<Vault>,
    pending: u32,
}

impl VaultStore {
    /// A store over `vault`, starting with `pending` unsynced writes.
    pub(crate) const fn new(vault: Arc<Vault>, pending: u32) -> Self {
        Self { vault, pending }
    }

    /// The unlocked vault.
    pub(crate) fn vault(&self) -> &Vault {
        &self.vault
    }

    /// Another handle on the vault, for rebuilding the workspace around it.
    pub(crate) fn shared(&self) -> Arc<Vault> {
        Arc::clone(&self.vault)
    }

    /// Writes not uploaded yet.
    pub(crate) const fn pending(&self) -> u32 {
        self.pending
    }

    /// Forgets `count` writes that a sync round uploaded.
    pub(crate) const fn synced(&mut self, count: u32) {
        self.pending = self.pending.saturating_sub(count);
    }

    fn put<K, T: Serialize>(
        &mut self,
        kind: ObjectKind,
        id: &Id<K>,
        record: &T,
    ) -> Result<(), StoreError> {
        let json = Zeroizing::new(
            serde_json::to_vec(record)
                .map_err(|_err| StoreError::Write("the record could not be encoded".to_owned()))?,
        );
        self.vault
            .write(kind, id, json.as_slice())
            .map_err(|err| StoreError::Write(err.to_string()))?;
        self.pending = self.pending.saturating_add(1);
        Ok(())
    }
}

impl Store for VaultStore {
    fn put_page(&mut self, page: &Page) -> Result<(), StoreError> {
        let record = PageRecord::Live(Box::new(page.clone()));
        self.put(ObjectKind::Page, &page.id, &record)
    }

    fn put_tombstone(&mut self, tombstone: &Tombstone) -> Result<(), StoreError> {
        self.put(
            ObjectKind::Page,
            &tombstone.id,
            &PageRecord::Gone(Box::new(*tombstone)),
        )
    }

    fn put_snapshot(&mut self, snapshot: &Snapshot) -> Result<(), StoreError> {
        self.put(ObjectKind::Snapshot, &snapshot.id, snapshot)
    }

    fn put_device(&mut self, device: &DeviceState) -> Result<(), StoreError> {
        self.put(ObjectKind::Device, &device.device, device)
    }
}
