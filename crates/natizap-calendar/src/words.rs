//! Messages as the rules read them: lower case, without accents, split
//! into words, so "Amanhã às 15h" and "amanha as 15h" read the same.

/// The words of `text`, normalized. Digits stay joined to the letters and
/// the `:` and `/` around them, so "15h30", "3pm", "15:30" and "12/03" are
/// one word each.
pub(crate) fn words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    for c in text.chars().flat_map(char::to_lowercase).map(plain) {
        let joins = c.is_alphanumeric()
            || (matches!(c, ':' | '/') && word.chars().last().is_some_and(|c| c.is_ascii_digit()));
        if joins {
            word.push(c);
        } else if !word.is_empty() {
            words.push(
                std::mem::take(&mut word)
                    .trim_end_matches([':', '/'])
                    .to_owned(),
            );
        }
    }
    if !word.is_empty() {
        words.push(word.trim_end_matches([':', '/']).to_owned());
    }
    words
}

/// Whether `words` hold `phrase`, a run of words, anywhere.
pub(crate) fn has_phrase(words: &[String], phrase: &[&str]) -> bool {
    !phrase.is_empty()
        && words
            .windows(phrase.len())
            .any(|window| window.iter().zip(phrase).all(|(word, part)| word == part))
}

/// `c` without its accent, for the letters Portuguese and Spanish use.
fn plain(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        // Typed by phones for "à".
        '’' => '\'',
        c => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_accents_case_and_times_as_one() {
        assert_eq!(
            words("Amanhã às 15h30, na Padaria! 12/03 15:00?"),
            ["amanha", "as", "15h30", "na", "padaria", "12/03", "15:00"]
        );
        assert!(has_phrase(
            &words("Depois de amanhã"),
            &["depois", "de", "amanha"]
        ));
        assert!(!has_phrase(&words("de amanhã"), &["depois", "de"]));
    }
}
