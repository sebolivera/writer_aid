//! Format 3 keyslots that sync never resurrects
//! ([ADR 0020](../../../../docs/adr/0020-passphrase-change-and-rekey.md), section 2).
//!
//! A change adds a slot and retires every slot it replaced with a tombstone: the slot id
//! and a tag only the vault key can make. Two headers of one vault combine as a join:
//! slots = union − slots retired by a valid tombstone, tombstones = union of the valid
//! ones. It is commutative, associative and idempotent, so two devices changing at once
//! both keep their new passphrase, and the old ones go. A tombstone whose tag does not
//! check, written by someone who can only write to the remote, retires nothing.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::merge::{HeaderMerge, same_vault};
use super::{Header, MAX_HEADER_LEN};
use crate::error::VaultError;
use crate::hex::Hex;
use crate::keys::MasterKey;
use crate::vault::rekey::master_of;
use crate::{Format, Vault};

/// A removed keyslot: its id, and the tag that proves a holder of the key removed it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Tombstone {
    id: Hex<16>,
    tag: Hex<16>,
}

impl Tombstone {
    fn of(master: &MasterKey, header: &Header, id: [u8; 16]) -> Result<Self, VaultError> {
        let tag = master.retire_tag(&header.vault_id, header.profile, &id)?;
        Ok(Self {
            id: Hex(id),
            tag: Hex(tag),
        })
    }

    fn checks(&self, master: &MasterKey, header: &Header) -> bool {
        master
            .retire_tag(&header.vault_id, header.profile, &self.id.0)
            .is_ok_and(|tag| tag.iter().zip(self.tag.0).fold(0, |d, (a, b)| d | (a ^ b)) == 0)
    }
}

/// The join of two format 3 headers of one vault, keeping only the tombstones `master`
/// made; the caller checked [`same_vault`].
///
/// # Errors
/// [`VaultError::BadHeader`] if no slot would be left, or the result is too large.
pub(crate) fn join(
    ours: &Header,
    theirs: &Header,
    master: &MasterKey,
) -> Result<Header, VaultError> {
    let tombstones: BTreeMap<[u8; 16], Tombstone> = ours
        .retired
        .iter()
        .chain(&theirs.retired)
        .filter(|tombstone| tombstone.checks(master, ours))
        .map(|tombstone| (tombstone.id.0, tombstone.clone()))
        .collect();
    let mut joined = ours.clone();
    joined.keyslots.clear();
    for slot in ours.keyslots.iter().chain(&theirs.keyslots) {
        if !tombstones.contains_key(&slot.id()) && !joined.keyslots.contains(slot) {
            joined.keyslots.push(slot.clone());
        }
    }
    joined.retired = tombstones.into_values().collect();
    if joined.keyslots.is_empty() || joined.to_json()?.len() > MAX_HEADER_LEN {
        return Err(VaultError::BadHeader);
    }
    Ok(joined)
}

/// Whether two headers hold the same slots and the same tombstones, in any order.
pub(crate) fn same_slots(one: &Header, other: &Header) -> bool {
    let slots = |header: &Header| -> BTreeSet<[u8; 16]> {
        header.keyslots.iter().map(super::Keyslot::id).collect()
    };
    let retired =
        |header: &Header| -> BTreeSet<Tombstone> { header.retired.iter().cloned().collect() };
    slots(one) == slots(other) && retired(one) == retired(other)
}

/// `header` after a change that replaced its slots with `new`: every old slot retired.
///
/// # Errors
/// [`VaultError::Kdf`] if a tag cannot be made.
pub(crate) fn retire_all(
    header: &Header,
    mut new: Header,
    master: &MasterKey,
) -> Result<Header, VaultError> {
    let mut retired: BTreeMap<[u8; 16], Tombstone> = BTreeMap::new();
    for tombstone in header.retired.iter().filter(|t| t.checks(master, header)) {
        retired.insert(tombstone.id.0, tombstone.clone());
    }
    for slot in &header.keyslots {
        retired.insert(slot.id(), Tombstone::of(master, header, slot.id())?);
    }
    new.retired = retired.into_values().collect();
    Ok(new)
}

/// Both headers, parsed, if they are format 3 headers of `vault`.
fn of_vault(vault: &Vault, ours: &[u8], theirs: &[u8]) -> Option<(Header, Header)> {
    let (ours, theirs) = (Header::parse(ours).ok()?, Header::parse(theirs).ok()?);
    let mine = ours.format() == Format::V3
        && same_vault(&ours, &theirs)
        && ours.vault_id == vault.vault_id()
        && ours.accepts(master_of(vault)).unwrap_or(false);
    mine.then_some((ours, theirs))
}

/// The join to keep and send instead of `theirs`, when installing it would undo what
/// `ours` knows or carries a tombstone the vault key did not make.
///
/// That is an old header put back, one changed on a device that never saw ours, or one
/// forged by someone who can write to the remote. `None` when installing `theirs` loses
/// nothing, or for headers that are not both format 3 of `vault`, which the usual checks
/// handle.
pub fn rolled_back(vault: &Vault, ours: &[u8], theirs: &[u8]) -> Option<Vec<u8>> {
    let (ours, theirs) = of_vault(vault, ours, theirs)?;
    let joined = join(&ours, &theirs, master_of(vault)).ok()?;
    (!same_slots(&joined, &theirs)).then(|| joined.to_json().ok())?
}

/// Combines two format 3 headers of `vault` that both changed: the join.
///
/// # Errors
/// [`VaultError::BadHeader`] unless both are format 3 headers of `vault`, or if the join
/// would be empty or too large.
pub fn merge_header(vault: &Vault, ours: &[u8], theirs: &[u8]) -> Result<HeaderMerge, VaultError> {
    let (ours, theirs) = of_vault(vault, ours, theirs).ok_or(VaultError::BadHeader)?;
    let joined = join(&ours, &theirs, master_of(vault))?;
    Ok(if same_slots(&joined, &ours) {
        HeaderMerge::Ours
    } else if same_slots(&joined, &theirs) {
        HeaderMerge::Theirs
    } else {
        HeaderMerge::Both(joined.to_json()?)
    })
}

/// Without the key: `ours` with every slot and tombstone of `theirs` added, none removed.
///
/// A passphrase set elsewhere then opens this copy too, until a round with the key joins
/// them. `None` when it adds nothing, or for headers not both format 3 of one vault.
pub fn widened(ours: &[u8], theirs: &[u8]) -> Option<Vec<u8>> {
    let (ours, theirs) = (Header::parse(ours).ok()?, Header::parse(theirs).ok()?);
    if ours.format() != Format::V3 || !same_vault(&ours, &theirs) {
        return None;
    }
    let mut wide = ours.clone();
    for slot in &theirs.keyslots {
        if !wide.keyslots.contains(slot) {
            wide.keyslots.push(slot.clone());
        }
    }
    for tombstone in &theirs.retired {
        if !wide.retired.contains(tombstone) {
            wide.retired.push(tombstone.clone());
        }
    }
    let json = wide
        .to_json()
        .ok()
        .filter(|json| json.len() <= MAX_HEADER_LEN)?;
    (wide != ours).then_some(json)
}
