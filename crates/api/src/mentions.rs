//! Where a page appears in the manuscript, linking its plain mentions, and the name
//! harvester. Everything is plain local text matching.

use serde::{Deserialize, Serialize};
use wa_domain::PageId;

use crate::{Call, PageSummary, Saved};

/// A short excerpt: the line around a spot, cut to a window.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Excerpt {
    /// Text before the spot.
    pub before: String,
    /// The spot itself, as the writer sees it.
    pub found: String,
    /// Text after the spot.
    pub after: String,
}

/// One place a page is mentioned in a scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spot {
    /// Byte offset in the scene's body, to open it there.
    pub at: u32,
    /// A `[[…]]` link (`true`) or the name in plain text.
    pub linked: bool,
    /// The text around it.
    pub excerpt: Excerpt,
}

/// A manuscript page that mentions the page asked about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    /// The scene (or any manuscript page with text).
    pub scene: PageSummary,
    /// Links to the page in it.
    pub linked: u32,
    /// Plain-text mentions by title or alias.
    pub unlinked: u32,
    /// The first spots, in text order (at most [`Appearances::SPOTS`]).
    pub spots: Vec<Spot>,
}

/// Asks where a page appears in the manuscript: binder order, linked and plain mentions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearances {
    /// The wiki page.
    pub id: PageId,
}

impl Appearances {
    /// Most spots sent per scene; the counts are always complete.
    pub const SPOTS: usize = 12;
}

impl Call for Appearances {
    const NAME: &'static str = "page.appearances";
    type Reply = Vec<Appearance>;
}

/// Turns plain mentions of `target` in `scene` into links (`[[@id|text]]`, so the prose
/// reads the same), through the normal save of the scene's text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkMentions {
    /// The scene to change.
    pub scene: PageId,
    /// The page the mentions name.
    pub target: PageId,
    /// The mention starting at this byte offset; `None` links every one in the scene.
    pub at: Option<u32>,
}

impl Call for LinkMentions {
    const NAME: &'static str = "mentions.link";
    type Reply = Linked;
}

/// What a [`LinkMentions`] changed, so the UI can undo it with a `page.save_text`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Linked {
    /// Mentions turned into links.
    pub count: u32,
    /// The text before.
    pub before: String,
    /// The text after.
    pub after: String,
    /// The save.
    pub saved: Saved,
}

/// A place a harvested name was found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameExample {
    /// The scene.
    pub scene: PageId,
    /// Its title.
    pub title: String,
    /// Byte offset in its body.
    pub at: u32,
    /// The text around it.
    pub excerpt: Excerpt,
}

/// A capitalised name or phrase that comes back across the manuscript.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameCandidate {
    /// The name as written.
    pub name: String,
    /// Times it appears.
    pub count: u32,
    /// Scenes it appears in.
    pub scenes: u32,
    /// Up to two places, in different scenes when it can.
    pub examples: Vec<NameExample>,
}

/// Asks for names that appear at least `min` times in the manuscript and have no page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestNames {
    /// Fewest appearances; 0 reads as 1.
    pub min: u32,
}

impl HarvestNames {
    /// Most names answered.
    pub const LIMIT: usize = 100;
}

impl Call for HarvestNames {
    const NAME: &'static str = "names.harvest";
    type Reply = Vec<NameCandidate>;
}
