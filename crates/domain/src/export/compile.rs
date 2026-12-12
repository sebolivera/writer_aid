//! The compiled manuscript: one Markdown document in binder order.

use std::collections::BTreeMap;

use super::tree::Vault;
use crate::ids::PageId;
use crate::kind::builtin;
use crate::links::{LinkTarget, find_links};
use crate::markers::strip_comments;
use crate::page::Page;

/// Line between two scenes that no heading separates.
const SCENE_BREAK: &str = "* * *";

/// The manuscript under `root` as one Markdown document, in binder order.
///
/// Books, parts and chapters become `#`, `##` and `###` headings; other pages
/// add their text, with `* * *` between consecutive scenes. Comments are removed,
/// links become their visible text (label, else title) and trashed pages are skipped.
/// A rule (`---`, `***`, `___`) right under a line of text gets a blank line before it, so
/// Markdown tools show a rule there, not a heading.
pub fn compile_manuscript(root: PageId, pages: &BTreeMap<PageId, Page>) -> String {
    let vault = Vault::new(pages);
    let mut blocks: Vec<String> = Vec::new();
    let mut after_scene = false;
    let mut stack: Vec<&Page> = vault.live_page(root).into_iter().collect();
    while let Some(page) = stack.pop() {
        stack.extend(vault.manuscript_children(page.id).into_iter().rev());
        let text = plain_text(&page.body, pages);
        if let Some(level) = heading_level(page) {
            blocks.push(format!(
                "{} {}",
                "#".repeat(level),
                heading(&page.meta.title)
            ));
            after_scene = false;
            if !text.is_empty() {
                blocks.push(text);
            }
        } else if !text.is_empty() {
            if after_scene {
                blocks.push(SCENE_BREAK.to_owned());
            }
            blocks.push(text);
            after_scene = true;
        }
    }
    let mut document = blocks.join("\n\n");
    if !document.is_empty() {
        document.push('\n');
    }
    document
}

fn heading_level(page: &Page) -> Option<usize> {
    match page.meta.kind.as_str() {
        builtin::BOOK => Some(1),
        builtin::PART => Some(2),
        builtin::CHAPTER => Some(3),
        _ => None,
    }
}

fn heading(title: &str) -> String {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        "Untitled".to_owned()
    } else {
        title
    }
}

/// `body` without comments and with links shown as their text, trimmed.
fn plain_text(body: &str, pages: &BTreeMap<PageId, Page>) -> String {
    let body = strip_comments(body);
    let mut out = String::with_capacity(body.len());
    let mut from = 0;
    for link in find_links(&body) {
        out.push_str(body.get(from..link.start).unwrap_or_default());
        out.push_str(match (&link.label, &link.target) {
            (Some(label), _) => label.as_str(),
            (None, LinkTarget::Title(title)) => title.as_str(),
            (None, LinkTarget::Page(id)) => {
                pages.get(id).map_or("", |page| page.meta.title.as_str())
            },
        });
        from = link.end;
    }
    out.push_str(body.get(from..).unwrap_or_default());
    rules_apart(out.trim())
}

/// `text` with a blank line before every horizontal rule that follows a line of text.
fn rules_apart(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut after_text = false;
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\n', '\r']);
        if after_text && is_rule(bare) {
            out.push('\n');
        }
        out.push_str(line);
        after_text = !bare.trim().is_empty();
    }
    out
}

/// Whether `line` is a Markdown thematic break: three or more `-`, `*` or `_`, alone.
fn is_rule(line: &str) -> bool {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let marks: Vec<char> = line.chars().filter(|c| !matches!(c, ' ' | '\t')).collect();
    let Some(&first) = marks.first() else {
        return false;
    };
    indent <= 3
        && marks.len() >= 3
        && matches!(first, '-' | '*' | '_')
        && marks.iter().all(|c| *c == first)
}

#[cfg(test)]
mod tests {
    use super::{is_rule, rules_apart};

    #[test]
    fn rules_are_the_commonmark_thematic_breaks() {
        for rule in ["---", "***", "___", "* * *", " - - -", "-----", "_ _ _ _"] {
            assert!(is_rule(rule), "{rule:?} is a rule");
        }
        for other in ["--", "-*-", "    ---", "--- a", "", "**bold**"] {
            assert!(!is_rule(other), "{other:?} is not a rule");
        }
    }

    #[test]
    fn a_rule_under_text_gets_a_blank_line() {
        assert_eq!(
            rules_apart("One.\n---\nTwo."),
            "One.\n\n---\nTwo.",
            "not a heading"
        );
        assert_eq!(
            rules_apart("One.\n\n***\nTwo."),
            "One.\n\n***\nTwo.",
            "already apart"
        );
        assert_eq!(rules_apart("---\nTwo."), "---\nTwo.", "at the start");
    }
}
