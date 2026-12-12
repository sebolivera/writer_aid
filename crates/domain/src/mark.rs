//! Reading marks: notes about a passage of a page, kept apart from its text (ADR 0019).
//!
//! A mark never changes the prose. It finds its passage again by its [`Anchor`]; a mark
//! whose passage is gone is *detached*, still listed and never dropped.

mod anchor;

use serde::{Deserialize, Serialize};

pub use self::anchor::Anchor;
use crate::ids::{MarkId, PageId};
use crate::page::Extra;
use crate::time::Timestamp;

/// What the writer wants to do about a passage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkKind {
    /// Needs rewriting.
    Fix,
    /// Should go.
    Cut,
    /// A fact to check.
    Check,
    /// An idea it gave.
    Idea,
    /// Works well; keep it.
    Good,
}

impl MarkKind {
    /// Every kind, in the order the UI offers them.
    pub const ALL: [Self; 5] = [Self::Fix, Self::Cut, Self::Check, Self::Idea, Self::Good];
}

/// A mark on a passage of one page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    /// Random id; also the mark's file name.
    pub id: MarkId,
    /// The page it is about.
    pub page: PageId,
    /// What to do.
    pub kind: MarkKind,
    /// The writer's note; may be empty.
    #[serde(default)]
    pub note: String,
    /// The passage.
    pub anchor: Anchor,
    /// When it was made.
    pub created: Timestamp,
    /// When it was last changed.
    pub updated: Timestamp,
    /// When it was dealt with; done marks are kept, but hidden.
    #[serde(default)]
    pub done: Option<Timestamp>,
    /// A version sync kept as another mark: two devices changed it, or one deleted it or
    /// purged its page meanwhile. Listed as a conflict until done or deleted; never swept.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub conflict: bool,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Marker left in a mark's file once it was deleted, or its page purged. It holds no
/// writing: no note and no quote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkTombstone {
    /// The mark it replaces; also the file name.
    pub id: MarkId,
    /// The page the mark was on.
    pub page: PageId,
    /// When it was written.
    pub deleted: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// What is stored in a mark file: the mark, or the marker of its deletion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum MarkRecord {
    /// A mark (boxed: it is larger than a tombstone).
    Live(Box<Mark>),
    /// A deleted mark; kept so the deletion reaches every device.
    Gone(Box<MarkTombstone>),
}

impl MarkRecord {
    /// The mark's id, whichever state it is in.
    pub const fn id(&self) -> MarkId {
        match self {
            Self::Live(mark) => mark.id,
            Self::Gone(gone) => gone.id,
        }
    }
}

#[cfg(test)]
mod tests;
