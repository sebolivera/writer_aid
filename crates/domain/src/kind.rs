//! Kinds of pages and the templates that define them.
//!
//! A kind (Scene, Character, Place…) is described by a template page whose
//! [`TemplateSpec`] lists its behavior and sheet fields. Renaming a kind only
//! edits that one template page; pages refer to kinds by their stable [`KindKey`].

use serde::{Deserialize, Serialize};

use crate::page::{Extra, Page};
use crate::slug::{FieldKey, KindKey};

/// How pages of a kind behave in the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Behavior {
    /// Ordered prose in the binder: book, part, chapter, scene.
    Manuscript,
    /// Story-bible entry with a sheet: character, place, lore.
    Bible,
    /// Free-form note.
    Note,
    /// Quick capture waiting in the inbox.
    Capture,
    /// Defines another kind.
    Template,
}

/// Definition of a kind, stored on its template page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateSpec {
    /// The kind this template defines.
    pub kind: KindKey,
    /// How pages of this kind behave.
    pub behavior: Behavior,
    /// Sheet fields shown above the body, in order.
    #[serde(default)]
    pub fields: Vec<FieldDef>,
    /// Name of the icon shown next to pages of this kind.
    #[serde(default)]
    pub icon: String,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// One field of a sheet, such as "Role" or "Home".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldDef {
    /// Stable key; values are stored under it.
    pub key: FieldKey,
    /// Label shown to the writer; free to rename.
    pub label: String,
    /// What the field holds.
    pub ty: FieldType,
    /// Optional hint shown under the input.
    #[serde(default)]
    pub help: String,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// What a sheet field holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FieldType {
    /// Short free text.
    Text,
    /// Whole number.
    Number,
    /// One of a fixed list of options.
    Choice {
        /// Allowed options, in display order.
        options: Vec<String>,
    },
    /// A link to one page, optionally restricted to a kind.
    Link {
        /// Kind the target must have, if any.
        kind: Option<KindKey>,
    },
    /// Links to several pages, optionally restricted to a kind.
    Links {
        /// Kind the targets must have, if any.
        kind: Option<KindKey>,
    },
}

/// The template page that defines `kind`: the first live one, else the first trashed one.
///
/// The page returned always has `meta.template` set; its body is the skeleton for new pages.
pub fn template_for<'a>(
    pages: impl IntoIterator<Item = &'a Page>,
    kind: &KindKey,
) -> Option<&'a Page> {
    let mut trashed = None;
    for page in pages {
        if page
            .meta
            .template
            .as_ref()
            .is_some_and(|spec| spec.kind == *kind)
        {
            if page.meta.trashed.is_none() {
                return Some(page);
            }
            trashed = trashed.or(Some(page));
        }
    }
    trashed
}

/// Keys of the kinds every new vault starts with.
pub mod builtin {
    /// A whole book; top of the binder.
    pub const BOOK: &str = "book";
    /// A part grouping chapters.
    pub const PART: &str = "part";
    /// A chapter grouping scenes.
    pub const CHAPTER: &str = "chapter";
    /// A scene: the unit of drafting.
    pub const SCENE: &str = "scene";
    /// A character sheet.
    pub const CHARACTER: &str = "character";
    /// A place sheet.
    pub const PLACE: &str = "place";
    /// A lore entry (history, magic, objects…).
    pub const LORE: &str = "lore";
    /// A free-form note.
    pub const NOTE: &str = "note";
    /// A quick capture in the inbox.
    pub const CAPTURE: &str = "capture";
    /// A template defining a kind.
    pub const TEMPLATE: &str = "template";
    /// The page holding the story calendar (not a starter kind: made when first edited).
    pub const CALENDAR: &str = "calendar";
    /// The hidden page holding the words added to the spelling dictionary (made on first add).
    pub const DICTIONARY: &str = "dictionary";
}

/// Whether pages of `kind` stay out of every list, search and count (the spelling dictionary).
pub fn is_hidden_kind(kind: &KindKey) -> bool {
    kind.as_str() == builtin::DICTIONARY
}
