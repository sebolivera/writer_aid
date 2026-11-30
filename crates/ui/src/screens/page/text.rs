//! Small pure helpers for the writing screens: counts, statuses, kind names, initials.

use wa_api::PageView;
use wa_domain::{Behavior, Status, builtin};

/// A number with thousands separators: `1,322`.
pub fn count(number: u32) -> String {
    let digits = number.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// "1 word", "1,322 words".
pub fn words(number: u32) -> String {
    if number == 1 {
        "1 word".to_owned()
    } else {
        format!("{} words", count(number))
    }
}

/// The status after `status` when the writer taps the chip: idea, draft, revised, final, idea.
pub const fn next_status(status: Option<Status>) -> Status {
    match status {
        None | Some(Status::Final) => Status::Idea,
        Some(Status::Idea) => Status::Draft,
        Some(Status::Draft) => Status::Revised,
        Some(Status::Revised) => Status::Final,
    }
}

/// The class modifier of a status, as in `wa-status--draft`.
pub const fn status_key(status: Status) -> &'static str {
    match status {
        Status::Idea => "idea",
        Status::Draft => "draft",
        Status::Revised => "revised",
        Status::Final => "final",
    }
}

/// The `wa-status` classes for an optional status (an empty ring without one).
pub fn status_class(status: Option<Status>) -> String {
    status.map_or_else(
        || "wa-status".to_owned(),
        |status| format!("wa-status wa-status--{}", status_key(status)),
    )
}

/// Whether a kind key is one of the built-in manuscript kinds.
pub fn is_manuscript_kind(kind: &str) -> bool {
    [
        builtin::BOOK,
        builtin::PART,
        builtin::CHAPTER,
        builtin::SCENE,
    ]
    .contains(&kind)
}

/// How a loaded page behaves: from its template, else from its built-in kind.
pub fn behavior(view: &PageView) -> Behavior {
    view.template.as_ref().map_or_else(
        || {
            let kind = view.page.meta.kind.as_str();
            if is_manuscript_kind(kind) {
                Behavior::Manuscript
            } else {
                Behavior::Note
            }
        },
        |spec| spec.behavior,
    )
}

/// The sprite icon of a built-in kind (a page icon for others).
pub fn kind_icon(kind: &str) -> &'static str {
    match kind {
        builtin::BOOK => "menu_book",
        builtin::PART => "bookmark",
        builtin::CHAPTER => "article",
        builtin::SCENE => "segment",
        builtin::CHARACTER => "person",
        builtin::PLACE => "location_on",
        builtin::LORE => "auto_stories",
        builtin::CAPTURE => "inbox",
        builtin::TEMPLATE => "dashboard_customize",
        _ => "sticky_note_2",
    }
}

/// A kind key as a name: `character` → "Character", `point-of-view` → "Point of view".
pub fn kind_name(kind: &str) -> String {
    let spaced = kind.replace('-', " ");
    let mut chars = spaced.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Up to two initials for an avatar: "Iris Vantongeren" → "IV".
pub fn initials(title: &str) -> String {
    title
        .split_whitespace()
        .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// The title to show for a page: "Untitled" when it has none.
pub fn shown_title(title: &str) -> String {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        "Untitled".to_owned()
    } else {
        trimmed.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::Status;

    use super::{count, initials, kind_name, next_status, shown_title, words};

    #[test]
    fn counts_group_thousands() {
        let cases = [
            (0, "0"),
            (999, "999"),
            (1_322, "1,322"),
            (1_234_567, "1,234,567"),
        ];
        for (number, text) in cases {
            assert_eq!(count(number), text, "{number}");
        }
        assert_eq!(words(1), "1 word", "singular");
        assert_eq!(words(4_210), "4,210 words", "plural");
    }

    #[test]
    fn status_cycles_back_to_idea() {
        let mut status = None;
        let mut seen = Vec::new();
        for _tap in 0..5 {
            let next = next_status(status);
            seen.push(next);
            status = Some(next);
        }
        let expected = [
            Status::Idea,
            Status::Draft,
            Status::Revised,
            Status::Final,
            Status::Idea,
        ];
        assert_eq!(seen, expected, "cycle");
    }

    #[test]
    fn names_and_initials() {
        assert_eq!(kind_name("character"), "Character", "builtin");
        assert_eq!(kind_name("point-of-view"), "Point of view", "dashes");
        assert_eq!(initials("Iris Vantongeren"), "IV", "two words");
        assert_eq!(initials("the Tithe tide"), "TT", "two of three");
        assert_eq!(initials("  "), "", "blank");
        assert_eq!(shown_title(" "), "Untitled", "untitled");
    }
}
