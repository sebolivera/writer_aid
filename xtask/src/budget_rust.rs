//! Counting suppressions in Rust sources, ignoring comments and string contents.

/// Suppression counts of one Rust source.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct RustCounts {
    /// `#[expect(..)]`, `#![expect(..)]` and `cfg_attr(.., expect(..))`.
    pub(crate) expect: usize,
    /// `#[allow(..)]`, `#![allow(..)]` and `cfg_attr(.., allow(..))`.
    pub(crate) allow: usize,
    /// `unsafe` blocks, functions, impls, traits and extern blocks.
    pub(crate) unsafe_code: usize,
}

#[derive(Clone, Copy)]
enum Mode {
    Code,
    Line,
    Block(usize),
    Str,
    Raw(usize),
}

type Step = (Mode, usize, bool);

fn raw_start(chars: &[char], at: usize) -> Option<Step> {
    let prev_ident = at
        .checked_sub(1)
        .and_then(|before| chars.get(before))
        .is_some_and(|prev| prev.is_alphanumeric() || *prev == '_');
    if prev_ident {
        return None;
    }
    let hashes = chars
        .iter()
        .skip(at.saturating_add(1))
        .take_while(|c| **c == '#')
        .count();
    let quote = chars.get(at.saturating_add(1).saturating_add(hashes));
    (quote == Some(&'"')).then_some((Mode::Raw(hashes), hashes.saturating_add(2), false))
}

fn char_literal(chars: &[char], at: usize) -> Option<Step> {
    let first = chars.get(at.saturating_add(1))?;
    if *first == '\\' {
        let close = chars
            .iter()
            .skip(at.saturating_add(3))
            .position(|c| *c == '\'')?;
        return Some((Mode::Code, close.saturating_add(4), false));
    }
    (chars.get(at.saturating_add(2)) == Some(&'\'')).then_some((Mode::Code, 3, false))
}

fn step_code(chars: &[char], at: usize, current: char) -> Step {
    let next = chars.get(at.saturating_add(1)).copied();
    match (current, next) {
        ('/', Some('/')) => (Mode::Line, 2, false),
        ('/', Some('*')) => (Mode::Block(1), 2, false),
        ('"', _) => (Mode::Str, 1, false),
        ('r', _) => raw_start(chars, at).unwrap_or((Mode::Code, 1, true)),
        ('\'', _) => char_literal(chars, at).unwrap_or((Mode::Code, 1, true)),
        _ => (Mode::Code, 1, true),
    }
}

const fn step_block(depth: usize, current: char, next: Option<char>) -> Step {
    match (current, next) {
        ('/', Some('*')) => (Mode::Block(depth.saturating_add(1)), 2, false),
        ('*', Some('/')) if depth <= 1 => (Mode::Code, 2, false),
        ('*', Some('/')) => (Mode::Block(depth.saturating_sub(1)), 2, false),
        _ => (Mode::Block(depth), 1, false),
    }
}

fn step_raw(chars: &[char], at: usize, hashes: usize) -> Step {
    let closes = chars.get(at) == Some(&'"')
        && chars
            .iter()
            .skip(at.saturating_add(1))
            .take(hashes)
            .filter(|c| **c == '#')
            .count()
            == hashes;
    if closes {
        (Mode::Code, hashes.saturating_add(1), false)
    } else {
        (Mode::Raw(hashes), 1, false)
    }
}

fn step(mode: Mode, chars: &[char], at: usize, current: char) -> Step {
    let next = chars.get(at.saturating_add(1)).copied();
    match mode {
        Mode::Code => step_code(chars, at, current),
        Mode::Line if current == '\n' => (Mode::Code, 1, true),
        Mode::Line => (Mode::Line, 1, false),
        Mode::Block(depth) => step_block(depth, current, next),
        Mode::Str if current == '\\' => (Mode::Str, 2, false),
        Mode::Str if current == '"' => (Mode::Code, 1, false),
        Mode::Str => (Mode::Str, 1, false),
        Mode::Raw(hashes) => step_raw(chars, at, hashes),
    }
}

/// Replaces comments and string contents with spaces, keeping newlines.
pub(crate) fn strip(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut mode = Mode::Code;
    let mut at = 0_usize;
    while let Some(&current) = chars.get(at) {
        let (next_mode, used, keep) = step(mode, &chars, at, current);
        if keep {
            out.push(current);
        } else {
            out.extend(
                chars
                    .iter()
                    .skip(at)
                    .take(used)
                    .map(|c| if *c == '\n' { '\n' } else { ' ' }),
            );
        }
        mode = next_mode;
        at = at.saturating_add(used.max(1));
    }
    out
}

fn attr_hits(rest: &str, name: &str) -> usize {
    let rest = rest.trim_start();
    if rest.starts_with(&format!("{name}(")) {
        return 1;
    }
    if rest.starts_with("cfg_attr(") {
        let body = rest.split(']').next().unwrap_or_default();
        return body.matches(&format!(" {name}(")).count()
            + body.matches(&format!(",{name}(")).count();
    }
    0
}

fn count_attr(text: &str, name: &str) -> usize {
    text.match_indices("#[")
        .chain(text.match_indices("#!["))
        .map(|(at, pattern)| {
            text.get(at.saturating_add(pattern.len())..)
                .map_or(0, |rest| attr_hits(rest, name))
        })
        .sum()
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn count_unsafe(text: &str) -> usize {
    text.match_indices("unsafe")
        .filter(|(at, word)| {
            let before = text.get(..*at).and_then(|head| head.chars().next_back());
            let after = text
                .get(at.saturating_add(word.len())..)
                .unwrap_or_default();
            let starts_ident = before.is_some_and(is_ident);
            let ends_ident = after.chars().next().is_some_and(is_ident);
            let tail = after.trim_start();
            !starts_ident
                && !ends_ident
                && ["{", "fn", "impl", "trait", "extern"]
                    .iter()
                    .any(|kw| tail.starts_with(kw))
        })
        .count()
}

/// Counts the suppressions in a Rust source.
pub(crate) fn count(source: &str) -> RustCounts {
    let text = strip(source);
    RustCounts {
        expect: count_attr(&text, "expect"),
        allow: count_attr(&text, "allow"),
        unsafe_code: count_unsafe(&text),
    }
}

#[cfg(test)]
mod tests {
    use super::{RustCounts, count, strip};

    #[test]
    fn counts_attributes_and_unsafe() {
        let src = "#![allow(a)]\n#[expect(b, reason = \"x\")]\n#[cfg_attr(test, allow(c))]\nunsafe fn f() {}\nfn g() { unsafe { } }\n";
        assert_eq!(
            count(src),
            RustCounts {
                expect: 1,
                allow: 2,
                unsafe_code: 2
            },
            "all counted"
        );
    }

    #[test]
    fn ignores_comments_and_strings() {
        let src = "// #[allow(a)]\n/* unsafe { } */\nconst S: &str = \"#[expect(x)]\";\nconst R: &str = r#\"unsafe fn\"#;\nconst C: char = '\"';\n#![forbid(unsafe_code)]\n";
        assert_eq!(count(src), RustCounts::default(), "nothing counted");
    }

    #[test]
    fn strip_keeps_newlines() {
        assert_eq!(strip("a // b\nc"), "a     \nc", "line comment blanked");
    }
}
