//! `devices.list`, `devices.lock_others`, and answering another device's request to lock
//! ([ADR 0020](../../../docs/adr/0020-passphrase-change-and-rekey.md)).
//!
//! Every write here goes to this device's own state file: one writer per file.

use core::fmt;

use wa_api::{ApiError, DeviceList, DeviceRow, LockAnswer};
use wa_domain::{
    DeviceState, Extra, LockAck, LockDue, LockOrder, LockRequest, VaultId, answered, lock_due,
    next_lock_epoch,
};

use crate::ctx::Ctx;
use crate::state::State;
use crate::store::Store;
use crate::workspace::Workspace;

/// Every device, this one first, then by name.
pub(crate) fn list(state: &State) -> DeviceList {
    let mine = state.my_device();
    let mut devices: Vec<DeviceRow> = state
        .devices
        .values()
        .filter(|device| device.device != state.me)
        .map(|device| row(&mine, device, state.vault))
        .collect();
    devices.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    let mut me = row(&mine, &mine, state.vault);
    me.this_device = true;
    me.answer = LockAnswer::NotAsked;
    me.followed = me.followed.map(|_followed| true);
    devices.insert(0, me);
    let rekeyed = state.vault.is_some_and(|(_vault, rekeyed)| rekeyed);
    let behind = devices.iter().any(|row| row.followed == Some(false));
    DeviceList {
        devices,
        asked: mine.lock_request.as_ref().map(|request| request.at),
        old_waiting: state.old_waiting.filter(|_n| rekeyed && behind),
    }
}

/// Asks every other device to lock, above every request and answer seen.
pub(crate) fn lock_others(cx: &mut Ctx<'_>) -> Result<DeviceList, ApiError> {
    let epoch = next_lock_epoch(cx.state.devices.values());
    let at = cx.now;
    cx.update_device(|device| {
        device.lock_request = Some(LockRequest {
            epoch,
            at,
            extra: Extra::new(),
        });
    })?;
    Ok(list(cx.state))
}

fn row(mine: &DeviceState, device: &DeviceState, vault: Option<(VaultId, bool)>) -> DeviceRow {
    let answer = match answered(mine, device) {
        None => LockAnswer::NotAsked,
        Some(false) => LockAnswer::Waiting,
        Some(true) if device.lock_ack.as_ref().is_some_and(|ack| ack.stayed_open) => {
            LockAnswer::StillOpen
        },
        Some(true) => LockAnswer::Locked,
    };
    DeviceRow {
        id: device.device,
        name: device.name.clone(),
        this_device: false,
        build: device.build.clone(),
        seen: device.seen,
        answer,
        followed: vault
            .filter(|(_vault, rekeyed)| *rekeyed)
            .map(|(vault, _rekeyed)| device.vault == Some(vault)),
    }
}

/// How long another device may go without news of this one before its file is rewritten.
const SEEN_EVERY_MS: i64 = 3_600_000;

/// This device's state as other devices see it; from [`Workspace::devices`].
pub struct Devices<'a, S> {
    pub(crate) workspace: &'a mut Workspace<S>,
}

impl<S> fmt::Debug for Devices<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.workspace.state.devices.len();
        f.debug_struct("Devices").field("count", &count).finish()
    }
}

impl<S: Store> Devices<'_, S> {
    /// The demo's `?asked`: this device asked the others to lock, and the phone answered.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    #[cfg(feature = "demo")]
    pub fn demo_asked(&mut self, now: wa_domain::Timestamp) -> Result<(), ApiError> {
        lock_others(&mut self.workspace.cx(now))?;
        let asked = wa_domain::request_order(&self.workspace.state.my_device());
        let phone = self
            .workspace
            .state
            .devices
            .values_mut()
            .find(|d| d.name == "Phone");
        if let (Some(order), Some(phone)) = (asked, phone) {
            phone.lock_ack = Some(LockAck {
                epoch: order.epoch,
                by: order.by,
                at: now,
                stayed_open: false,
                extra: Extra::new(),
            });
        }
        Ok(())
    }

    /// For the demo: the vault was re-keyed here, the phone followed, the old tablet did not
    /// and left two late writes in the old folder.
    #[cfg(feature = "demo")]
    pub fn demo_rekeyed(&mut self) {
        let vault = VaultId::from_bytes([7; 16]);
        self.set_vault(vault, true);
        self.set_old_waiting(Some(2));
        let state = &mut self.workspace.state;
        for device in state.devices.values_mut() {
            if device.name == "Phone" || device.device == state.me {
                device.vault = Some(vault);
            }
        }
    }

    /// Before a sync round: rewrites this device's file if it does not name this build yet,
    /// or was written more than an hour ago, so the others see it current. A device that
    /// never wrote its file (it only read) is left alone: it appears once it writes. True
    /// if it wrote.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn note_seen(&mut self, now: wa_domain::Timestamp) -> Result<bool, ApiError> {
        let Some(mine) = self.workspace.state.devices.get(&self.workspace.state.me) else {
            return Ok(false);
        };
        let vault = self.workspace.state.vault.map(|(vault, _rekeyed)| vault);
        let fresh = mine.build.as_deref() == Some(env!("CARGO_PKG_VERSION"))
            && (vault.is_none() || mine.vault == vault)
            && mine.seen.is_some_and(|seen| {
                (0..SEEN_EVERY_MS).contains(&now.millis().saturating_sub(seen.millis()))
            });
        if fresh {
            return Ok(false);
        }
        self.workspace.cx(now).update_device(|_device| {})?;
        Ok(true)
    }

    /// The device list, as `devices.list` answers it.
    pub fn list(&self) -> DeviceList {
        list(&self.workspace.state)
    }

    /// Names the open vault, and whether a re-key made it, so this device's file says
    /// which key generation it writes in, and the list tells who followed (ADR 0020).
    pub const fn set_vault(&mut self, vault: VaultId, rekeyed: bool) {
        self.workspace.state.vault = Some((vault, rekeyed));
    }

    /// How many files changed in the old folder since the re-key, as the app counted.
    pub const fn set_old_waiting(&mut self, count: Option<u32>) {
        self.workspace.state.old_waiting = count;
    }

    /// The request to lock this device has not answered yet, and the asking device's name.
    pub fn lock_due(&self) -> Option<(LockDue, String)> {
        let due = lock_due(
            self.workspace.state.devices.values(),
            self.workspace.state.me,
        )?;
        let name = self
            .workspace
            .state
            .devices
            .get(&due.order.by)
            .map_or_else(String::new, |device| device.name.clone());
        Some((due, name))
    }

    /// Answers the request `order` in this device's own file: it locked, or `stayed_open`.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn answer_lock(
        &mut self,
        order: LockOrder,
        stayed_open: bool,
        now: wa_domain::Timestamp,
    ) -> Result<(), ApiError> {
        self.workspace.cx(now).update_device(|device| {
            device.lock_ack = Some(LockAck {
                epoch: order.epoch,
                by: order.by,
                at: now,
                stayed_open,
                extra: Extra::new(),
            });
        })
    }
}
