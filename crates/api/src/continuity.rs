//! Continuity lint: possible problems in the vault, worked out in memory on request.
//! Nothing here is ever called an error: each finding may be what the writer meant.

use serde::{Deserialize, Serialize};

use crate::{Call, Excerpt, PageSummary};

/// How much a finding asks of the writer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Worth knowing; often intended.
    Info,
    /// Worth a look; may still be intended.
    Check,
}

/// What a finding is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingKind {
    /// A `[[…]]` link that leads to no page, a page in the trash or a conflict copy.
    DanglingLink,
    /// A binder scene without a story date, while other scenes have one.
    Undated,
    /// A character named in a scene dated after their death.
    AfterDeath,
    /// A character named in a scene dated before their birth.
    BeforeBirth,
    /// A scene dated earlier than the scene before it, and not tagged `flashback`.
    OutOfOrder,
    /// A relationship between a page and itself, or with an end in the trash or gone.
    Relationship,
}

/// Why a link or a relationship end does not lead to a usable page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// No page has that id, title or alias.
    NoPage,
    /// The page is in the trash.
    Trashed,
    /// Only a conflict copy (tag `conflict`) answers to it.
    ConflictCopy,
    /// Both ends of a relationship are the same page.
    SamePage,
}

/// One possible problem.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    /// What it is about.
    pub kind: FindingKind,
    /// Info or check.
    pub severity: Severity,
    /// The page to open: the scene, the page holding the link, or a relationship's live end.
    pub page: PageSummary,
    /// Byte offset in that page's text to open it at, when there is a spot.
    pub at: Option<u32>,
    /// The other page involved: the character, the scene before, the linked or trashed page.
    pub other: Option<PageSummary>,
    /// For links and relationships: why the target does not lead anywhere useful.
    pub why: Option<Why>,
    /// The link's target as written, or the relationship's label; else empty.
    pub name: String,
    /// The page's story date as it reads; else empty.
    pub when: String,
    /// The other date as it reads (a death, a birth, the scene before); else empty.
    pub other_when: String,
    /// The text around the spot.
    pub excerpt: Option<Excerpt>,
    /// Stable within a session, made of ids only: what "Hide" remembers.
    pub key: String,
}

/// Asks for every continuity finding: by kind, then in binder (or title) order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Continuity;

impl Call for Continuity {
    const NAME: &'static str = "continuity.list";
    type Reply = Vec<Finding>;
}

impl FindingKind {
    /// How much this kind of finding asks of the writer.
    pub const fn severity(self) -> Severity {
        match self {
            Self::Undated | Self::OutOfOrder => Severity::Info,
            Self::DanglingLink | Self::AfterDeath | Self::BeforeBirth | Self::Relationship => {
                Severity::Check
            },
        }
    }
}
