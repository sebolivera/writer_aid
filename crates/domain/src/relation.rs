//! Relationships between two pages, such as "Iris — sister of — Maren": records of their
//! own, one file each, never links inside pages (ADR 0018).

use serde::{Deserialize, Serialize};

use crate::ids::{PageId, RelationId};
use crate::page::Extra;
use crate::time::Timestamp;

/// Ready-made pairs of labels offered when relating two pages: what the first is to the
/// second, and what the second is to the first. The writer may type any other pair.
pub const RELATION_PAIRS: [(&str, &str); 8] = [
    ("parent of", "child of"),
    ("sibling of", "sibling of"),
    ("partner of", "partner of"),
    ("friend of", "friend of"),
    ("mentor of", "student of"),
    ("rival of", "rival of"),
    ("enemy of", "enemy of"),
    ("employer of", "works for"),
];

/// How two pages (usually characters) relate, in both directions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Relation {
    /// Random id; also the file name.
    pub id: RelationId,
    /// One page.
    pub from: PageId,
    /// The other page.
    pub to: PageId,
    /// What `from` is to `to`, such as "mentor of".
    pub label: String,
    /// What `to` is to `from`, such as "student of".
    pub back: String,
    /// A free note about the relationship.
    #[serde(default)]
    pub note: String,
    /// The story day it begins on, as an absolute day number. Reserved for the story
    /// calendar: nothing reads it yet, ADR 0017 will give it a meaning.
    #[serde(default)]
    pub start: Option<i64>,
    /// The story day it ends on; reserved like `start`.
    #[serde(default)]
    pub end: Option<i64>,
    /// Whether sync made this record from a version that lost a conflict.
    #[serde(default)]
    pub conflict: bool,
    /// When it was made.
    pub created: Timestamp,
    /// When it last changed.
    pub updated: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

impl Relation {
    /// Whether `page` is one of its two ends.
    pub fn touches(&self, page: PageId) -> bool {
        self.from == page || self.to == page
    }

    /// Seen from `page`: the page at the other end and what it is to `page`.
    pub fn seen_from(&self, page: PageId) -> Option<(PageId, &str)> {
        if self.to == page {
            Some((self.from, &self.label))
        } else if self.from == page {
            Some((self.to, &self.back))
        } else {
            None
        }
    }

    /// Whether `other` says the same as this one: ends, labels, note and story days.
    /// Times, the conflict flag and unknown keys do not count.
    pub fn says_same(&self, other: &Self) -> bool {
        (&self.from, &self.to, &self.label, &self.back, &self.note)
            == (
                &other.from,
                &other.to,
                &other.label,
                &other.back,
                &other.note,
            )
            && (&self.start, &self.end) == (&other.start, &other.end)
    }
}

/// Marker left in a relationship's file once it was removed, or one of its pages purged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationTombstone {
    /// The relationship it replaces; also the file name.
    pub id: RelationId,
    /// When it was written.
    pub deleted: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// What is stored in a relationship file: the relationship, or the marker of its removal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RelationRecord {
    /// A live relationship.
    Live(Box<Relation>),
    /// A removed one; kept so the removal reaches every device.
    Gone(Box<RelationTombstone>),
}

impl RelationRecord {
    /// The relationship's id, whichever state it is in.
    pub const fn id(&self) -> RelationId {
        match self {
            Self::Live(relation) => relation.id,
            Self::Gone(gone) => gone.id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RelationRecord;

    const STORED: &str = r#"{"state":"live","id":"00000000000000000000000003",
        "from":"00000000000000000000000001","to":"00000000000000000000000002",
        "label":"mentor of","back":"student of","created":1,"updated":2}"#;

    #[test]
    fn reads_both_directions() {
        let RelationRecord::Live(relation) = serde_json::from_str(STORED).unwrap() else {
            panic!("a live relationship");
        };
        let (from, to) = (relation.from, relation.to);
        assert_eq!(relation.seen_from(to), Some((from, "mentor of")), "to");
        assert_eq!(relation.seen_from(from), Some((to, "student of")), "from");
        assert_eq!(
            relation.seen_from(relation.id.to_string().parse().unwrap()),
            None
        );
        assert!(
            relation.note.is_empty() && relation.start.is_none(),
            "defaults"
        );
        assert!(relation.says_same(&relation), "same");
    }
}
