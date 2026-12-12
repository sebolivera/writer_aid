//! Words and filters of the continuity screen: pure, so they are tested natively.

use std::collections::BTreeSet;

use wa_api::{Finding, FindingKind, Severity, Why};

use crate::screens::page::text::shown_title;
use crate::screens::search::kit::{page_at, page_href};

/// The filter chips: everything, or one family of findings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// Every finding.
    All,
    /// Dangling links.
    Links,
    /// Undated scenes and scenes out of order.
    Dates,
    /// Characters named outside their lives.
    Lives,
    /// Odd relationships.
    Relationships,
}

/// The chips, in the order they show.
pub const FILTERS: [(Filter, &str); 5] = [
    (Filter::All, "All"),
    (Filter::Links, "Links"),
    (Filter::Dates, "Dates"),
    (Filter::Lives, "Life dates"),
    (Filter::Relationships, "Relationships"),
];

impl Filter {
    /// Whether a finding of `kind` passes.
    pub const fn keeps(self, kind: FindingKind) -> bool {
        match self {
            Self::All => true,
            Self::Links => matches!(kind, FindingKind::DanglingLink),
            Self::Dates => matches!(kind, FindingKind::Undated | FindingKind::OutOfOrder),
            Self::Lives => matches!(kind, FindingKind::AfterDeath | FindingKind::BeforeBirth),
            Self::Relationships => matches!(kind, FindingKind::Relationship),
        }
    }
}

/// The findings `filter` keeps that are not hidden.
pub fn shown(found: &[Finding], filter: Filter, hidden: &BTreeSet<String>) -> Vec<Finding> {
    found
        .iter()
        .filter(|it| filter.keeps(it.kind) && !hidden.contains(&it.key))
        .cloned()
        .collect()
}

/// The kind's name and its icon.
pub const fn kind_label(kind: FindingKind) -> (&'static str, &'static str) {
    match kind {
        FindingKind::DanglingLink => ("Link", "link"),
        FindingKind::Undated => ("Undated", "calendar_view_week"),
        FindingKind::AfterDeath => ("After death", "person"),
        FindingKind::BeforeBirth => ("Before birth", "person"),
        FindingKind::OutOfOrder => ("Out of order", "history"),
        FindingKind::Relationship => ("Relationship", "account_tree"),
    }
}

/// "Check" or "Info": never "error", since any finding may be intended.
pub const fn severity_label(severity: Severity) -> &'static str {
    match severity {
        Severity::Check => "Check",
        Severity::Info => "Info",
    }
}

/// Where "Open" leads: the spot, the relationships in the page's details, or the page.
pub fn open_href(found: &Finding) -> String {
    match (found.kind, found.at) {
        (FindingKind::Relationship, _) => format!("{}?details", page_href(found.page.id)),
        (_, Some(at)) => page_at(found.page.id, at),
        (_, None) => page_href(found.page.id),
    }
}

/// The other page's title, quoted.
fn other(found: &Finding) -> String {
    found.other.as_ref().map_or_else(
        || "a page".to_owned(),
        |page| format!("“{}”", shown_title(&page.title)),
    )
}

/// One short sentence saying what was found and why it may matter.
pub fn explain(found: &Finding) -> String {
    let (when, then, who) = (&found.when, &found.other_when, other(found));
    match found.kind {
        FindingKind::DanglingLink => link_words(found),
        FindingKind::Undated => "No story date yet, while other scenes have one.".to_owned(),
        FindingKind::AfterDeath => format!(
            "Names {who} on {when}, after their death on {then}. Fine for a memory; check otherwise."
        ),
        FindingKind::BeforeBirth => {
            format!("Names {who} on {when}, before their birth on {then}. Worth a check.")
        },
        FindingKind::OutOfOrder => format!(
            "Set on {when}, before {who} just above it ({then}). Tag it “flashback” if that is the plan."
        ),
        FindingKind::Relationship => relation_words(found),
    }
}

fn link_words(found: &Finding) -> String {
    let name = if found.name.is_empty() {
        "a page".to_owned()
    } else {
        format!("“{}”", found.name)
    };
    match found.why {
        Some(Why::Trashed) => format!("Links to {}, which is in the trash.", other(found)),
        Some(Why::ConflictCopy) => {
            format!("Links to {name}, but only a conflict copy answers to that name.")
        },
        _ => format!("Links to {name}, but no page is called that."),
    }
}

fn relation_words(found: &Finding) -> String {
    let label = if found.name.is_empty() {
        "A relationship".to_owned()
    } else {
        format!("“{}”", found.name)
    };
    match found.why {
        Some(Why::SamePage) => format!("{label} ties this page to itself."),
        Some(Why::Trashed) => format!("{label} {} — a page in the trash.", other(found)),
        _ => format!("{label} points at a page that is gone."),
    }
}

#[cfg(test)]
mod tests;
