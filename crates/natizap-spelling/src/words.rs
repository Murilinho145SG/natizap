//! The words of a text worth checking: not links, addresses, mentions,
//! numbers or acronyms, which no dictionary holds.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation as _;

/// Each word of `text` to check, with its byte range.
pub(crate) fn words(text: &str) -> impl Iterator<Item = (Range<usize>, &str)> {
    let skipped = skipped_spans(text);
    text.split_word_bound_indices()
        .map(|(start, word)| (start..start + word.len(), word))
        .filter(move |(range, word)| {
            worth_checking(word) && !skipped.iter().any(|span| span.contains(&range.start))
        })
}

/// Whether `word` is one a dictionary could hold: letters, more than one,
/// and not all capitals.
fn worth_checking(word: &str) -> bool {
    let letters = word.chars().filter(|c| c.is_alphabetic()).count();
    letters > 1
        && !word.chars().any(|c| c.is_numeric() || c == '_')
        && word.chars().any(char::is_lowercase)
}

/// The stretches of `text` that are links, email addresses, mentions or
/// paths: whole whitespace-separated chunks, left unchecked.
fn skipped_spans(text: &str) -> Vec<Range<usize>> {
    let mut spans = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(at),
            (true, Some(from)) => {
                let chunk = &text[from..at];
                if chunk.contains("://")
                    || chunk.starts_with("www.")
                    || chunk.contains('@')
                    || chunk.contains('/')
                {
                    spans.push(from..at);
                }
                start = None;
            }
            _ => {}
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checked(text: &str) -> Vec<&str> {
        words(text).map(|(_, word)| word).collect()
    }

    #[test]
    fn checks_words_and_leaves_links_mentions_numbers_and_acronyms() {
        assert_eq!(
            checked("Oi @Ana, viu https://exemplo.com/x e a@b.com? NASA 2x ok don't"),
            ["Oi", "viu", "ok", "don't"]
        );
    }

    #[test]
    fn ranges_point_at_the_words() {
        let text = "é *muito* bom";
        let ranges: Vec<&str> = words(text).map(|(range, _)| &text[range]).collect();
        assert_eq!(ranges, ["muito", "bom"]);
    }
}
