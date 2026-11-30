//! Search and the "Loose ends" list.

use serde::{Deserialize, Serialize};
use wa_domain::{KindKey, PageId};

use crate::Call;
use crate::pages::PageSummary;

/// A title match for the quick switcher.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TitleHit {
    /// The matching page.
    pub page: PageSummary,
    /// Which alias matched, if not the title.
    pub alias: Option<String>,
    /// Byte ranges of matched characters in the shown text, for highlighting.
    pub ranges: Vec<(u32, u32)>,
}

/// Fuzzy title and alias search (quick switcher).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchTitles {
    /// What the writer typed.
    pub query: String,
    /// Maximum number of hits.
    pub limit: u32,
}

impl Call for SearchTitles {
    const NAME: &'static str = "search.titles";
    type Reply = Vec<TitleHit>;
}

/// A full-text match.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextHit {
    /// The matching page.
    pub page: PageSummary,
    /// A short excerpt around the first match.
    pub snippet: String,
    /// Byte ranges of matches inside `snippet`.
    pub ranges: Vec<(u32, u32)>,
}

/// Full-text search, optionally limited to some kinds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchText {
    /// Words to find; the last one may be a prefix.
    pub query: String,
    /// Only these kinds; empty means all.
    pub kinds: Vec<KindKey>,
    /// Maximum number of hits.
    pub limit: u32,
}

impl Call for SearchText {
    const NAME: &'static str = "search.text";
    type Reply = Vec<TextHit>;
}

/// One `TK` or comment, with where it lives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LooseEndRow {
    /// The page containing it.
    pub page: PageId,
    /// That page's title.
    pub title: String,
    /// `true` for a `TK`, `false` for a comment.
    pub is_tk: bool,
    /// The line or comment text.
    pub text: String,
    /// Byte offset in the body, to jump there.
    pub offset: u32,
}

/// Asks for every loose end in the manuscript and notes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LooseEnds;

impl Call for LooseEnds {
    const NAME: &'static str = "loose_ends.list";
    type Reply = Vec<LooseEndRow>;
}
