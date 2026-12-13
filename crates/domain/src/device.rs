//! State owned by one device: writing stats, the "what happens next?" note, last position.
//!
//! Each device writes only its own [`DeviceState`] file, so two devices never
//! edit the same file and sync never conflicts on it. That holds for lock requests and
//! their answers too ([`lock`], ADR 0020).

pub(crate) mod lock;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use self::lock::{LockAck, LockRequest};
use crate::ids::{DeviceId, PageId, VaultId};
use crate::page::Extra;
use crate::time::{DayKey, Timestamp};

/// Everything one device records about the writer's sessions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceState {
    /// The device that owns this state.
    pub device: DeviceId,
    /// Human name, such as "Phone" or "Desktop".
    pub name: String,
    /// Words written per local day on this device.
    #[serde(default)]
    pub days: BTreeMap<DayKey, u32>,
    /// The last "what happens next?" note left on this device.
    #[serde(default)]
    pub bridge: Option<BridgeNote>,
    /// Where the writer stopped on this device.
    #[serde(default)]
    pub last_open: Option<LastOpen>,
    /// The app version that last wrote this file; `None` for 0.4.1 and older.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    /// When this device last wrote this file: its last activity others can see.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<Timestamp>,
    /// This device's latest request that every other device lock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_request: Option<LockRequest>,
    /// The latest request this device answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_ack: Option<LockAck>,
    /// The vault (key generation) this device last wrote this file in: after a re-key,
    /// whether it followed (ADR 0020).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vault: Option<VaultId>,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

impl DeviceState {
    /// A device's state before it recorded anything.
    pub const fn new(device: DeviceId, name: String) -> Self {
        Self {
            device,
            name,
            days: BTreeMap::new(),
            bridge: None,
            last_open: None,
            build: None,
            seen: None,
            lock_request: None,
            lock_ack: None,
            vault: None,
            extra: Extra::new(),
        }
    }
}

/// The note answering "what happens next?" when a session ends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeNote {
    /// The writer's answer.
    pub text: String,
    /// When it was written.
    pub written: Timestamp,
    /// The page the writer was on, if any.
    #[serde(default)]
    pub page: Option<PageId>,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Where a session stopped, so the next one can resume there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastOpen {
    /// The page that was open.
    pub page: PageId,
    /// Cursor offset in the body, in UTF-8 bytes.
    pub cursor: u32,
    /// When the session stopped.
    pub at: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Writing progress for the current week, summed over all devices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeekSummary {
    /// Words written today.
    pub words_today: u32,
    /// Days this week (Monday to today) with at least one word written.
    pub days_written: u8,
    /// Words per day, Monday first.
    pub week: [u32; 7],
}

/// Sums every device's stats for the week containing `today`.
pub fn week_summary(devices: &[DeviceState], today: DayKey) -> WeekSummary {
    crate::stats::week_summary(devices, today)
}

/// The most recent bridge note across devices.
pub fn latest_bridge(devices: &[DeviceState]) -> Option<&BridgeNote> {
    devices
        .iter()
        .filter_map(|state| state.bridge.as_ref())
        .max_by_key(|note| note.written)
}
