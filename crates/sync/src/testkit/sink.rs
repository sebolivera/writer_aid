//! Test versions, stamped like real ones, and a sink that keeps copies like the app's.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::{Value, json};
use wa_vault::HeaderMerge;
use wa_vault::fsx::{read_optional, write_atomic};

use crate::layout::HEADER;
use crate::lineage::{Dot, Lineage, Relation};
use crate::{ConflictSink, Content, SyncError, content_hash};

/// The text of a tombstone in tests starts like this.
pub(crate) const GONE: &str = "gone";
/// Damaged bytes in tests start like this, headers included.
pub(crate) const DAMAGED: &[u8] = b"damaged";
/// Bytes of another vault in tests start like this, headers included.
pub(crate) const FOREIGN: &[u8] = b"foreign";

/// The record in test bytes: JSON if stamped, else a record without lineage.
pub(crate) fn record(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes)
        .ok()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({"text": String::from_utf8_lossy(bytes)}))
}

/// The text of a test version.
pub(crate) fn text(bytes: &[u8]) -> String {
    record(bytes)["text"].as_str().unwrap().to_owned()
}

/// A version saying `text`, written by a new session that had `parent` open.
pub(crate) fn built(text: &str, parent: Option<&[u8]>) -> Vec<u8> {
    stamped(text, parent, Dot::fresh().unwrap())
}

/// A version saying `text` with the dot `own`.
pub(super) fn stamped(text: &str, parent: Option<&[u8]>, own: Dot) -> Vec<u8> {
    let parent = parent.map(|bytes| Lineage::of(&record(bytes)));
    let mut version = json!({"text": text});
    Lineage::stamp(&mut version, parent.as_ref(), own).unwrap();
    serde_json::to_vec(&version).unwrap()
}

/// A sink that keeps every version it is handed as a file of its own, like the app: a
/// copy counts only while it holds exactly that text, else the next one is used.
///
/// A test header is a comma-separated list of passphrases.
#[derive(Debug)]
pub(crate) struct Kept {
    /// The path and text of each version kept.
    pub(crate) versions: Vec<(String, String)>,
    /// Whether a round may start on an empty remote.
    pub(crate) starts: Starts,
    /// Whether the key is there.
    pub(crate) key: Key,
    /// The working copy.
    pub(super) root: PathBuf,
}

/// Whether a test sink lets a round start on an empty remote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Starts {
    /// As right after connecting.
    Empty,
    /// As ever after.
    Never,
}

/// Whether a test sink can read objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    /// The vault is open.
    Open,
    /// It is locked.
    Locked,
    /// Never opened: everything here was downloaded.
    Joining,
}

impl Kept {
    /// The folder of versions set aside, each under the hash of its bytes.
    fn aside(&self) -> PathBuf {
        self.root.with_extension("aside")
    }

    /// Every version set aside: its file, its path and its bytes.
    pub(crate) fn set_aside(&self) -> Vec<(PathBuf, String, Vec<u8>)> {
        let mut found = Vec::new();
        for folder in std::fs::read_dir(self.aside()).into_iter().flatten() {
            let folder = folder.unwrap().path();
            for path in crate::local::scan(&folder).unwrap().hashes.into_keys() {
                let file = folder.join(&path);
                let bytes = read_optional(&file).unwrap().unwrap();
                found.push((file, path, bytes));
            }
        }
        found.sort();
        found
    }
}

impl ConflictSink for Kept {
    fn may_start_empty(&self) -> bool {
        self.starts == Starts::Empty
    }

    fn check(&mut self, path: &str, theirs: &[u8]) -> Result<(), SyncError> {
        let damaged = path == HEADER && theirs.starts_with(DAMAGED);
        if theirs.starts_with(FOREIGN) || damaged {
            return Err(SyncError::Refused);
        }
        Ok(())
    }

    fn inspect(&self, path: &str, version: &[u8]) -> Content {
        if path != HEADER && self.key != Key::Open {
            Content::Sealed
        } else if version.starts_with(DAMAGED) {
            Content::Unreadable
        } else if text(version).starts_with(GONE) {
            Content::Gone
        } else {
            Content::Live
        }
    }

    fn relation(&self, _path: &str, ours: &[u8], theirs: &[u8]) -> Relation {
        Lineage::compare(&Lineage::of(&record(ours)), &Lineage::of(&record(theirs)))
    }

    fn keep(
        &mut self,
        path: &str,
        version: &[u8],
        _instead: &[u8],
    ) -> Result<Option<String>, SyncError> {
        if self.key == Key::Locked {
            return Err(SyncError::Conflict(path.to_owned()));
        }
        if self.key == Key::Joining {
            let file = self.aside().join(content_hash(version)).join(path);
            write_atomic(&file, version).map_err(|err| SyncError::io(&file, err))?;
            return Ok(None);
        }
        if text(version).starts_with(GONE) {
            return Ok(None);
        }
        for attempt in 0.. {
            let named = format!("{path} {} {attempt}", text(version));
            let id: String = content_hash(named.as_bytes()).chars().take(26).collect();
            let copy = format!("pages/{id}.wa");
            let file = self.root.join(&copy);
            let held = read_optional(&file).map_err(|err| SyncError::io(&file, err))?;
            if held.is_none() {
                let bytes = built(&text(version), None);
                write_atomic(&file, &bytes).map_err(|err| SyncError::io(&file, err))?;
                self.versions.push((path.to_owned(), text(version)));
            }
            if held.is_none_or(|held| text(&held) == text(version)) {
                return Ok(Some(copy));
            }
        }
        Err(SyncError::Conflict(path.to_owned()))
    }

    fn only_downloads(&self) -> bool {
        self.key == Key::Joining
    }

    fn merge_header(&self, ours: &[u8], theirs: &[u8]) -> Result<HeaderMerge, SyncError> {
        let (mine, other) = (passphrases(ours), passphrases(theirs));
        let all: BTreeSet<Vec<u8>> = mine.union(&other).cloned().collect();
        Ok(if all == mine {
            HeaderMerge::Ours
        } else if all == other {
            HeaderMerge::Theirs
        } else {
            let all: Vec<Vec<u8>> = all.into_iter().collect();
            HeaderMerge::Both(all.join(&b','))
        })
    }
}

/// The passphrases a test header opens with.
pub(crate) fn passphrases(header: &[u8]) -> BTreeSet<Vec<u8>> {
    header
        .split(|byte| *byte == b',')
        .map(<[u8]>::to_vec)
        .collect()
}
