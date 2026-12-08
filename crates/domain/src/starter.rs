//! Template pages every new vault starts with.

use std::collections::BTreeMap;

use crate::ids::{IdError, PageId};
use crate::kind::{Behavior, FieldDef, FieldType, TemplateSpec, builtin};
use crate::page::{Page, PageMeta};
use crate::rank::Rank;
use crate::slug::{FieldKey, KindKey};
use crate::time::Timestamp;

/// One built-in kind: its key, plural title, behavior, icon and skeleton body.
struct Starter {
    kind: &'static str,
    title: &'static str,
    behavior: Behavior,
    icon: &'static str,
    body: &'static str,
}

const fn starter(kind: &'static str, title: &'static str, behavior: Behavior) -> Starter {
    Starter {
        kind,
        title,
        behavior,
        icon: "",
        body: "",
    }
}

const STARTERS: [Starter; 9] = [
    Starter {
        icon: "menu_book",
        ..starter(builtin::BOOK, "Books", Behavior::Manuscript)
    },
    Starter {
        icon: "bookmark",
        ..starter(builtin::PART, "Parts", Behavior::Manuscript)
    },
    Starter {
        icon: "article",
        ..starter(builtin::CHAPTER, "Chapters", Behavior::Manuscript)
    },
    Starter {
        icon: "segment",
        ..starter(builtin::SCENE, "Scenes", Behavior::Manuscript)
    },
    Starter {
        icon: "person",
        body: "## Appearance\n\n## Voice\n\n## Arc\n\n## Secrets\n",
        ..starter(builtin::CHARACTER, "Characters", Behavior::Bible)
    },
    Starter {
        icon: "location_on",
        body: "## Senses\n\n## History\n",
        ..starter(builtin::PLACE, "Places", Behavior::Bible)
    },
    Starter {
        icon: "auto_stories",
        body: "## Summary\n\n## Rules\n\n## Open questions\n",
        ..starter(builtin::LORE, "Lore", Behavior::Bible)
    },
    Starter {
        icon: "sticky_note_2",
        ..starter(builtin::NOTE, "Notes", Behavior::Note)
    },
    Starter {
        icon: "inbox",
        ..starter(builtin::CAPTURE, "Inbox", Behavior::Capture)
    },
];

/// Fresh template pages for the built-in kinds (see [`crate::builtin`]).
///
/// Character: role (choice), age (number), home (link to place), groups (links),
/// want, fear (text); body sections Appearance, Voice, Arc, Secrets.
/// Place: region (text), notable people (links to characters); sections Senses, History.
/// Lore: category (choice); sections Summary, Rules, Open questions.
/// Manuscript kinds and notes have no fields.
///
/// # Errors
/// Returns [`crate::IdError`] if no randomness is available for page ids.
pub fn starter_templates(now: Timestamp) -> Result<Vec<Page>, IdError> {
    let mut pages: Vec<Page> = Vec::with_capacity(STARTERS.len());
    for starter in &STARTERS {
        let rank = Rank::between(pages.last().map(|page| &page.meta.rank), None);
        pages.push(template_page(starter, rank, now)?);
    }
    Ok(pages)
}

fn template_page(starter: &Starter, rank: Rank, now: Timestamp) -> Result<Page, IdError> {
    let spec = TemplateSpec {
        kind: KindKey::from_static(starter.kind),
        behavior: starter.behavior,
        fields: fields(starter.kind),
        icon: starter.icon.to_owned(),
        extra: crate::Extra::new(),
    };
    let meta = PageMeta {
        kind: KindKey::from_static(builtin::TEMPLATE),
        title: starter.title.to_owned(),
        parent: None,
        rank,
        status: None,
        synopsis: String::new(),
        tags: Vec::new(),
        aliases: Vec::new(),
        fields: BTreeMap::new(),
        template: Some(spec),
        created: now,
        updated: now,
        trashed: None,
        story_date: None,
        calendar: None,
        extra: BTreeMap::new(),
    };
    Ok(Page {
        id: PageId::random()?,
        meta,
        body: starter.body.to_owned(),
        extra: crate::Extra::new(),
    })
}

fn fields(kind: &str) -> Vec<FieldDef> {
    let link = |to: &'static str| Some(KindKey::from_static(to));
    match kind {
        builtin::CHARACTER => vec![
            choice(
                "role",
                "Role",
                &["Protagonist", "Antagonist", "Supporting", "Minor"],
            ),
            field("age", "Age", FieldType::Number, ""),
            field(
                "home",
                "Home",
                FieldType::Link {
                    kind: link(builtin::PLACE),
                },
                "Where they belong",
            ),
            field(
                "groups",
                "Groups",
                FieldType::Links { kind: None },
                "Families, factions, crews",
            ),
            field("want", "Want", FieldType::Text, "What they are chasing"),
            field(
                "fear",
                "Fear",
                FieldType::Text,
                "What they avoid at any cost",
            ),
        ],
        builtin::PLACE => vec![
            field("region", "Region", FieldType::Text, ""),
            field(
                "people",
                "Notable people",
                FieldType::Links {
                    kind: link(builtin::CHARACTER),
                },
                "",
            ),
        ],
        builtin::LORE => vec![choice(
            "category",
            "Category",
            &["History", "Magic", "Object", "Culture", "Other"],
        )],
        _ => Vec::new(),
    }
}

fn field(key: &'static str, label: &str, ty: FieldType, help: &str) -> FieldDef {
    FieldDef {
        key: FieldKey::from_static(key),
        label: label.to_owned(),
        ty,
        help: help.to_owned(),
        extra: crate::Extra::new(),
    }
}

fn choice(key: &'static str, label: &str, options: &[&str]) -> FieldDef {
    let options = options.iter().map(|option| (*option).to_owned()).collect();
    field(key, label, FieldType::Choice { options }, "")
}

#[cfg(test)]
mod tests;
