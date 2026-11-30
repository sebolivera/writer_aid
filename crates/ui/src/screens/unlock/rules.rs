//! The pure rules of the unlock screen: passphrase strength and reading recovery words.

/// The passphrase rule: at least this many words…
const MIN_WORDS: usize = 4;
/// …or at least this many characters.
const MIN_CHARS: usize = 16;
/// Words in a recovery phrase.
pub const PHRASE_WORDS: usize = 24;

/// How a passphrase measures up to the rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    /// Nothing typed yet.
    Empty,
    /// Not yet: this many more words, or this many more characters.
    Short {
        /// Words still missing.
        words: usize,
        /// Characters still missing.
        chars: usize,
    },
    /// Meets the rule.
    Enough,
}

/// Measures a passphrase: at least 4 words or 16 characters.
pub fn strength(passphrase: &str) -> Strength {
    let trimmed = passphrase.trim();
    let words = trimmed.split_whitespace().count();
    let chars = trimmed.chars().count();
    if chars == 0 {
        Strength::Empty
    } else if words >= MIN_WORDS || chars >= MIN_CHARS {
        Strength::Enough
    } else {
        Strength::Short {
            words: MIN_WORDS.saturating_sub(words),
            chars: MIN_CHARS.saturating_sub(chars),
        }
    }
}

/// The live hint under the passphrase field.
pub fn hint(strength: Strength) -> String {
    match strength {
        Strength::Empty => {
            "At least 4 words or 16 characters. A short sentence works well.".to_owned()
        },
        Strength::Short { words, chars } => format!(
            "{words} more {} or {chars} more {} to go.",
            plural(words, "word"),
            plural(chars, "character"),
        ),
        Strength::Enough => "That works. Keep it somewhere safe, too.".to_owned(),
    }
}

fn plural(count: usize, noun: &str) -> String {
    if count == 1 {
        noun.to_owned()
    } else {
        format!("{noun}s")
    }
}

/// The words of a typed or pasted recovery phrase, lower case, numbering dropped
/// ("1. anchor 2. basket" and "anchor, basket" both give `["anchor", "basket"]`).
pub fn recovery_words(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .map(|token| token.trim_matches(|c: char| !c.is_alphabetic()))
        .filter(|token| !token.is_empty())
        .map(str::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Strength, hint, recovery_words, strength};

    #[test]
    fn four_words_or_sixteen_characters() {
        assert_eq!(strength("   "), Strength::Empty, "blank");
        assert_eq!(
            strength("tide salt rope"),
            Strength::Short { words: 1, chars: 2 },
            "short"
        );
        assert_eq!(
            strength("tide salt rope fog"),
            Strength::Enough,
            "four words"
        );
        assert_eq!(
            strength("lighthouse-keeper"),
            Strength::Enough,
            "sixteen characters"
        );
    }

    #[test]
    fn hints_count_down() {
        assert_eq!(
            hint(strength("a b c")),
            "1 more word or 11 more characters to go.",
            "singular"
        );
        assert!(
            hint(Strength::Empty).starts_with("At least 4 words"),
            "empty"
        );
    }

    #[test]
    fn words_are_read_from_any_layout() {
        let pasted = "1. Anchor 2.basket\n3) candle, drift;  ember";
        assert_eq!(
            recovery_words(pasted),
            ["anchor", "basket", "candle", "drift", "ember"],
            "words"
        );
        assert!(recovery_words("12 13 14").is_empty(), "numbers only");
    }
}
