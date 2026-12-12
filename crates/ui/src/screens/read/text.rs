//! A page body as the reading view shows it: blocks of pieces, each tied to its bytes, so
//! a selection maps back to the exact text and marks can be drawn over it.

use core::ops::Range;

use wa_api::MarkSpan;
use wa_domain::{LinkTarget, LooseEndKind, MarkId, MarkKind, find_links, loose_ends};

/// What a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    /// A paragraph.
    Para,
    /// A `#` heading of this level (1 to 6).
    Heading(u8),
    /// A scene break (`* * *`).
    Break,
}

/// One paragraph, heading or break.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// What it is.
    pub kind: BlockKind,
    /// Its text, in order.
    pub pieces: Vec<Piece>,
}

/// A run of text with one look, standing for `len` bytes of the body at `at`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    /// Byte offset in the body.
    pub at: usize,
    /// Bytes of the body it stands for.
    pub len: usize,
    /// What is shown: those bytes, or a link's label.
    pub text: String,
    /// A link: selected whole or not at all.
    pub atomic: bool,
    /// How it is styled.
    pub look: Look,
    /// The mark drawn over it, if any.
    pub mark: Option<(MarkId, MarkKind)>,
}

/// The emphasis of a piece.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Inside `*…*` or `_…_`.
    pub italic: bool,
    /// Inside `**…**`.
    pub bold: bool,
}

/// What a link shows: its label, else the linked page's title, else the typed title.
pub type TitleOf<'a> = &'a dyn Fn(&LinkTarget) -> Option<String>;

/// The blocks of `body` with `marks` drawn over them; comments are left out.
pub fn blocks(body: &str, marks: &[MarkSpan], title_of: TitleOf<'_>) -> Vec<Block> {
    let links = find_links(body);
    let mut hidden: Vec<Range<usize>> = loose_ends(body)
        .into_iter()
        .filter(|end| end.kind == LooseEndKind::Comment)
        .map(|end| end.start..end.end)
        .collect();
    let mut out = Vec::new();
    let mut start = 0;
    for line in body.split('\n') {
        let range = start..start + line.len();
        start = range.end + 1;
        let (kind, skip) = kind_of(line);
        if kind == BlockKind::Break {
            out.push(Block {
                kind,
                pieces: Vec::new(),
            });
            continue;
        }
        let content = range.start + skip..range.end;
        let taken: Vec<Range<usize>> = links.iter().map(|l| l.start..l.end).collect();
        let styled = super::emphasis::find(body, content.clone(), &taken, &mut hidden);
        let cuts = Cuts {
            links: &links,
            hidden: &hidden,
            styled: &styled,
            marks,
        };
        let pieces = cuts.pieces(body, content, title_of);
        if !pieces.iter().all(|piece| piece.text.trim().is_empty()) {
            out.push(Block { kind, pieces });
        }
    }
    out
}

/// The kind of a line, and how many bytes of markup start it.
fn kind_of(line: &str) -> (BlockKind, usize) {
    let trimmed = line.trim();
    if matches!(trimmed, "* * *" | "***" | "---" | "⁂") {
        return (BlockKind::Break, 0);
    }
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
        let level = u8::try_from(hashes).unwrap_or(6);
        return (BlockKind::Heading(level), hashes + 1);
    }
    (BlockKind::Para, 0)
}

/// Everything that splits a line into pieces.
struct Cuts<'a> {
    links: &'a [wa_domain::Link],
    hidden: &'a [Range<usize>],
    styled: &'a [(Range<usize>, bool)],
    marks: &'a [MarkSpan],
}

impl Cuts<'_> {
    fn pieces(&self, body: &str, line: Range<usize>, title_of: TitleOf<'_>) -> Vec<Piece> {
        let mut edges = vec![line.start, line.end];
        let spans = self.links.iter().map(|it| it.start..it.end);
        let marks = self
            .marks
            .iter()
            .map(|it| as_usize(it.from)..as_usize(it.to));
        for range in spans.chain(self.hidden.iter().cloned()).chain(marks) {
            edges.extend([range.start, range.end]);
        }
        edges.extend(
            self.styled
                .iter()
                .flat_map(|(range, _)| [range.start, range.end]),
        );
        edges.retain(|at| line.contains(at) || *at == line.end);
        edges.sort_unstable();
        edges.dedup();
        edges
            .windows(2)
            .filter_map(|pair| match *pair {
                [from, to] => self.piece(body, from..to, title_of),
                _ => None,
            })
            .collect()
    }

    /// The piece shown for `body[cut]`; `None` if it is hidden or inside a link already shown.
    fn piece(&self, body: &str, cut: Range<usize>, title_of: TitleOf<'_>) -> Option<Piece> {
        let covers = |range: &Range<usize>| range.start <= cut.start && cut.end <= range.end;
        if self.hidden.iter().any(covers) {
            return None;
        }
        let inside = self.links.iter().find(|it| covers(&(it.start..it.end)));
        let (at, len, text, atomic) = match inside {
            Some(found) if cut.start != found.start => return None,
            Some(found) => (
                found.start,
                found.end - found.start,
                label(found, title_of),
                true,
            ),
            None => (
                cut.start,
                cut.len(),
                body.get(cut.clone())?.to_owned(),
                false,
            ),
        };
        let style = |bold| {
            self.styled
                .iter()
                .any(|(range, it)| *it == bold && covers(range))
        };
        let mark = self
            .marks
            .iter()
            .find(|it| covers(&(as_usize(it.from)..as_usize(it.to))));
        Some(Piece {
            at,
            len,
            text,
            atomic,
            look: Look {
                italic: style(false),
                bold: style(true),
            },
            mark: mark.map(|it| (it.id, it.kind)),
        })
    }
}

fn label(link: &wa_domain::Link, title_of: TitleOf<'_>) -> String {
    if let Some(label) = &link.label {
        return label.clone();
    }
    title_of(&link.target).unwrap_or_else(|| match &link.target {
        LinkTarget::Title(title) => title.clone(),
        LinkTarget::Page(_) => "missing page".to_owned(),
    })
}

fn as_usize(at: u32) -> usize {
    usize::try_from(at).unwrap_or(usize::MAX)
}
