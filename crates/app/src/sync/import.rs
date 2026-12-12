//! Versions set aside in `local/conflicts/` become visible pages once the vault is open.
//!
//! A file is removed only after its content is stored in the vault, and importing it again
//! after a crash adds nothing. Unreadable files are kept and counted for the UI.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use wa_domain::{Id, MarkRecord, PageRecord, RelationRecord, Timestamp};
use wa_vault::{ObjectKind, fsx};

use super::keep::{self, Version};
use crate::error::AppError;
use crate::load::Object;
use crate::paths::Paths;
use crate::session::{Inner, Unlocked};

/// Imports every version set aside, and counts the ones that could not be read. Then
/// replaces the snapshots and marks of purged pages by their markers (ADR 0016, 0019):
/// after an unlock and after every round, so those that arrive after a purge go too.
pub(crate) fn import_kept(inner: &mut Inner, paths: &Paths, now: Timestamp) {
    let Some(open) = inner.session.unlocked_mut() else {
        return;
    };
    let files = match listed(&paths.kept()) {
        Ok(files) => files,
        Err(err) => {
            log::warn!("local/conflicts could not be listed: {err}");
            return;
        },
    };
    let pending = open.workspace.store().pending();
    let mut unreadable = 0_u32;
    for file in files {
        match import(open, paths, &file, now) {
            Ok(true) => {},
            Ok(false) => unreadable = unreadable.saturating_add(1),
            Err(err) => log::warn!("a version set aside could not be imported yet: {err}"),
        }
    }
    open.unreadable = unreadable;
    if let Err(err) = open.workspace.purge_leftover_snapshots(now) {
        log::warn!("snapshots of purged pages wait for the next round: {err}");
    }
    if let Err(err) = open.workspace.marks().sweep(now) {
        log::warn!("marks of purged pages wait for the next round: {err}");
    }
    if let Err(err) = open.workspace.relations().sweep(now) {
        log::warn!("relationships of purged pages wait for the next round: {err}");
    }
    if open.workspace.store().pending() != pending {
        inner.sync.last_write = Some(now);
    }
}

/// The `.wa` files in `folder`, sorted; none without the folder.
fn listed(folder: &Path) -> Result<Vec<PathBuf>, AppError> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err.into()),
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "wa") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// The object a file set aside is a version of: `<folder>-<id>-<anything>.wa`.
fn object(file: &Path) -> Option<Object> {
    let mut parts = file.file_stem()?.to_str()?.splitn(3, '-');
    let (folder, id) = (parts.next()?, parts.next()?);
    Object::parse(&format!("{folder}/{id}.wa"))
}

/// Imports one file, then removes it; false if it is unreadable and stays.
///
/// Nothing is decided against a version this app does not understand. A version that the one in the vault is built on adds nothing. A marker buries a live
/// page, relationship or mark, which is kept as a copy unless the marker is built on it.
fn import(
    open: &mut Unlocked,
    paths: &Paths,
    file: &Path,
    now: Timestamp,
) -> Result<bool, AppError> {
    let (Some(object), Some(sealed)) = (object(file), fsx::read_optional(file)?) else {
        return Ok(false);
    };
    let (version, Some(lineage)) = keep::read(open.vault(), object, &sealed) else {
        return Ok(false);
    };
    let (folder, name) = object.parts();
    let current = fsx::read_optional(&open.vault().dir().join(folder).join(name))?;
    let here = current.as_deref().unwrap_or_default();
    let (held, holds) = keep::read(open.vault(), object, here);
    if matches!(held, Version::Unknown) {
        return Ok(false);
    }
    if is_marker(&version) {
        if is_live(&held) {
            if !holds.is_some_and(|holds| lineage.covers(&holds)) {
                keep::keep(open, paths, (object, here, &sealed), now)?;
            }
            bury(open, object, now)?;
        }
    } else if !holds
        .is_some_and(|holds| holds.covers(&lineage) || holds.content() == lineage.content())
    {
        keep::keep(open, paths, (object, &sealed, here), now)?;
    }
    fsx::remove_optional(file)?;
    Ok(true)
}

/// Whether `version` is the marker of a purged page, a removed relationship or a deleted mark.
const fn is_marker(version: &Version) -> bool {
    matches!(
        version,
        Version::Page(PageRecord::Gone(_))
            | Version::Relation(RelationRecord::Gone(_))
            | Version::Mark(MarkRecord::Gone(_))
    )
}

/// Whether `version` is a live page, relationship or mark.
const fn is_live(version: &Version) -> bool {
    matches!(
        version,
        Version::Page(PageRecord::Live(_))
            | Version::Relation(RelationRecord::Live(_))
            | Version::Mark(MarkRecord::Live(_))
    )
}

/// Writes the marker of `object` again over the live version that came back.
fn bury(open: &mut Unlocked, object: Object, now: Timestamp) -> Result<(), AppError> {
    match object.kind {
        ObjectKind::Relation => open
            .workspace
            .relations()
            .bury(Id::from_bytes(object.id), now)?,
        ObjectKind::Mark => open
            .workspace
            .marks()
            .bury(Id::from_bytes(object.id), now)?,
        ObjectKind::Page | ObjectKind::Snapshot | ObjectKind::Device | ObjectKind::Secret => {
            open.workspace.bury(Id::from_bytes(object.id), now)?;
        },
    }
    Ok(())
}
