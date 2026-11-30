//! Reading the vault into memory: everything at unlock, one object after a sync download.
//!
//! A file that cannot be decrypted or parsed is skipped and counted, never fatal, never deleted.

use serde::de::DeserializeOwned;
use wa_domain::{DeviceState, Id, PageRecord, Snapshot};
use wa_vault::{ObjectKind, Vault};
use wa_workspace::Loaded;

use crate::error::AppError;

/// One object file, named by a vault path such as `pages/<id>.wa`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Object {
    /// Which folder it lives in.
    pub(crate) kind: ObjectKind,
    /// Its raw id, also its file name.
    pub(crate) id: [u8; 16],
}

impl Object {
    /// The object a vault path names, if it names one.
    pub(crate) fn parse(path: &str) -> Option<Self> {
        let (folder, file) = path.split_once('/')?;
        let kind = ObjectKind::SYNCED
            .into_iter()
            .find(|kind| kind.folder() == Some(folder))?;
        let id = Id::<()>::parse(file.strip_suffix(".wa")?).ok()?;
        Some(Self {
            kind,
            id: *id.as_bytes(),
        })
    }

    /// The folder and file name inside the vault folder.
    pub(crate) fn parts(self) -> (&'static str, String) {
        let folder = self.kind.folder().unwrap_or("secrets");
        (folder, format!("{}.wa", Id::<()>::from_bytes(self.id)))
    }
}

/// What reading one object found.
pub(crate) enum Read<T> {
    /// The decrypted, parsed record.
    Found(T),
    /// No such file.
    Absent,
    /// Damaged, from another vault, or not a record of this kind.
    Unreadable,
}

/// Decrypts and parses one object.
pub(crate) fn read<T: DeserializeOwned>(vault: &Vault, object: Object) -> Read<T> {
    match vault.read(object.kind, &Id::<()>::from_bytes(object.id)) {
        Ok(Some(bytes)) => serde_json::from_slice(&bytes).map_or(Read::Unreadable, Read::Found),
        Ok(None) => Read::Absent,
        Err(_err) => Read::Unreadable,
    }
}

/// Everything the vault holds, and how many files could not be read.
pub(crate) fn load_all(vault: &Vault) -> Result<(Loaded, u32), AppError> {
    let mut loaded = Loaded::default();
    let mut skipped = 0;
    each(
        vault,
        ObjectKind::Page,
        &mut skipped,
        |record: PageRecord, id| match record {
            PageRecord::Live(page) if page.id.as_bytes() == id => {
                loaded.pages.push(*page);
                true
            },
            PageRecord::Gone(gone) if gone.id.as_bytes() == id => {
                loaded.tombstones.push(*gone);
                true
            },
            PageRecord::Live(_) | PageRecord::Gone(_) => false,
        },
    )?;
    each(
        vault,
        ObjectKind::Snapshot,
        &mut skipped,
        |snapshot: Snapshot, id| {
            let fits = snapshot.id.as_bytes() == id;
            if fits {
                loaded.snapshots.push(snapshot);
            }
            fits
        },
    )?;
    each(
        vault,
        ObjectKind::Device,
        &mut skipped,
        |device: DeviceState, id| {
            let fits = device.device.as_bytes() == id;
            if fits {
                loaded.devices.push(device);
            }
            fits
        },
    )?;
    Ok((loaded, skipped))
}

/// Reads every object of `kind`; `keep` takes a record and says whether it fits its file.
fn each<T: DeserializeOwned>(
    vault: &Vault,
    kind: ObjectKind,
    skipped: &mut u32,
    mut keep: impl FnMut(T, &[u8; 16]) -> bool,
) -> Result<(), AppError> {
    for id in vault.list(kind)? {
        let fine = match read::<T>(vault, Object { kind, id }) {
            Read::Found(record) => keep(record, &id),
            Read::Absent => true,
            Read::Unreadable => false,
        };
        if !fine {
            *skipped = skipped.saturating_add(1);
        }
    }
    Ok(())
}

/// Reads one object of `vault` and hands it to `apply`; false if it was unreadable.
pub(crate) fn fold_one<T: DeserializeOwned>(
    vault: &Vault,
    object: Object,
    apply: impl FnOnce(T),
) -> bool {
    match read::<T>(vault, object) {
        Read::Found(record) => {
            apply(record);
            true
        },
        Read::Absent => true,
        Read::Unreadable => false,
    }
}
