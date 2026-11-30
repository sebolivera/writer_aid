//! Finding pages for a link field: by title or alias, of one kind, as the writer types.

use wa_api::TitleEntry;
use wa_domain::{KindKey, PageId, builtin};

/// How many suggestions a picker shows.
pub const LIMIT: usize = 6;

/// Pages whose title or an alias contains `query` (any case), of `kind` if given, without
/// `skip`, templates and captures; titles starting with the query come first.
pub fn suggestions(
    titles: &[TitleEntry],
    query: &str,
    kind: Option<&KindKey>,
    skip: &[PageId],
) -> Vec<TitleEntry> {
    let needle = query.trim().to_lowercase();
    let mut found: Vec<(u8, &TitleEntry)> = titles
        .iter()
        .filter(|entry| kind.is_none_or(|kind| entry.kind == *kind))
        .filter(|entry| !skip.contains(&entry.id))
        .filter(|entry| ![builtin::TEMPLATE, builtin::CAPTURE].contains(&entry.kind.as_str()))
        .filter_map(|entry| rank(entry, &needle).map(|rank| (rank, entry)))
        .collect();
    found.sort_by_key(|(rank, _entry)| *rank);
    found
        .into_iter()
        .take(LIMIT)
        .map(|(_rank, entry)| entry.clone())
        .collect()
}

/// 0 for a title that starts with the needle, 1 for one that contains it, 2 for an alias.
fn rank(entry: &TitleEntry, needle: &str) -> Option<u8> {
    if needle.is_empty() {
        return Some(0);
    }
    let title = entry.title.to_lowercase();
    if title.starts_with(needle) {
        Some(0)
    } else if title.contains(needle) {
        Some(1)
    } else {
        entry
            .aliases
            .iter()
            .any(|alias| alias.to_lowercase().contains(needle))
            .then_some(2)
    }
}

#[cfg(test)]
mod tests {
    use wa_api::TitleEntry;
    use wa_domain::{KindKey, PageId};

    use super::suggestions;

    fn entry(n: u8, title: &str, kind: &str, aliases: &[&str]) -> TitleEntry {
        TitleEntry {
            id: PageId::from_bytes([n; 16]),
            title: title.to_owned(),
            kind: KindKey::new(kind).unwrap(),
            aliases: aliases.iter().map(|alias| (*alias).to_owned()).collect(),
        }
    }

    fn titles() -> Vec<TitleEntry> {
        vec![
            entry(1, "Gullmere Archive", "place", &[]),
            entry(2, "Iris Vantongeren", "character", &["the new girl"]),
            entry(3, "Maren Oyelaran", "character", &["Keeper"]),
            entry(4, "Saltwick Harbour", "place", &[]),
            entry(5, "Characters", "template", &[]),
        ]
    }

    fn names(found: &[TitleEntry]) -> Vec<&str> {
        found.iter().map(|entry| entry.title.as_str()).collect()
    }

    #[test]
    fn kind_and_skip_filter() {
        let place = KindKey::new("place").unwrap();
        let found = suggestions(&titles(), "", Some(&place), &[PageId::from_bytes([4; 16])]);
        assert_eq!(names(&found), ["Gullmere Archive"], "one place left");
    }

    #[test]
    fn prefix_beats_inside_beats_alias() {
        let found = suggestions(&titles(), "ar", None, &[]);
        assert_eq!(
            names(&found),
            ["Gullmere Archive", "Maren Oyelaran", "Saltwick Harbour"],
            "inside matches keep title order"
        );
        let by_alias = suggestions(&titles(), "kee", None, &[]);
        assert_eq!(names(&by_alias), ["Maren Oyelaran"], "alias");
        let templates = suggestions(&titles(), "char", None, &[]);
        assert!(templates.is_empty(), "templates are never offered");
    }
}
