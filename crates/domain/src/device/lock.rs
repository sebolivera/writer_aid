//! Locking other devices ([ADR 0020](../../../../docs/adr/0020-passphrase-change-and-rekey.md)).
//!
//! A device asks in its own file ([`LockRequest`]); every other device answers in its own
//! ([`LockAck`]). Requests are ordered by [`LockOrder`], so two made at once settle the
//! same way everywhere: the higher one stands and its maker stays open.

use serde::{Deserialize, Serialize};

use super::DeviceState;
use crate::ids::DeviceId;
use crate::page::Extra;
use crate::time::Timestamp;

/// A device's request that every other open device save its work and lock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockRequest {
    /// Higher than every epoch its device had seen when asking.
    pub epoch: u64,
    /// When it was made, by the asking device's clock.
    pub at: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A device's answer to the request it obeyed last.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockAck {
    /// The epoch of that request.
    pub epoch: u64,
    /// The device that made it.
    pub by: DeviceId,
    /// When this device answered.
    pub at: Timestamp,
    /// The request was made before this device's session opened, by what it had synced,
    /// so it answered without locking.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub stayed_open: bool,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Where a request stands among all others: by epoch, then by the asking device's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LockOrder {
    /// The request's epoch.
    pub epoch: u64,
    /// The device that made it.
    pub by: DeviceId,
}

/// A request a device has to obey, with when it was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockDue {
    /// Which request.
    pub order: LockOrder,
    /// When it was made, by the asking device's clock.
    pub at: Timestamp,
}

/// `device`'s own request, ordered.
pub fn request_order(device: &DeviceState) -> Option<LockOrder> {
    device.lock_request.as_ref().map(|request| LockOrder {
        epoch: request.epoch,
        by: device.device,
    })
}

/// The request `device` answered last, ordered.
pub fn ack_order(device: &DeviceState) -> Option<LockOrder> {
    device.lock_ack.as_ref().map(|ack| LockOrder {
        epoch: ack.epoch,
        by: ack.by,
    })
}

/// The highest request `device` made or answered: nothing at or below it binds it.
fn settled(device: &DeviceState) -> Option<LockOrder> {
    request_order(device).max(ack_order(device))
}

/// How far a device's epochs may run above every other device's: a damaged or forged
/// file with a huge epoch is ignored instead of outranking every later request.
pub const MAX_EPOCH_JUMP: u64 = 1_000;

/// Whether `device`'s request and answer have believable epochs: at most
/// [`MAX_EPOCH_JUMP`] above the highest of every other device's.
fn believable(all: &[&DeviceState], device: &DeviceState) -> bool {
    let others = all
        .iter()
        .filter(|other| other.device != device.device)
        .flat_map(|other| [request_order(other), ack_order(other)])
        .flatten()
        .map(|order| order.epoch)
        .max()
        .unwrap_or(0);
    let ceiling = others.saturating_add(MAX_EPOCH_JUMP);
    [request_order(device), ack_order(device)]
        .into_iter()
        .flatten()
        .all(|order| order.epoch <= ceiling)
}

/// The request `me` has not answered and must obey: the highest believable one above
/// everything it asked or answered. A device never obeys its own request.
pub fn lock_due<'a>(
    devices: impl IntoIterator<Item = &'a DeviceState>,
    me: DeviceId,
) -> Option<LockDue> {
    let all: Vec<&DeviceState> = devices.into_iter().collect();
    let settled = all
        .iter()
        .find(|device| device.device == me)
        .and_then(|device| settled(device));
    all.iter()
        .filter(|device| device.device != me && believable(&all, device))
        .filter_map(|device| {
            let request = device.lock_request.as_ref()?;
            let order = request_order(device)?;
            Some(LockDue {
                order,
                at: request.at,
            })
        })
        .filter(|due| settled.is_none_or(|settled| due.order > settled))
        .max_by_key(|due| due.order)
}

/// The epoch of a new request: above every believable request and answer seen.
pub fn next_lock_epoch<'a>(devices: impl IntoIterator<Item = &'a DeviceState>) -> u64 {
    let all: Vec<&DeviceState> = devices.into_iter().collect();
    let highest = all
        .iter()
        .filter(|device| believable(&all, device))
        .flat_map(|device| [request_order(device), ack_order(device)])
        .flatten()
        .map(|order| order.epoch)
        .max();
    highest.map_or(1, |epoch| epoch.saturating_add(1))
}

/// Whether `other` answered `mine`, the asking device's state: `None` without a request.
/// Answering a higher request counts too, since obeying it also locked `other`.
pub fn answered(mine: &DeviceState, other: &DeviceState) -> Option<bool> {
    let asked = request_order(mine)?;
    Some(ack_order(other).is_some_and(|ack| ack >= asked))
}

#[cfg(test)]
mod tests;
