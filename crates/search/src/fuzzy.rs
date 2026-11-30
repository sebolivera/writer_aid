//! Scoring of one query against one title: exact, prefix, substring, then subsequence.

use crate::norm::{Norm, to_u32};

const BASE: i32 = 10;
const WORD_START: i32 = 15;
const CONSECUTIVE: i32 = 12;

type Cell = Option<(i32, usize)>;

fn word_start(text: &[char], at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|prev| text.get(prev))
        .is_none_or(|c| !c.is_alphanumeric())
}

fn find(text: &[char], query: &[char]) -> Option<usize> {
    let mut first = None;
    for (at, window) in text.windows(query.len()).enumerate() {
        if window == query {
            if word_start(text, at) {
                return Some(at);
            }
            first.get_or_insert(at);
        }
    }
    first
}

fn is_subsequence(query: &[char], text: &[char]) -> bool {
    let mut rest = text.iter();
    query.iter().all(|q| rest.any(|t| t == q))
}

const fn better(a: Cell, b: Cell) -> Cell {
    match (a, b) {
        (Some(x), Some(y)) => Some(if y.0 > x.0 { y } else { x }),
        (x, None) => x,
        (None, y) => y,
    }
}

fn score_at(prev: &[Cell], k: usize, bonus: i32) -> Cell {
    prev.get(k)
        .copied()
        .flatten()
        .map(|(s, _)| (s.saturating_add(bonus), k))
}

fn fill_row(prev: Option<&[Cell]>, qc: char, text: &[char]) -> Vec<Cell> {
    let mut far: Cell = None;
    let mut row = Vec::with_capacity(text.len());
    for (j, &tc) in text.iter().enumerate() {
        let here = BASE + if word_start(text, j) { WORD_START } else { 0 };
        if let (Some(p), Some(k)) = (prev, j.checked_sub(2)) {
            far = better(far, score_at(p, k, 0));
        }
        let best = match prev {
            _ if tc != qc => None,
            None => Some((0, 0)),
            Some(p) => {
                if let Some(k) = j.checked_sub(2) {
                    far = better(far, score_at(p, k, 0));
                }
                better(
                    far,
                    j.checked_sub(1).and_then(|k| score_at(p, k, CONSECUTIVE)),
                )
            },
        };
        row.push(best.map(|(s, k)| (s.saturating_add(here), k)));
    }
    row
}

fn subsequence(query: &[char], text: &[char]) -> Option<(i32, Vec<usize>)> {
    if !is_subsequence(query, text) {
        return None;
    }
    let mut rows: Vec<Vec<Cell>> = Vec::with_capacity(query.len());
    for &qc in query {
        let row = fill_row(rows.last().map(Vec::as_slice), qc, text);
        rows.push(row);
    }
    let (mut at, (total, _)) = rows
        .last()?
        .iter()
        .enumerate()
        .filter_map(|(j, c)| c.map(|c| (j, c)))
        .fold(None, |acc: Option<(usize, (i32, usize))>, cur| match acc {
            Some(a) if a.1.0 >= cur.1.0 => Some(a),
            _ => Some(cur),
        })?;
    let mut positions = Vec::with_capacity(rows.len());
    for row in rows.iter().rev() {
        positions.push(at);
        at = row.get(at).copied().flatten()?.1;
    }
    positions.reverse();
    Some((total, positions))
}

/// Score and matched positions (indices into `text.chars`), or `None` when no match.
pub(crate) fn score(query: &Norm, text: &Norm) -> Option<(u32, Vec<usize>)> {
    let (q, t) = (query.chars.as_slice(), text.chars.as_slice());
    if q.is_empty() {
        return None;
    }
    let short = 100_u32.saturating_sub(to_u32(t.len())) / 10;
    if q == t {
        return Some((1000 + short, (0..t.len()).collect()));
    }
    if let Some(at) = find(t, q) {
        let tier = match (at, word_start(t, at)) {
            (0, _) => 800,
            (_, true) => 700,
            (_, false) => 600,
        };
        return Some((tier + short, (at..at.saturating_add(q.len())).collect()));
    }
    let (total, positions) = subsequence(q, t)?;
    let fuzzy = 100 + u32::try_from(total.clamp(0, 350)).unwrap_or(0);
    Some((fuzzy + short, positions))
}
