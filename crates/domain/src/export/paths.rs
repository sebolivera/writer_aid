//! Where each page lands in the export: folder and a file stem unique across the export.

use std::collections::{BTreeMap, BTreeSet};

use super::tree::Vault;
use crate::ids::PageId;
use crate::page::Page;

/// Characters dropped from names: unsafe in file names or in Obsidian links.
const FORBIDDEN: [char; 13] = [
    '/', '\\', ':', '*', '?', '"', '<', '>', '|', '#', '^', '[', ']',
];
/// Longest file stem or folder name, in characters.
const MAX_NAME: usize = 80;
/// Folder holding the binder.
const MANUSCRIPT: &str = "Manuscript";
/// Folder holding template pages.
const TEMPLATES: &str = "Templates";

/// Folder (relative, `/`-separated) and file stem of one exported page.
pub(super) struct Place {
    /// Folder holding the file.
    pub(super) dir: String,
    /// File name without `.md`; also the target of Obsidian links to the page.
    pub(super) stem: String,
}

impl Place {
    /// Path of the Markdown file.
    pub(super) fn path(&self) -> String {
        format!("{}/{}.md", self.dir, self.stem)
    }
}

/// Places every live page: the binder first, in order, then the other pages.
pub(super) fn assign(vault: &Vault<'_>) -> BTreeMap<PageId, Place> {
    let mut used = BTreeSet::new();
    let mut places = BTreeMap::new();
    let mut stack = numbered(MANUSCRIPT, &vault.manuscript_roots());
    while let Some((dir, prefix, page)) = stack.pop() {
        let stem = claim(&mut used, &prefix, &page.meta.title);
        let children = vault.manuscript_children(page.id);
        let dir = if children.is_empty() {
            dir
        } else {
            format!("{dir}/{stem}")
        };
        stack.extend(numbered(&dir, &children));
        places.insert(page.id, Place { dir, stem });
    }
    let mut others: Vec<(String, &Page)> = vault
        .live_pages()
        .filter(|page| !places.contains_key(&page.id))
        .map(|page| (folder(vault, page), page))
        .collect();
    others.sort_by(|left, right| {
        let key =
            |(dir, page): &(String, &Page)| (dir.to_lowercase(), page.meta.title.clone(), page.id);
        key(left).cmp(&key(right))
    });
    for (dir, page) in others {
        let stem = claim(&mut used, "", &page.meta.title);
        places.insert(page.id, Place { dir, stem });
    }
    places
}

/// `pages` with `NN ` order prefixes, reversed so popping yields binder order.
fn numbered<'a>(dir: &str, pages: &[&'a Page]) -> Vec<(String, String, &'a Page)> {
    let width = pages.len().to_string().len().max(2);
    let mut items: Vec<_> = pages
        .iter()
        .enumerate()
        .map(|(index, page)| (dir.to_owned(), format!("{:0width$} ", index + 1), *page))
        .collect();
    items.reverse();
    items
}

/// Folder for a page outside the binder: its kind's template title, else the kind key.
fn folder(vault: &Vault<'_>, page: &Page) -> String {
    if page.meta.template.is_some() {
        return TEMPLATES.to_owned();
    }
    if vault.is_manuscript(page) {
        return MANUSCRIPT.to_owned();
    }
    let name = vault.kind_title(page).map_or_else(String::new, sanitize);
    if name.is_empty() {
        portable(page.meta.kind.as_str().to_owned())
    } else {
        fit("", &name, "")
    }
}

/// A stem `prefix + title` that no earlier page took, ignoring case; ` (2)`… on clashes.
pub(super) fn claim(used: &mut BTreeSet<String>, prefix: &str, title: &str) -> String {
    let base = Some(sanitize(title))
        .filter(|base| !base.is_empty())
        .unwrap_or_else(|| "Untitled".to_owned());
    let stem = (1..=used.len() + 1)
        .map(|count| {
            if count == 1 {
                String::new()
            } else {
                format!(" ({count})")
            }
        })
        .map(|suffix| fit(prefix, &base, &suffix))
        .find(|stem| !used.contains(&stem.to_lowercase()))
        .unwrap_or(base);
    used.insert(stem.to_lowercase());
    stem
}

/// `text` without forbidden characters, controls as spaces, single-spaced, without edge dots.
fn sanitize(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| !FORBIDDEN.contains(c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let spaced = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    spaced
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_owned()
}

/// `prefix + base + suffix`, shortening `base` to stay within [`MAX_NAME`] characters.
fn fit(prefix: &str, base: &str, suffix: &str) -> String {
    let room = MAX_NAME.saturating_sub(prefix.chars().count() + suffix.chars().count());
    let kept: String = base.chars().take(room).collect();
    portable(format!(
        "{prefix}{}{suffix}",
        kept.trim_end_matches(|c: char| c == '.' || c.is_whitespace())
    ))
}

/// `name` with `_` added when Windows reserves it for a device (`CON`, `nul`, `Com1`…),
/// so an export copied anywhere keeps every file.
fn portable(mut name: String) -> String {
    let upper = name.to_uppercase();
    let numbered = |prefix: &str| {
        upper.strip_prefix(prefix).is_some_and(|rest| {
            let mut chars = rest.chars();
            matches!(
                (chars.next(), chars.next()),
                (Some('0'..='9' | '¹' | '²' | '³'), None)
            )
        })
    };
    let device = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&upper.as_str());
    if device || numbered("COM") || numbered("LPT") {
        name.push('_');
    }
    name
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{claim, portable, sanitize};

    #[test]
    fn windows_device_names_get_a_mark() {
        for (title, stem) in [
            ("Con", "Con_"),
            ("nul", "nul_"),
            ("COM1", "COM1_"),
            ("Lpt9", "Lpt9_"),
        ] {
            assert_eq!(portable(title.to_owned()), stem);
        }
        for title in ["Console", "COM10", "Aux pages", "01 Con"] {
            assert_eq!(portable(title.to_owned()), title);
        }
        assert_eq!(claim(&mut BTreeSet::new(), "", "Con"), "Con_");
    }

    #[test]
    fn names_are_safe_and_short() {
        assert_eq!(
            sanitize(" ..Who? Me: \"Bob\" / [x]#^|\n2.. "),
            "Who Me Bob x 2",
            "unsafe characters go"
        );
        let mut used = BTreeSet::new();
        assert_eq!(
            claim(&mut used, "01 ", "  "),
            "01 Untitled",
            "blank titles get a name"
        );
        let long = "word ".repeat(30);
        let stem = claim(&mut used, "", &long);
        assert!(
            stem.chars().count() <= 80 && !stem.ends_with(' '),
            "{stem:?} is short and trimmed"
        );
    }

    #[test]
    fn names_never_clash() {
        let mut used = BTreeSet::new();
        let stems: Vec<_> = ["Mira", "mira", "Mira", "Mira (2)"]
            .iter()
            .map(|title| claim(&mut used, "", title))
            .collect();
        assert_eq!(
            stems,
            ["Mira", "mira (2)", "Mira (3)", "Mira (2) (2)"],
            "case-insensitive and unique"
        );
        let long = "x".repeat(100);
        let first = claim(&mut used, "", &long);
        let second = claim(&mut used, "", &long);
        assert!(
            first != second && second.ends_with(" (2)"),
            "suffix survives truncation"
        );
        assert_eq!(second.chars().count(), 80, "still within the limit");
    }
}
