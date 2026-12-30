//! Alert words: words and phrases that make a message notify even in a
//! muted or archived chat, found whatever their case and accents and only
//! as whole words, so "urgente" is not found in "urgentemente".

use std::ops::Range;

/// The words and phrases the user wants to hear about anywhere.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlertWords {
    /// As the user wrote them, in the order they were added.
    words: Vec<String>,
    /// Whether they get through Do Not Disturb too.
    through_focus: bool,
}

impl AlertWords {
    /// The words and phrases, as the user wrote them.
    #[must_use]
    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// Whether a message with one of them notifies while Do Not Disturb
    /// holds.
    #[must_use]
    pub fn through_focus(&self) -> bool {
        self.through_focus
    }

    /// Lets the words through Do Not Disturb, or not.
    pub fn set_through_focus(&mut self, through: bool) {
        self.through_focus = through;
    }

    /// Adds `word`, a word or a phrase. Returns whether it was added: not
    /// when it has no letters or digits, or is already there as written
    /// some other way.
    pub fn add(&mut self, word: &str) -> bool {
        let word = word.split_whitespace().collect::<Vec<_>>().join(" ");
        let key = tokens(&word);
        if key.is_empty() || self.words.iter().any(|known| tokens(known) == key) {
            return false;
        }
        self.words.push(word);
        true
    }

    /// Takes `word` away.
    pub fn remove(&mut self, word: &str) {
        self.words.retain(|known| known != word);
    }

    /// The first of the words, as the user wrote it, that `text` holds.
    pub(crate) fn found(&self, text: &str) -> Option<&str> {
        let text = tokens(text);
        self.words
            .iter()
            .find(|word| {
                let word = tokens(word);
                !word.is_empty() && text.windows(word.len()).any(|window| window == word)
            })
            .map(String::as_str)
    }

    /// Reads them from the notification settings file's `text`, skipping
    /// what is not theirs.
    pub(crate) fn parse(text: &str) -> Self {
        let mut words = Self::default();
        for (key, value) in text
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.trim(), value.trim()))
        {
            match key {
                ALERT_WORD => {
                    words.add(value);
                }
                THROUGH_FOCUS => words.through_focus = value == "on",
                _ => {}
            }
        }
        words
    }

    /// Their lines in the notification settings file.
    pub(crate) fn format(&self) -> String {
        let through = if self.through_focus { "on" } else { "off" };
        std::iter::once(format!("{THROUGH_FOCUS}={through}\n"))
            .chain(
                self.words
                    .iter()
                    .map(|word| format!("{ALERT_WORD}={word}\n")),
            )
            .collect()
    }
}

/// The key of each word's line in the settings file.
const ALERT_WORD: &str = "alert_word";
/// The key of the line saying whether they get through Do Not Disturb.
const THROUGH_FOCUS: &str = "alerts_through_focus";

/// `text`'s words in small letters without accents.
fn tokens(text: &str) -> Vec<String> {
    placed(text).into_iter().map(|(_, token)| token).collect()
}

/// `text`'s words, as [`tokens`] gives them, each with where it is.
fn placed(text: &str) -> Vec<(Range<usize>, String)> {
    let mut words: Vec<(Range<usize>, String)> = Vec::new();
    for (at, c) in text.char_indices().filter(|(_, c)| c.is_alphanumeric()) {
        let end = at + c.len_utf8();
        let letters = c.to_lowercase().map(plain);
        match words.last_mut() {
            Some((range, token)) if range.end == at => {
                range.end = end;
                token.extend(letters);
            }
            _ => words.push((at..end, letters.collect())),
        }
    }
    words
}

/// Where `text` holds `word`, a word or a phrase, as [`AlertWords::found`]
/// finds it.
pub(crate) fn occurrences(word: &str, text: &str) -> Vec<Range<usize>> {
    let word = tokens(word);
    if word.is_empty() {
        return Vec::new();
    }
    placed(text)
        .windows(word.len())
        .filter(|window| window.iter().map(|(_, token)| token).eq(&word))
        .filter_map(|window| Some(window.first()?.0.start..window.last()?.0.end))
        .collect()
}

/// `c` without its accent, for the letters Portuguese and Spanish use.
fn plain(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    }
}

#[cfg(test)]
mod tests {
    use super::{AlertWords, occurrences};

    fn words(list: &[&str]) -> AlertWords {
        let mut words = AlertWords::default();
        for word in list {
            words.add(word);
        }
        words
    }

    #[test]
    fn finds_words_whatever_their_case_and_accents() {
        let words = words(&["joão", "URGENTE"]);
        assert_eq!(words.found("Oi Joao, tudo bem?"), Some("joão"));
        assert_eq!(words.found("é urgente!"), Some("URGENTE"));
        assert_eq!(words.found("@João vem cá"), Some("joão"));
    }

    #[test]
    fn finds_only_whole_words() {
        let words = words(&["urgente", "ana"]);
        assert_eq!(words.found("resolve urgentemente"), None);
        assert_eq!(words.found("a banana"), None);
        assert_eq!(words.found("Ana."), Some("ana"));
    }

    #[test]
    fn finds_phrases_as_a_run_of_words() {
        let words = words(&["reunião  amanhã"]);
        assert_eq!(words.words(), ["reunião amanhã"]);
        assert_eq!(
            words.found("A REUNIAO, amanha às 10"),
            Some("reunião amanhã")
        );
        assert_eq!(words.found("amanhã tem reunião"), None);
    }

    #[test]
    fn says_where_a_word_or_phrase_is() {
        let text = "Ação: a REUNIÃO,  amanhã; reunião amanhã";
        let found: Vec<&str> = occurrences("reuniao amanha", text)
            .into_iter()
            .map(|range| &text[range])
            .collect();
        assert_eq!(found, ["REUNIÃO,  amanhã", "reunião amanhã"]);
        assert_eq!(occurrences("reuni", text).len(), 0);
    }

    #[test]
    fn keeps_one_of_each_and_nothing_empty() {
        let mut words = words(&["Urgente"]);
        assert!(!words.add("urgênte"));
        assert!(!words.add("  !! "));
        assert!(words.add("pix"));
        words.remove("Urgente");
        assert_eq!(words.words(), ["pix"]);
    }

    #[test]
    fn reads_back_what_it_wrote_beside_other_settings() {
        let mut written = words(&["joão", "boleto vencido"]);
        written.set_through_focus(true);
        let file = format!("messages=on\n{}popups=off\n", written.format());
        assert_eq!(AlertWords::parse(&file), written);
        assert_eq!(AlertWords::parse("messages=on\n"), AlertWords::default());
    }
}
