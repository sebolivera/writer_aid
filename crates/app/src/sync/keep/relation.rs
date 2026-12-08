//! Keeping a relationship version that lost: as a relationship flagged `conflict`, under
//! an id every device derives the same way (ADR 0018).

use wa_domain::{RelationId, RelationRecord, Timestamp};
use wa_sync::SyncError;
use wa_sync::lineage::Lineage;
use wa_vault::ObjectKind;

use crate::error::AppError;
use crate::load::{self, Object, Read};
use crate::session::Unlocked;

/// Makes sure a copy on disk says exactly what `record` says, if it is live; a marker
/// holds nothing to keep. Answers the copy, and whether it is new.
///
/// # Errors
/// [`SyncError::Conflict`] if a copy was made but its file is gone or unreadable.
pub(super) fn keep(
    open: &mut Unlocked,
    (object, lineage): (Object, &Lineage),
    record: RelationRecord,
    now: Timestamp,
) -> Result<Option<(Object, bool)>, AppError> {
    let RelationRecord::Live(relation) = record else {
        return Ok(None);
    };
    let missing = || SyncError::Conflict("a conflict copy is missing".to_owned());
    for attempt in 0..=u32::MAX {
        let id: RelationId = object
            .copy_id(lineage, attempt)
            .ok_or(AppError::Malformed)?;
        let copy = Object {
            kind: ObjectKind::Relation,
            id: *id.as_bytes(),
        };
        match load::read::<RelationRecord>(open.vault(), copy) {
            Read::Found((RelationRecord::Live(held), _)) if held.says_same(&relation) => {
                return Ok(Some((copy, false)));
            },
            Read::Found(_) | Read::Newer => {},
            Read::Absent => {
                let version = (*relation).clone();
                if !open.workspace.relations().add_copy(id, version, now)? {
                    return Err(missing().into());
                }
                log::info!("sync kept a relationship version as a conflict copy");
                return Ok(Some((copy, true)));
            },
            Read::Unreadable => return Err(missing().into()),
        }
    }
    Err(missing().into())
}
