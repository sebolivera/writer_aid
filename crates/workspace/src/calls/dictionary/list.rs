//! The text of a dictionary page: a header, then one line per word with the time it was
//! added, and a line with the time of the last Clear. Copies merge without a Clear undone.

use std::collections::BTreeMap;

use wa_domain::Timestamp;

/// First paragraph of the page; the list follows after a blank line.
const HEADER: &str = "Words added to the spelling dictionary, one per line with the time \
it was added. Writer Aid keeps this page hidden. Please keep it.";
/// Starts the line holding the time of the last Clear; a word never starts with a tab.
const CLEARED: &str = "\tcleared\t";

/// The words of one dictionary page, or of all of them merged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct WordList {
    /// When the list was last cleared (milliseconds; 0 if never).
    pub cleared: i64,
    /// Each word and when it was added (milliseconds; 0 if unknown).
    pub words: BTreeMap<String, i64>,
}

impl WordList {
    /// Reads a page body; lines it does not understand are skipped.
    pub(crate) fn parse(body: &str) -> Self {
        let mut list = Self::default();
        let rest = body.split_once("\n\n").map_or("", |(_, rest)| rest);
        for line in rest.lines() {
            if let Some(time) = line.strip_prefix(CLEARED) {
                list.cleared = list.cleared.max(time.trim().parse().unwrap_or(0));
                continue;
            }
            let (word, added) = line.split_once('\t').unwrap_or((line, "0"));
            let word = word.trim();
            if !word.is_empty() {
                list.note(word, added.trim().parse().unwrap_or(0));
            }
        }
        list.forget_cleared();
        list
    }

    /// The page body holding this list.
    pub(crate) fn body(&self) -> String {
        let mut lines = vec![format!("{HEADER}\n\n{CLEARED}{}", self.cleared)];
        lines.extend(
            self.words
                .iter()
                .map(|(word, added)| format!("{word}\t{added}")),
        );
        lines.join("\n")
    }

    /// Folds `other` in: the newest Clear wins, and only words added after it stay.
    pub(crate) fn merge(&mut self, other: &Self) {
        self.cleared = self.cleared.max(other.cleared);
        for (word, &added) in &other.words {
            self.note(word, added);
        }
        self.forget_cleared();
    }

    /// Adds `word` at `now`, or later than the last Clear if the clock is behind it.
    pub(crate) fn add(&mut self, word: &str, now: Timestamp) {
        let added = now.millis().max(self.cleared.saturating_add(1));
        self.words.insert(word.to_owned(), added);
    }

    /// Empties the list at `now`, or later than the last Clear if the clock is behind it.
    pub(crate) fn clear(&mut self, now: Timestamp) {
        self.cleared = now.millis().max(self.cleared.saturating_add(1));
        self.words.clear();
    }

    /// The words, sorted.
    pub(crate) fn sorted(&self) -> Vec<String> {
        self.words.keys().cloned().collect()
    }

    fn note(&mut self, word: &str, added: i64) {
        let entry = self.words.entry(word.to_owned()).or_insert(added);
        *entry = (*entry).max(added);
    }

    fn forget_cleared(&mut self) {
        let cleared = self.cleared;
        self.words
            .retain(|_, added| cleared == 0 || *added > cleared);
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::Timestamp;

    use super::WordList;

    fn at(millis: i64) -> Timestamp {
        Timestamp::from_millis(millis)
    }

    #[test]
    fn the_body_round_trips_and_ignores_what_it_does_not_know() {
        let mut list = WordList::default();
        list.add("a’b", at(5));
        list.add("Zoë", at(7));
        assert_eq!(WordList::parse(&list.body()), list);
        assert_eq!(WordList::parse("just a header"), WordList::default());
        let old = WordList::parse("header\n\nIris\nMaren\n");
        assert_eq!(old.sorted(), ["Iris", "Maren"], "a list without times");
    }

    #[test]
    fn a_stale_copy_never_brings_cleared_words_back() {
        let mut stale = WordList::default();
        stale.add("Old", at(10));
        let mut cleared = stale.clone();
        cleared.clear(at(20));
        stale.add("New", at(30));
        let mut merged = WordList::parse(&cleared.body());
        merged.merge(&WordList::parse(&stale.body()));
        assert_eq!(
            merged.sorted(),
            ["New"],
            "only the word added after the clear"
        );
        assert_eq!(merged.cleared, 20);
    }

    #[test]
    fn the_newest_of_two_clears_wins_and_a_slow_clock_still_moves_on() {
        let mut list = WordList::default();
        list.add("Iris", at(10));
        list.clear(at(20));
        list.add("Maren", at(15));
        assert_eq!(
            list.sorted(),
            ["Maren"],
            "added after the clear, despite the clock"
        );
        list.clear(at(5));
        assert!(list.words.is_empty());
        assert!(list.cleared > 20, "a second clear is newer than the first");
    }
}
