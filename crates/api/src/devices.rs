//! The devices that share this vault, and asking them to lock (ADR 0020).

use serde::{Deserialize, Serialize};
use wa_domain::{DeviceId, Timestamp};

use crate::Call;

/// Asks for every device that wrote to this vault.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListDevices;

impl Call for ListDevices {
    const NAME: &'static str = "devices.list";
    type Reply = DeviceList;
}

/// Asks every other device to save its work and lock at its next sync.
///
/// Cooperative: a device that is offline or runs 0.4.1 or older never hears it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockOthers;

impl Call for LockOthers {
    const NAME: &'static str = "devices.lock_others";
    type Reply = DeviceList;
}

/// The devices, this one first, then by name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceList {
    /// Every device with a state file.
    pub devices: Vec<DeviceRow>,
    /// When this device last asked the others to lock, if ever.
    pub asked: Option<Timestamp>,
    /// After a re-key, while a device has not followed: files changed in the old folder
    /// since, waiting for their device to update and follow.
    #[serde(default)]
    pub old_waiting: Option<u32>,
}

/// One device as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceRow {
    /// Its id.
    pub id: DeviceId,
    /// Its name, as it calls itself.
    pub name: String,
    /// True for the device showing the list.
    pub this_device: bool,
    /// The app version that last wrote its file; `None` for 0.4.1 and older.
    pub build: Option<String>,
    /// When it last wrote its file.
    pub seen: Option<Timestamp>,
    /// How it answered this device's last request to lock.
    pub answer: LockAnswer,
    /// After a re-key: whether it writes in the new vault yet. `None` if never re-keyed.
    #[serde(default)]
    pub followed: Option<bool>,
}

/// How a device answered the last request to lock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LockAnswer {
    /// Nothing was asked (or it is this device).
    NotAsked,
    /// Asked, no answer synced yet: offline, older, or not synced since.
    Waiting,
    /// It saved its work and locked.
    Locked,
    /// It answered without locking: the request came before its session opened.
    StillOpen,
}
