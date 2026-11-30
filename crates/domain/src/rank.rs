//! Fractional ranks: sibling order stored on each child, so a move rewrites one file.

use core::iter;

use serde::{Deserialize, Serialize};

/// Rank digits in ascending order: a rank is a fraction below one, written in base 62.
const DIGITS: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const BASE: usize = DIGITS.len();
const TOP: usize = BASE - 1;

/// Position of a page among its siblings. Ranks compare as plain byte strings.
///
/// Digits come from `0-9A-Za-z` (ASCII order). A rank never ends with `0`,
/// so a new rank always fits between any two distinct ranks.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rank(String);

/// Why a text is not a valid [`Rank`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a rank is a non-empty string of 0-9A-Za-z that does not end with 0")]
pub struct RankError;

impl Rank {
    /// Rank for the first child of an empty parent.
    pub fn initial() -> Self {
        Self::from_digits(&[BASE / 2])
    }

    /// A rank strictly between `low` and `high`; `None` means open-ended.
    ///
    /// Callers pass siblings in order (`low < high`). If they are equal or
    /// reversed, the result sorts right after `low`.
    pub fn between(low: Option<&Self>, high: Option<&Self>) -> Self {
        let digits = match (low, high) {
            (None, None) => vec![BASE / 2],
            (None, Some(high)) => before(&high.digits()),
            (Some(low), Some(high)) if low < high => midpoint(&low.digits(), Some(&high.digits())),
            (Some(low), _) => after(&low.digits()),
        };
        Self::from_digits(&digits)
    }

    /// Validates a stored rank.
    ///
    /// # Errors
    /// Returns [`RankError`] if the text is not a valid rank.
    pub fn parse(text: &str) -> Result<Self, RankError> {
        let known = text.bytes().all(|byte| DIGITS.contains(&byte));
        let ends_well = text.bytes().next_back().is_some_and(|byte| byte != b'0');
        if known && ends_well {
            Ok(Self(text.to_owned()))
        } else {
            Err(RankError)
        }
    }

    /// The rank as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn digits(&self) -> Vec<usize> {
        self.0
            .bytes()
            .filter_map(|byte| DIGITS.iter().position(|digit| *digit == byte))
            .collect()
    }

    fn from_digits(digits: &[usize]) -> Self {
        Self(
            digits
                .iter()
                .filter_map(|digit| DIGITS.get(*digit))
                .map(|byte| char::from(*byte))
                .collect(),
        )
    }
}

/// Digits strictly between `low` (empty means zero) and `high` (`None` means one).
///
/// Expects `low < high`, neither ending with a zero digit; the result never does either.
fn midpoint(low: &[usize], high: Option<&[usize]>) -> Vec<usize> {
    if let Some(high) = high {
        let shared = high
            .iter()
            .zip(low.iter().chain(iter::repeat(&0)))
            .take_while(|(h, l)| h == l)
            .count();
        if let Some((prefix, high_rest)) = high.split_at_checked(shared).filter(|_| shared > 0) {
            let mut digits = prefix.to_vec();
            digits.extend(midpoint(
                low.get(shared..).unwrap_or_default(),
                Some(high_rest),
            ));
            return digits;
        }
    }
    let first_low = low.first().copied().unwrap_or(0);
    let first_high = high.and_then(<[usize]>::first).copied().unwrap_or(BASE);
    if first_high > first_low + 1 {
        vec![(first_low + first_high).div_ceil(2)]
    } else if let Some(first) = high
        .filter(|high| high.len() > 1)
        .and_then(<[usize]>::first)
    {
        vec![*first]
    } else {
        let mut digits = vec![first_low];
        digits.extend(midpoint(low.get(1..).unwrap_or_default(), None));
        digits
    }
}

/// The shortest digits above `low`: the first digit that can grow, grown by one.
fn after(low: &[usize]) -> Vec<usize> {
    let Some(index) = low.iter().position(|digit| *digit < TOP) else {
        return midpoint(low, None);
    };
    let mut digits = low.get(..=index).unwrap_or_default().to_vec();
    if let Some(last) = digits.last_mut() {
        *last += 1;
    }
    digits
}

/// The shortest digits below `high`: the first digit above one, shrunk by one.
fn before(high: &[usize]) -> Vec<usize> {
    let Some(index) = high.iter().position(|digit| *digit > 1) else {
        return midpoint(&[], Some(high));
    };
    let mut digits = high.get(..=index).unwrap_or_default().to_vec();
    if let Some(last) = digits.last_mut() {
        *last -= 1;
    }
    digits
}

impl TryFrom<String> for Rank {
    type Error = RankError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text)
    }
}

impl From<Rank> for String {
    fn from(rank: Rank) -> Self {
        rank.0
    }
}

#[cfg(test)]
mod tests;
