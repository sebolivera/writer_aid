//! The one table deciding between two versions of an object. No input ever loses text.

use super::sink::{Content, Standing};
use crate::lineage::Relation;

/// What to do with two differing versions of one path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Plan {
    /// Leave both alone for a later round.
    Wait,
    /// Theirs is damaged: leave both alone, and name the path as failed.
    Damaged,
    /// Theirs replaces ours: it is proven to be built on it, or lacks nothing of it.
    Theirs,
    /// Ours replaces theirs: it is proven to be built on it, or lacks nothing of it.
    Ours,
    /// Keep ours as a copy, then theirs replaces it.
    KeepOurs,
    /// Keep theirs as a copy, upload the copy, then ours replaces it.
    KeepTheirs,
}

/// Decides between two versions. Only a proof in `relation` lets one replace the other
/// without a copy. `standing` just picks which one stays in place: an untouched version
/// gives way, so devices settle on one version (ADR 0013).
pub(super) const fn plan(
    ours: Content,
    theirs: Content,
    relation: Relation,
    standing: Standing,
) -> Plan {
    let yields = matches!(standing, Standing::Untouched | Standing::Borrowed);
    match (ours, theirs, relation) {
        (Content::Sealed, _, _) | (_, Content::Sealed, _) => match standing {
            Standing::Downloaded => Plan::KeepOurs,
            Standing::Untouched | Standing::Edited | Standing::Borrowed => Plan::Wait,
        },
        (Content::Unreadable, _, _) => Plan::KeepOurs,
        (_, Content::Unreadable, _) if yields => Plan::Damaged,
        (Content::Live, Content::Live, Relation::TheirsBuildsOnOurs)
        | (_, Content::Gone, Relation::TheirsBuildsOnOurs) => Plan::Theirs,
        (Content::Live, Content::Live, Relation::OursBuildsOnTheirs)
        | (Content::Gone, Content::Live | Content::Gone, Relation::OursBuildsOnTheirs) => {
            Plan::Ours
        },
        (Content::Live, Content::Live, Relation::SameContent)
        | (Content::Gone, Content::Gone, _) => {
            if yields {
                Plan::Theirs
            } else {
                Plan::Ours
            }
        },
        (Content::Live, Content::Gone, _) => Plan::KeepOurs,
        (Content::Live, Content::Live, _) if yields => Plan::KeepOurs,
        (_, Content::Unreadable | Content::Live, _) => Plan::KeepTheirs,
    }
}

#[cfg(test)]
mod tests {
    use super::Content::{Gone, Live, Sealed, Unreadable};
    use super::Relation::{OursBuildsOnTheirs, SameContent, TheirsBuildsOnOurs, Unproven};
    use super::Standing::{Borrowed, Downloaded, Edited, Untouched};
    use super::{Plan, plan};

    const STANDINGS: [super::Standing; 4] = [Untouched, Edited, Downloaded, Borrowed];

    #[test]
    fn unproven_text_is_never_replaced_without_a_copy() {
        for ours in [Live, Gone, Unreadable, Sealed] {
            for theirs in [Live, Gone, Unreadable, Sealed] {
                for standing in STANDINGS {
                    let chosen = plan(ours, theirs, Unproven, standing);
                    let silent = matches!(chosen, Plan::Theirs | Plan::Ours);
                    let both_gone = (ours, theirs) == (Gone, Gone);
                    assert!(!silent || both_gone, "{ours:?} {theirs:?} {chosen:?}");
                }
            }
        }
    }

    #[test]
    fn a_tombstone_always_wins_over_a_live_page() {
        for standing in STANDINGS {
            for relation in [
                TheirsBuildsOnOurs,
                OursBuildsOnTheirs,
                SameContent,
                Unproven,
            ] {
                let here = plan(Gone, Live, relation, standing);
                assert!(matches!(here, Plan::Ours | Plan::KeepTheirs), "{here:?}");
                let there = plan(Live, Gone, relation, standing);
                assert!(matches!(there, Plan::Theirs | Plan::KeepOurs), "{there:?}");
            }
        }
    }

    #[test]
    fn without_a_key_only_an_unopened_join_takes_theirs_and_keeps_ours() {
        let sealed = |standing| plan(Sealed, Sealed, TheirsBuildsOnOurs, standing);
        assert_eq!(sealed(Downloaded), Plan::KeepOurs);
        for standing in [Untouched, Edited, Borrowed] {
            assert_eq!(sealed(standing), Plan::Wait);
        }
    }

    #[test]
    fn damage_never_replaces_a_readable_version() {
        for standing in STANDINGS {
            let there = plan(Live, Unreadable, Unproven, standing);
            assert!(
                matches!(there, Plan::Damaged | Plan::KeepTheirs),
                "{there:?}"
            );
            assert_eq!(plan(Unreadable, Live, Unproven, standing), Plan::KeepOurs);
        }
    }
}
