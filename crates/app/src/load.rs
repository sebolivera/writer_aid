//! Reading the vault into memory: everything at unlock, one object after a sync download.
//!
//! A file that cannot be decrypted or parsed is skipped and counted, never fatal, never deleted.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use wa_domain::{DeviceState, Id, MarkRecord, PageRecord, RelationRecord, SnapshotRecord};
use wa_sync::content_hash;
use wa_sync::lineage::{KEY, Lineage};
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

    /// The folder and id, as a map key.
    pub(crate) fn key(self) -> (&'static str, [u8; 16]) {
        (self.kind.folder().unwrap_or("secrets"), self.id)
    }

    /// The folder and file name inside the vault folder.
    pub(crate) fn parts(self) -> (&'static str, String) {
        let folder = self.kind.folder().unwrap_or("secrets");
        (folder, format!("{}.wa", Id::<()>::from_bytes(self.id)))
    }

    /// The id of copy number `attempt` of a version of this object, the same on every
    /// device. A later number is used once the copies before it no longer hold it.
    pub(crate) fn copy_id<K>(self, version: &Lineage, attempt: u32) -> Option<Id<K>> {
        let (folder, name) = self.parts();
        let mut named = format!("copy {folder}/{name} {}", version.content());
        if attempt > 0 {
            named = format!("{named} {attempt}");
        }
        let hash = content_hash(named.as_bytes());
        let mut bytes = [0; 16];
        for (byte, pair) in bytes.iter_mut().zip(hash.as_bytes().chunks(2)) {
            let hex = core::str::from_utf8(pair).ok()?;
            *byte = u8::from_str_radix(hex, 16).ok()?;
        }
        Some(Id::from_bytes(bytes))
    }
}

/// What reading one object found.
pub(crate) enum Read<T> {
    /// The decrypted, parsed record.
    Found(T),
    /// No such file.
    Absent,
    /// Authentic, but this version cannot write all of it back, so it must not change it.
    Newer,
    /// Damaged, or from another vault.
    Unreadable,
}

/// Decrypts and parses one object, with the lineage of exactly that version.
pub(crate) fn read<T: DeserializeOwned + Serialize>(
    vault: &Vault,
    object: Object,
) -> Read<(T, Lineage)> {
    match vault.read(object.kind, &Id::<()>::from_bytes(object.id)) {
        Ok(Some(bytes)) => parse(&bytes).map_or(Read::Newer, Read::Found),
        Ok(None) => Read::Absent,
        Err(_err) => Read::Unreadable,
    }
}

/// A decrypted record and its lineage; `None` unless this version understands it and would
/// write back everything it says (ADR 0014).
pub(crate) fn parse<T: DeserializeOwned + Serialize>(plain: &[u8]) -> Option<(T, Lineage)> {
    let mut json: Value = serde_json::from_slice(plain).ok()?;
    let lineage = Lineage::of(&json);
    json.as_object_mut()?.remove(KEY);
    let record = T::deserialize(&json).ok()?;
    let back = serde_json::to_value(&record).ok()?;
    holds_all(&back, &json).then_some((record, lineage))
}

/// Whether `whole` has every value of `part`, at every level; it may have more keys.
fn holds_all(whole: &Value, part: &Value) -> bool {
    match (whole, part) {
        (Value::Object(whole), Value::Object(part)) => part
            .iter()
            .all(|(key, value)| whole.get(key).is_some_and(|held| holds_all(held, value))),
        (Value::Array(whole), Value::Array(part)) => {
            whole.len() == part.len()
                && whole
                    .iter()
                    .zip(part)
                    .all(|(held, value)| holds_all(held, value))
        },
        (whole, part) => whole == part,
    }
}

/// Everything the vault holds, the lineage of each version, and how many files could not
/// be read.
pub(crate) struct All {
    /// The records.
    pub(crate) loaded: Loaded,
    /// The lineage of each record's version.
    pub(crate) lineages: Vec<(Object, Lineage)>,
    /// Files that could not be read. They stay as they are.
    pub(crate) skipped: Vec<Object>,
}

/// Reads everything the vault holds.
pub(crate) fn load_all(vault: &Vault) -> Result<All, AppError> {
    let mut loaded = Loaded::default();
    let mut read = Progress::default();
    each(
        vault,
        ObjectKind::Page,
        &mut read,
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
        &mut read,
        |record: SnapshotRecord, id| {
            let fits = record.id().as_bytes() == id;
            if let (true, SnapshotRecord::Live(snapshot)) = (fits, record) {
                loaded.snapshots.push(*snapshot);
            }
            fits
        },
    )?;
    load_owned(vault, &mut loaded, &mut read)?;
    Ok(All {
        loaded,
        lineages: read.lineages,
        skipped: read.skipped,
    })
}

/// Reads the device states, the relationships (markers left out, ADR 0018) and the marks.
fn load_owned(vault: &Vault, loaded: &mut Loaded, read: &mut Progress) -> Result<(), AppError> {
    each(vault, ObjectKind::Device, read, |it: DeviceState, id| {
        let fits = it.device.as_bytes() == id;
        if fits {
            loaded.devices.push(it);
        }
        fits
    })?;
    each(
        vault,
        ObjectKind::Relation,
        read,
        |it: RelationRecord, id| {
            let fits = it.id().as_bytes() == id;
            if let (true, RelationRecord::Live(relation)) = (fits, it) {
                loaded.relations.push(*relation);
            }
            fits
        },
    )?;
    each(vault, ObjectKind::Mark, read, |it: MarkRecord, id| {
        let fits = it.id().as_bytes() == id;
        if fits {
            loaded.marks.push(it);
        }
        fits
    })
}

/// What [`each`] collects beside the records.
#[derive(Default)]
struct Progress {
    lineages: Vec<(Object, Lineage)>,
    skipped: Vec<Object>,
}

/// Reads every object of `kind`; `keep` takes a record and says whether it fits its file.
fn each<T: DeserializeOwned + Serialize>(
    vault: &Vault,
    kind: ObjectKind,
    read_so_far: &mut Progress,
    mut keep: impl FnMut(T, &[u8; 16]) -> bool,
) -> Result<(), AppError> {
    for id in vault.list(kind)? {
        let object = Object { kind, id };
        let fine = match read::<T>(vault, object) {
            Read::Found((record, lineage)) => {
                let fits = keep(record, &id);
                if fits {
                    read_so_far.lineages.push((object, lineage));
                }
                fits
            },
            Read::Absent => true,
            Read::Newer | Read::Unreadable => false,
        };
        if !fine {
            read_so_far.skipped.push(object);
        }
    }
    Ok(())
}

/// Reads one object of `vault` and hands it to `apply`; answers its lineage, or why not.
pub(crate) fn fold_one<T: DeserializeOwned + Serialize>(
    vault: &Vault,
    object: Object,
    apply: impl FnOnce(T),
) -> Read<Lineage> {
    match read::<T>(vault, object) {
        Read::Found((record, lineage)) => {
            apply(record);
            Read::Found(lineage)
        },
        Read::Absent => Read::Absent,
        Read::Newer => Read::Newer,
        Read::Unreadable => Read::Unreadable,
    }
}
