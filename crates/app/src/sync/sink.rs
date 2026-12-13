//! The engine's questions, answered with this vault's key and this build's fence.

use std::io;

use wa_domain::{MarkRecord, PageRecord, RelationRecord, SnapshotRecord, VaultId};
use wa_sync::lineage::{Lineage, Relation};
use wa_sync::{ConflictSink, Content, SyncError};
use wa_vault::{
    Format, HEADER_FILE, Header, HeaderMerge, ObjectKind, Vault, VaultError, is_other_format,
    merge_header, merge_headers, named_vault, rolled_back, widened,
};

use super::guard::Held;
use super::join::{self, OTHER_FORMAT, OTHER_VAULT};
use super::keep::{self, Version};
use crate::error::AppError;
use crate::load::Object;
use crate::session::{Session, SessionManager};

/// Judges and keeps versions during one round.
///
/// Without a key, pages wait until the vault is open, except that an object an unopened
/// join downloaded gives way to the newer version (and is kept in `local/conflicts/`).
pub(crate) struct Sink<'a, 'm> {
    held: &'a Held<'m>,
    manager: &'a SessionManager,
    /// Whether the remote was connected empty on purpose and never held a vault.
    fresh: bool,
    /// The one vault this round is about, once known.
    bound: Option<VaultId>,
    /// Why a check failed, for the status.
    pub(super) refusal: Option<AppError>,
}

impl<'a, 'm> Sink<'a, 'm> {
    /// A sink using the session lock in `held`.
    pub(crate) fn new(held: &'a Held<'m>, manager: &'a SessionManager, fresh: bool) -> Self {
        let bound = Vault::read_header(&manager.paths.vault())
            .ok()
            .map(|header| header.vault_id());
        Self {
            held,
            manager,
            fresh,
            bound,
            refusal: None,
        }
    }

    fn check_header(&mut self, theirs: &[u8]) -> Result<(), AppError> {
        let id = join::check_header(theirs, &self.manager.paths, self.manager.fence)?;
        if self.bound.is_some_and(|bound| bound != id) {
            return Err(AppError::invalid(OTHER_VAULT));
        }
        self.bound = Some(id);
        Ok(())
    }

    /// `run` with the open vault; `None` without a key.
    fn with_vault<T>(&self, run: impl FnOnce(&Vault) -> T) -> Option<T> {
        let mut slot = self.held.borrow_mut();
        let unlocked = slot.as_mut()?.session.unlocked_mut()?;
        Some(run(unlocked.vault()))
    }

    /// Without a key: adds what `theirs` brings to this device's header, removing nothing,
    /// and leaves the join for a round with the key.
    fn widen(&self, ours: &[u8], theirs: &[u8]) -> SyncError {
        if let Some(wide) = widened(ours, theirs) {
            let file = self.manager.paths.vault().join(HEADER_FILE);
            if let Err(err) = wa_vault::fsx::write_atomic(&file, &wide) {
                log::warn!("the header could not be widened: {err}");
            }
        }
        SyncError::Conflict(HEADER_FILE.to_owned())
    }

    /// Reads `version` with the open vault; `None` without a key.
    fn read(&self, path: &str, version: &[u8]) -> Option<(Version, Option<Lineage>)> {
        let object = Object::parse(path)?;
        let mut slot = self.held.borrow_mut();
        let unlocked = slot.as_mut()?.session.unlocked_mut()?;
        Some(keep::read(unlocked.vault(), object, version))
    }
}

impl ConflictSink for Sink<'_, '_> {
    fn may_start_empty(&self) -> bool {
        self.fresh && self.bound.is_some()
    }

    fn check(&mut self, path: &str, theirs: &[u8]) -> Result<(), SyncError> {
        let checked = if path == HEADER_FILE {
            self.check_header(theirs)
        } else {
            let format = self.manager.paths.active();
            match named_vault(theirs) {
                _ if is_other_format(theirs, format) => Err(AppError::unsupported(OTHER_FORMAT)),
                Some(id) if self.bound == Some(id) => Ok(()),
                Some(_) => Err(AppError::invalid(OTHER_VAULT)),
                None if self.manager.paths.vault().join(path).exists() => {
                    log::warn!("a damaged remote file was left alone");
                    return Err(SyncError::unreadable(path, "damaged"));
                },
                None => Ok(()),
            }
        };
        checked.map_err(|err| {
            self.refusal = Some(err);
            SyncError::Refused
        })
    }

    fn inspect(&self, path: &str, version: &[u8]) -> Content {
        if path == HEADER_FILE {
            return match Header::parse(version) {
                Err(VaultError::BadHeader) => Content::Unreadable,
                Ok(_) | Err(_) => Content::Live,
            };
        }
        match self.read(path, version) {
            Some((
                Version::Page(PageRecord::Gone(_))
                | Version::Snapshot(SnapshotRecord::Gone(_))
                | Version::Mark(MarkRecord::Gone(_))
                | Version::Relation(RelationRecord::Gone(_)),
                _,
            )) => Content::Gone,
            Some((Version::Damaged, _)) => Content::Unreadable,
            Some((
                Version::Page(PageRecord::Live(_))
                | Version::Snapshot(SnapshotRecord::Live(_))
                | Version::Mark(MarkRecord::Live(_))
                | Version::Relation(RelationRecord::Live(_))
                | Version::Device(_),
                _,
            )) => Content::Live,
            Some((Version::Unknown, _)) | None => Content::Sealed,
        }
    }

    fn relation(&self, path: &str, ours: &[u8], theirs: &[u8]) -> Relation {
        let lineage = |version| self.read(path, version)?.1;
        lineage(ours)
            .zip(lineage(theirs))
            .map_or(Relation::Unproven, |(ours, theirs)| {
                Lineage::compare(&ours, &theirs)
            })
    }

    fn is_borrowed(&self, path: &str) -> bool {
        let Some(object) = Object::parse(path).filter(|it| it.kind == ObjectKind::Device) else {
            return false;
        };
        let slot = self.held.borrow();
        slot.as_ref()
            .is_some_and(|inner| *inner.device.id.as_bytes() != object.id)
    }

    fn keep(
        &mut self,
        path: &str,
        version: &[u8],
        instead: &[u8],
    ) -> Result<Option<String>, SyncError> {
        let mut slot = self.held.borrow_mut();
        let (Some(inner), Some(object)) = (slot.as_mut(), Object::parse(path)) else {
            return Err(refused(path));
        };
        let now = self.manager.clock.now();
        let paths = &self.manager.paths;
        let kept = match &mut inner.session {
            Session::Unlocked(open) => keep::keep(open, paths, (object, version, instead), now),
            Session::NoVault if join::only_downloads(paths) => {
                keep::stash(paths, object, version).map(|()| None)
            },
            Session::Locked | Session::NoVault => {
                return Err(SyncError::Conflict(path.to_owned()));
            },
        };
        match kept {
            Ok(None) => Ok(None),
            Ok(Some((copy, new))) => {
                if new {
                    inner.sync.last_write = Some(now);
                }
                let (folder, name) = copy.parts();
                Ok(Some(format!("{folder}/{name}")))
            },
            Err(AppError::Sync(wait @ SyncError::Conflict(_))) => Err(wait),
            Err(err) => {
                log::warn!("a conflicting version could not be kept: {err}");
                Err(refused(path))
            },
        }
    }

    fn merge_header(&self, ours: &[u8], theirs: &[u8]) -> Result<HeaderMerge, SyncError> {
        if !format_3(ours) {
            return merge_headers(ours, theirs).map_err(|_err| SyncError::Refused);
        }
        match self.with_vault(|vault| merge_header(vault, ours, theirs)) {
            Some(merged) => merged.map_err(|_err| SyncError::Refused),
            None => Err(self.widen(ours, theirs)),
        }
    }

    fn rolled_back(&self, ours: &[u8], theirs: &[u8]) -> Result<Option<Vec<u8>>, SyncError> {
        if !format_3(ours) {
            return Ok(None);
        }
        self.with_vault(|vault| rolled_back(vault, ours, theirs))
            .ok_or_else(|| self.widen(ours, theirs))
    }

    fn only_downloads(&self) -> bool {
        join::only_downloads(&self.manager.paths)
    }

    fn installed(&mut self, path: &str) {
        let Some(object) = Object::parse(path) else {
            return;
        };
        let mut slot = self.held.borrow_mut();
        if let Some(open) = slot.as_mut().and_then(|inner| inner.session.unlocked_mut())
            && !open.fold(object)
        {
            log::warn!("a downloaded file could not be read and was skipped");
        }
    }
}

/// The error that stops the round before the version is touched.
fn refused(path: &str) -> SyncError {
    SyncError::Io {
        path: path.to_owned(),
        source: io::Error::other("the version could not be kept"),
    }
}

/// Whether `header` is of format 3, whose join needs the vault key.
fn format_3(header: &[u8]) -> bool {
    Header::parse(header).is_ok_and(|header| header.format() == Format::V3)
}
