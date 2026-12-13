//! Format 3 keyslots that sync never resurrects
//! ([ADR 0020](../../../../docs/adr/0020-passphrase-change-and-rekey.md), section 2).
//!
//! A change adds a slot and retires every slot it replaced. Two headers of one vault
//! combine as a join: slots = union − union of retired, retired = union. It is commutative,
//! associative and idempotent, so two devices changing at once both keep their new
//! passphrase, and the old ones go.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use super::{Header, MAX_HEADER_LEN};
use crate::error::VaultError;
use crate::hex::Hex;

/// The join of two format 3 headers of one vault; the caller checked [`same_vault`].
///
/// # Errors
/// [`VaultError::BadHeader`] if no slot would be left, or the result is too large.
///
/// [`same_vault`]: super::merge::same_vault
pub(crate) fn join(ours: &Header, theirs: &Header) -> Result<Header, VaultError> {
    let retired: BTreeSet<[u8; 16]> = ours
        .retired
        .iter()
        .chain(&theirs.retired)
        .map(|id| id.0)
        .collect();
    let mut joined = ours.clone();
    joined.keyslots.clear();
    for slot in ours.keyslots.iter().chain(&theirs.keyslots) {
        if !retired.contains(&slot.id()) && !joined.keyslots.contains(slot) {
            joined.keyslots.push(slot.clone());
        }
    }
    joined.retired = retired.into_iter().map(Hex).collect();
    if joined.keyslots.is_empty() || joined.to_json()?.len() > MAX_HEADER_LEN {
        return Err(VaultError::BadHeader);
    }
    Ok(joined)
}

/// Whether two headers hold the same slots and retire the same ids, in any order.
pub(crate) fn same_slots(one: &Header, other: &Header) -> bool {
    let slots = |header: &Header| -> BTreeSet<[u8; 16]> {
        header.keyslots.iter().map(super::Keyslot::id).collect()
    };
    let retired =
        |header: &Header| -> BTreeSet<[u8; 16]> { header.retired.iter().map(|id| id.0).collect() };
    slots(one) == slots(other) && retired(one) == retired(other)
}

/// `header` after a change that replaced its slots with `new`: every old slot retired.
pub(crate) fn retire_all(header: &Header, mut new: Header) -> Header {
    let mut retired: BTreeSet<[u8; 16]> = header.retired.iter().map(|id| id.0).collect();
    retired.extend(header.keyslots.iter().map(super::Keyslot::id));
    new.retired = retired.into_iter().map(Hex).collect();
    new
}

/// The join to keep and send instead of `theirs`, when installing it would undo what
/// `ours` knows.
///
/// That is an old header put back, or one changed on a device that never saw ours. `None`
/// when installing `theirs` loses nothing, or for headers that are not both format 3 of one
/// vault, which the usual checks handle.
pub fn rolled_back(ours: &[u8], theirs: &[u8]) -> Option<Vec<u8>> {
    let (ours, theirs) = (Header::parse(ours).ok()?, Header::parse(theirs).ok()?);
    let one_v3 = ours.format() == crate::Format::V3 && super::merge::same_vault(&ours, &theirs);
    if !one_v3 {
        return None;
    }
    let joined = join(&ours, &theirs).ok()?;
    (!same_slots(&joined, &theirs)).then(|| joined.to_json().ok())?
}
