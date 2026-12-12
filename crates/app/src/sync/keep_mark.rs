//! Keeping a version of a reading mark that lost: as another mark, the same on every device.
//!
//! Like page copies (`keep.rs`), the copy's id comes from the version, and a copy counts
//! only while it still holds exactly that version, checked on disk.

use wa_domain::{Mark, MarkId, MarkRecord};
use wa_sync::SyncError;
use wa_sync::lineage::Lineage;
use wa_vault::ObjectKind;
use wa_workspace::is_mark_copy_of;

use crate::error::AppError;
use crate::load::{self, Object, Read};
use crate::session::Unlocked;

/// Makes sure a mark on disk holds exactly `mark`, a version of `object`. Answers the
/// copy, and whether it is new.
///
/// # Errors
/// [`SyncError::Conflict`] if a copy was made but its file is gone or unreadable.
pub(super) fn keep(
    open: &mut Unlocked,
    (object, lineage): (Object, &Lineage),
    mark: &Mark,
) -> Result<(Object, bool), AppError> {
    let missing = || SyncError::Conflict("a copy of a mark is missing".to_owned());
    for attempt in 0..=u32::MAX {
        let id: MarkId = object
            .copy_id(lineage, attempt)
            .ok_or(AppError::Malformed)?;
        let copy = Object {
            kind: ObjectKind::Mark,
            id: *id.as_bytes(),
        };
        match load::read::<MarkRecord>(open.vault(), copy) {
            Read::Found((MarkRecord::Live(held), _)) if is_mark_copy_of(&held, mark) => {
                return Ok((copy, false));
            },
            Read::Found(_) | Read::Newer => {},
            Read::Absent => {
                let made = open
                    .workspace
                    .marks()
                    .add_copy(MarkId::from_bytes(copy.id), mark.clone())?;
                if !made {
                    return Err(missing().into());
                }
                log::info!("sync kept a version of a mark as another mark");
                return Ok((copy, true));
            },
            Read::Unreadable => return Err(missing().into()),
        }
    }
    Err(missing().into())
}
