//! Reading a body line by line into runs of capitalised words.

use super::stop::is_stop;
use crate::links::{Link, find_links};
use crate::mentions::{ELISIONS, is_word};

/// Where a harvested name was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    /// Index of the body, in the list given.
    pub body: usize,
    /// Byte offset of the name.
    pub start: usize,
    /// Byte offset just after it.
    pub end: usize,
    /// Whether it starts a sentence.
    pub initial: bool,
}

/// Characters that end a sentence.
const ENDS: [char; 6] = ['.', '!', '?', '…', ':', ';'];
/// Apostrophes.
const APOSTROPHES: [char; 2] = ['\'', '’'];

/// The run being read: word spans and whether its first word starts a sentence.
struct Run<'a, F> {
    body: &'a str,
    index: usize,
    max: usize,
    words: Vec<(usize, usize)>,
    initial: bool,
    on: F,
}

/// Calls `on` with each name in `body` (number `index`) and where it was found.
pub(super) fn runs(body: &str, index: usize, max: usize, on: impl FnMut(&str, Found)) {
    let links = find_links(body);
    let mut run = Run {
        body,
        index,
        max,
        words: Vec::new(),
        initial: false,
        on,
    };
    let mut offset = 0;
    for line in body.split('\n') {
        if !line.trim_start().starts_with('#') {
            line_runs(&mut run, &links, offset, offset + line.len());
        }
        offset += line.len() + 1;
    }
}

/// Reads the line `from..to` of the body.
fn line_runs<F: FnMut(&str, Found)>(run: &mut Run<'_, F>, links: &[Link], from: usize, to: usize) {
    let mut sentence = true;
    let mut at = from;
    let mut next_link = links.partition_point(|link| link.start < from);
    while let Some(c) = run.body.get(at..to).and_then(|rest| rest.chars().next()) {
        if let Some(link) = links.get(next_link).filter(|link| link.start == at) {
            flush(run);
            next_link += 1;
            sentence = false;
            at = link.end;
        } else if is_word(c) {
            let end = word_end(run.body, at, to);
            take_word(run, at, end, sentence);
            sentence = false;
            at = end;
        } else {
            if !c.is_whitespace() {
                flush(run);
                sentence |= ENDS.contains(&c);
            }
            at += c.len_utf8();
        }
    }
    flush(run);
}

/// End of the word starting at `start`: letters and digits, joined by apostrophes or hyphens.
fn word_end(body: &str, start: usize, to: usize) -> usize {
    let rest = body.get(start..to).unwrap_or_default();
    let mut end = 0;
    let mut chars = rest.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let joins = matches!(c, '\'' | '’' | '-') && chars.peek().is_some_and(|&(_, n)| is_word(n));
        if !is_word(c) && !joins {
            break;
        }
        end = at + c.len_utf8();
    }
    start + end
}

/// Adds the word `start..end` to the run, or ends the run if it is not capitalised.
fn take_word<F: FnMut(&str, Found)>(
    run: &mut Run<'_, F>,
    start: usize,
    end: usize,
    sentence: bool,
) {
    let word = run.body.get(start..end).unwrap_or_default();
    let (start, word, initial) = match word.split_once(APOSTROPHES) {
        Some((elided, rest)) if ELISIONS.contains(&elided.to_lowercase().as_str()) => {
            let capital = elided.chars().next().is_some_and(char::is_uppercase);
            (end - rest.len(), rest, sentence && capital)
        },
        _ => (start, word, sentence),
    };
    let (bare, cut) = match word.split_once(APOSTROPHES) {
        Some((bare, _)) => (bare, true),
        None => (word, false),
    };
    if !capitalised(bare) {
        flush(run);
        return;
    }
    if run.words.is_empty() {
        run.initial = initial;
    }
    run.words.push((start, start + bare.len()));
    if cut {
        flush(run);
    }
}

/// Starts with a capital, and is not all capitals (`TK`, `NO`).
fn capitalised(word: &str) -> bool {
    let mut chars = word.chars();
    let first = chars.next().is_some_and(char::is_uppercase);
    first && (word.chars().count() == 1 || chars.any(char::is_lowercase))
}

/// Hands the run over without its outer stop words, unless it is too long.
fn flush<F: FnMut(&str, Found)>(run: &mut Run<'_, F>) {
    let body = run.body;
    let text = |&(start, end): &(usize, usize)| body.get(start..end).unwrap_or_default();
    let mut words = core::mem::take(&mut run.words);
    let mut initial = run.initial;
    while words
        .first()
        .is_some_and(|word| is_stop(&text(word).to_lowercase()))
    {
        words.remove(0);
        initial = false;
    }
    while words
        .last()
        .is_some_and(|word| is_stop(&text(word).to_lowercase()))
    {
        words.pop();
    }
    let (Some(first), Some(last)) = (words.first(), words.last()) else {
        return;
    };
    if words.len() > run.max {
        return;
    }
    let name = words.iter().map(text).collect::<Vec<_>>().join(" ");
    let found = Found {
        body: run.index,
        start: first.0,
        end: last.1,
        initial,
    };
    (run.on)(&name, found);
}
