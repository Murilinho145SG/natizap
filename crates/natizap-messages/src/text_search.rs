//! Matching a search in text: whether it is there, and where, telling
//! capitals apart only when asked.

use std::ops::Range;

/// Whether a search tells capitals from small letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Case {
    Sensitive,
    Insensitive,
}

impl Case {
    /// Whether `text` holds `query` under this rule.
    pub(crate) fn finds(self, text: &str, query: &str) -> bool {
        !occurrences(text, query, self).is_empty()
    }
}

/// What kind of message a search looks among.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Kind {
    #[default]
    Any,
    /// Photos and videos.
    Media,
    Documents,
    /// Messages holding a link.
    Links,
}

impl Kind {
    pub(crate) const ALL: [Self; 4] = [Self::Any, Self::Media, Self::Documents, Self::Links];

    /// How the search's chips name it.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Any => "All",
            Self::Media => "Photos",
            Self::Documents => "Documents",
            Self::Links => "Links",
        }
    }

    /// The SQL test that keeps messages of this kind.
    pub(crate) fn sql(self) -> &'static str {
        match self {
            Self::Any => "1",
            Self::Media => "messages.kind IN ('Photo', 'Video')",
            Self::Documents => "messages.kind = 'Document'",
            Self::Links => "(messages.link_url IS NOT NULL OR instr(messages.text, 'http') > 0)",
        }
    }
}

/// `text` in small letters without accents: what the photos' text is kept
/// and looked up as, since the models reading it know no accents.
pub(crate) fn folded(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// `ch` as a search that ignores capitals looks for it, or `None` for a
/// mark it skips. Arabic is mostly written without its vowel marks, and
/// with hamza and other letters spelled more than one way, so "احمد" finds
/// "أحمد" and "غدا" finds "غدًا", as search does on the phone.
fn loose(ch: char) -> Option<char> {
    match ch {
        // Harakat, tanwin, shadda, sukun, the dagger alif, Quranic marks
        // and the tatweel that only stretches a word.
        '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{06D6}'..='\u{06ED}' | '\u{0640}' => None,
        'أ' | 'إ' | 'آ' | 'ٱ' => Some('ا'),
        'ة' => Some('ه'),
        'ى' | 'ئ' => Some('ي'),
        'ؤ' => Some('و'),
        other => Some(other),
    }
}

/// `text` as a search that ignores capitals compares it: in small letters,
/// Arabic loosened (see [`loose`]). The store looks messages up by it.
pub(crate) fn loosened(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter_map(loose)
        .collect()
}

/// Whether `text` holds Arabic letters or their marks, which an index
/// matching letters exactly would miss when the marks or the spelling
/// differ. Digits and punctuation are written one way only.
pub(crate) fn needs_loosening(text: &str) -> bool {
    text.chars().any(|ch| {
        matches!(ch, '\u{0600}'..='\u{06FF}') && (ch.is_alphabetic() || loose(ch) != Some(ch))
    })
}

/// Where `query` is in `text`, as byte ranges of `text`, left to right
/// and not overlapping.
pub(crate) fn occurrences(text: &str, query: &str, case: Case) -> Vec<Range<usize>> {
    if query.is_empty() {
        return Vec::new();
    }
    match case {
        Case::Sensitive => text
            .match_indices(query)
            .map(|(start, found)| start..start + found.len())
            .collect(),
        Case::Insensitive => {
            // Lowering can change a letter's length (İ, ẞ), so each byte
            // of the lowered text remembers the letter it came from; a
            // skipped mark joins the letter before it.
            let mut lowered = String::with_capacity(text.len());
            let mut origin: Vec<Range<usize>> = Vec::with_capacity(text.len());
            for (start, ch) in text.char_indices() {
                let end = start + ch.len_utf8();
                let letter = start..end;
                for low in ch.to_lowercase() {
                    match loose(low) {
                        Some(kept) => {
                            lowered.push(kept);
                            origin.extend(std::iter::repeat_n(letter.clone(), kept.len_utf8()));
                        }
                        None => {
                            if let Some(before) = origin.last().map(|last| last.start) {
                                for each in origin.iter_mut().rev() {
                                    if each.start != before {
                                        break;
                                    }
                                    each.end = end;
                                }
                            }
                        }
                    }
                }
            }
            let query = loosened(query);
            if query.is_empty() {
                return Vec::new();
            }
            lowered
                .match_indices(&query)
                .filter_map(|(start, found)| {
                    let first = origin.get(start)?;
                    let last = origin.get(start + found.len() - 1)?;
                    Some(first.start..last.end)
                })
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_occurrence_where_it_is() {
        let text = "Não, NÃO e não";
        assert_eq!(
            occurrences(text, "não", Case::Insensitive)
                .into_iter()
                .map(|range| &text[range])
                .collect::<Vec<_>>(),
            ["Não", "NÃO", "não"]
        );
        assert_eq!(occurrences(text, "não", Case::Sensitive).len(), 1);
        assert_eq!(
            occurrences(text, "", Case::Insensitive),
            Vec::<Range<usize>>::new()
        );
    }

    #[test]
    fn maps_letters_whose_lowered_form_grows_back_to_the_text() {
        // İ lowers to two characters.
        let text = "aİb";
        let found = occurrences(text, "b", Case::Insensitive);
        assert_eq!(
            found.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(),
            ["b"]
        );
        assert!(Case::Insensitive.finds(text, "İ"));
    }

    #[test]
    fn finds_arabic_written_with_or_without_its_marks() {
        let text = "سنلتقي غدًا مع أحمد في المكتبة";
        let found = |query| {
            occurrences(text, query, Case::Insensitive)
                .into_iter()
                .map(|range| &text[range])
                .collect::<Vec<_>>()
        };
        assert_eq!(found("غدا"), ["غدًا"]);
        assert_eq!(found("احمد"), ["أحمد"]);
        assert_eq!(found("المكتبه"), ["المكتبة"]);
        assert_eq!(found("ًً"), Vec::<&str>::new());
        assert_eq!(
            occurrences(text, "غدا", Case::Sensitive),
            Vec::<Range<usize>>::new()
        );
        assert_eq!(loosened("أحمـــد"), "احمد");
    }
}
