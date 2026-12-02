//! Checking words against every dictionary loaded and the words the user
//! taught it.

use std::collections::HashSet;
use std::ops::Range;
use std::sync::{PoisonError, RwLock};

use spellbook::Dictionary;

use crate::words::words;

/// How many corrections to offer for a word.
const SUGGESTIONS: usize = 5;

/// The dictionaries of every language checked, and the user's own words:
/// a word is right when any of them knows it, so text mixing languages
/// reads as written.
pub struct Speller {
    dictionaries: Vec<Dictionary>,
    /// Words the user added, lowercased.
    learned: RwLock<HashSet<String>>,
}

impl std::fmt::Debug for Speller {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Speller")
            .field("dictionaries", &self.dictionaries.len())
            .finish_non_exhaustive()
    }
}

impl Speller {
    /// A speller over `dictionaries` that also knows `learned`.
    pub(crate) fn new(dictionaries: Vec<Dictionary>, learned: HashSet<String>) -> Self {
        Self {
            dictionaries,
            learned: RwLock::new(learned),
        }
    }

    /// The byte ranges of the words of `text` no dictionary knows. The
    /// word ending at `typing_at`, the caret, is left alone: it may still
    /// be being typed.
    #[must_use]
    pub fn misspelled(&self, text: &str, typing_at: Option<usize>) -> Vec<Range<usize>> {
        let learned = self.learned.read().unwrap_or_else(PoisonError::into_inner);
        words(text)
            .filter(|(range, _)| Some(range.end) != typing_at)
            .filter(|(_, word)| !self.knows(word, &learned))
            .map(|(range, _)| range)
            .collect()
    }

    fn knows(&self, word: &str, learned: &HashSet<String>) -> bool {
        // Chats write acronyms in lower case ("ok", "tv"), which Hunspell
        // only takes as the dictionary spells them.
        let shouted = word.to_uppercase();
        learned.contains(&word.to_lowercase())
            || self
                .dictionaries
                .iter()
                .any(|dictionary| dictionary.check(word) || dictionary.check(&shouted))
    }

    /// A few corrections for `word`, taken in turn from each dictionary.
    /// Slow on a large dictionary: call it off the UI thread.
    #[must_use]
    pub fn suggest(&self, word: &str) -> Vec<String> {
        let lists: Vec<Vec<String>> = self
            .dictionaries
            .iter()
            .map(|dictionary| {
                let mut found = Vec::new();
                dictionary.suggest(word, &mut found);
                found
            })
            .collect();
        let mut merged: Vec<String> = Vec::new();
        for rank in 0..lists.iter().map(Vec::len).max().unwrap_or(0) {
            for list in &lists {
                if let Some(found) = list.get(rank)
                    && !merged.contains(found)
                {
                    merged.push(found.clone());
                }
            }
        }
        // Hunspell offers splitting a word first ("cine mma"); one word is
        // what was more likely meant.
        merged.sort_by_key(|found| found.contains(' '));
        merged.truncate(SUGGESTIONS);
        merged
    }

    /// Takes `word` as right from now on. Returns whether it was new.
    pub(crate) fn learn(&self, word: &str) -> bool {
        self.learned
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(word.to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dictionary(words: &[&str]) -> Dictionary {
        let dic = format!("{}\n{}\n", words.len(), words.join("\n"));
        Dictionary::new("SET UTF-8\nTRY esianrtolcdugmphbyfvkwz\n", &dic)
            .unwrap_or_else(|error| panic!("the test dictionary parses: {error}"))
    }

    fn speller() -> Speller {
        Speller::new(
            vec![
                dictionary(&["casa", "bom"]),
                dictionary(&["house", "good", "OK"]),
            ],
            HashSet::new(),
        )
    }

    #[test]
    fn a_word_any_language_knows_is_right() {
        let text = "casa good ok hause";
        let wrong: Vec<&str> = speller()
            .misspelled(text, None)
            .into_iter()
            .map(|range| &text[range])
            .collect();
        assert_eq!(wrong, ["hause"]);
    }

    #[test]
    fn leaves_the_word_being_typed_and_learns() {
        let speller = speller();
        let text = "casa hause";
        let none: [Range<usize>; 0] = [];
        assert_eq!(speller.misspelled(text, Some(text.len())), none);
        assert_eq!(
            speller.misspelled(text, None),
            vec![Range { start: 5, end: 10 }]
        );
        assert!(speller.learn("Hause"));
        assert_eq!(speller.misspelled(text, None), none);
    }

    #[test]
    fn suggests_from_every_dictionary() {
        let speller = speller();
        assert!(speller.suggest("hause").contains(&"house".to_owned()));
        assert!(speller.suggest("caza").contains(&"casa".to_owned()));
    }
}
