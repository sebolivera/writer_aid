//! Lineage: which versions of a record a version is built on (ADR 0013). No clocks.
//!
//! Every write adds a **dot**: a random chain id and a counter. A chain is one unbroken
//! series of writes to one record by one running session. Its id is never read back from
//! disk to go on writing, so a restart, a restored backup or a cloned device starts a new
//! chain, and no dot ever names two versions. A version lists the last dot of each chain it
//! is built on, its own dot last. "Built on" only ever means edited by a writer.
//!
//! The stamp also holds a hash of the record. Every record has a stamp; a version whose
//! stamp is missing or wrong has no dots, so it proves nothing and nothing proves it.

mod stamp;

use serde_json::{Map, Value};

pub use self::stamp::Dot;
use self::stamp::{Stamp, content};
use crate::error::SyncError;

/// The key of the stamp, at the top level of a record's JSON.
pub const KEY: &str = "lineage";
/// Most dots a stamp keeps. Dropping old ones can only make an extra copy.
const MAX_DOTS: usize = 100;

/// How two different versions of one record relate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// Theirs is proven to be built on ours.
    TheirsBuildsOnOurs,
    /// Ours is proven to be built on theirs.
    OursBuildsOnTheirs,
    /// Neither is proven, but both say exactly the same.
    SameContent,
    /// Neither is proven: both have to be kept.
    Unproven,
}

/// What one version of a record is built on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lineage {
    content: String,
    /// The version's own dot is last; none if its stamp is missing or wrong.
    dots: Vec<Dot>,
    /// Keys of the stamp this version does not know.
    extra: Map<String, Value>,
}

impl Lineage {
    /// The lineage of a record, as decrypted JSON. Never fails: a missing, malformed or
    /// outdated stamp only means that this version proves nothing.
    pub fn of(record: &Value) -> Self {
        let content = content(record);
        let dots = Stamp::read(record, &content).unwrap_or_default();
        let extra = Stamp::extra(record);
        Self {
            content,
            dots,
            extra,
        }
    }

    /// Whether this version is `other`, or proven to be built on it.
    pub fn covers(&self, other: &Self) -> bool {
        if self.dots.last() == other.dots.last() {
            return self == other;
        }
        let covered = |dots: &[Dot], tip: Option<&Dot>| {
            tip.is_some_and(|tip| dots.iter().any(|dot| dot.reaches(tip)))
        };
        covered(&self.dots, other.dots.last()) && !covered(&other.dots, self.dots.last())
    }

    /// How `ours` and `theirs` relate.
    pub fn compare(ours: &Self, theirs: &Self) -> Relation {
        if theirs.covers(ours) {
            Relation::TheirsBuildsOnOurs
        } else if ours.covers(theirs) {
            Relation::OursBuildsOnTheirs
        } else if ours.content == theirs.content {
            Relation::SameContent
        } else {
            Relation::Unproven
        }
    }

    /// The dot after this version's own, for the session that wrote it and nothing since.
    pub fn next(&self) -> Option<Dot> {
        self.dots.last().and_then(Dot::next)
    }

    /// Stamps `record` with the new dot `own`; answers its lineage. `parent` is the version
    /// the writer had open and changed, and nothing else: a version that merely lost to
    /// this one is kept as a copy, and the copy, not a claim here, is what protects it.
    ///
    /// # Errors
    /// [`SyncError::Protocol`] if `record` is no JSON object.
    pub fn stamp(record: &mut Value, parent: Option<&Self>, own: Dot) -> Result<Self, SyncError> {
        let extra = parent.map_or_default(|parent| parent.extra.clone());
        Self::stamp_with(record, parent, own, &extra)
    }

    /// [`Lineage::stamp`], keeping `extra`: the stamp keys of the version this one
    /// replaces, which this version does not know.
    ///
    /// # Errors
    /// [`SyncError::Protocol`] if `record` is no JSON object.
    pub fn stamp_with(
        record: &mut Value,
        parent: Option<&Self>,
        own: Dot,
        extra: &Map<String, Value>,
    ) -> Result<Self, SyncError> {
        let content = content(record);
        let mut dots: Vec<Dot> = parent.map_or_else(Vec::new, |parent| parent.dots.clone());
        dots.retain(|dot| dot.chain() != own.chain());
        dots.push(own);
        let cut = dots.len().saturating_sub(MAX_DOTS);
        dots.drain(..cut);
        let fields = record
            .as_object_mut()
            .ok_or_else(|| SyncError::Protocol("a record is no object".to_owned()))?;
        fields.insert(KEY.to_owned(), Stamp::json(&content, &dots, extra)?);
        Ok(Self {
            content,
            dots,
            extra: extra.clone(),
        })
    }

    /// Keys of the stamp this version does not know.
    pub const fn extra(&self) -> &Map<String, Value> {
        &self.extra
    }

    /// The hash of what the version says, whatever it is built on.
    pub const fn content(&self) -> &str {
        self.content.as_str()
    }
}

#[cfg(test)]
mod tests;
