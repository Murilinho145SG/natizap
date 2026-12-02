//! The words a message is about: its text in small letters without
//! accents, cut into words, less the ones every message uses.

use std::collections::HashSet;

use crate::text_search::folded;

/// Words that say nothing about what a message is about, in Portuguese and
/// English, accents dropped as [`folded`] drops them; with the laughter and
/// fillers chats are full of.
const STOPWORDS: &[&str] = &[
    // Portuguese.
    "a", "ao", "aos", "aquela", "aquele", "aqui", "as", "ate", "bem", "bom", "boa", "cara", "com",
    "como", "da", "das", "de", "dela", "dele", "deles", "depois", "do", "dos", "e", "ela", "elas",
    "ele", "eles", "em", "entao", "era", "essa", "esse", "esta", "estao", "estou", "este", "eu",
    "foi", "gente", "ha", "isso", "isto", "ja", "la", "lhe", "mais", "mas", "me", "mesmo", "meu",
    "minha", "muito", "na", "nao", "nas", "nem", "no", "nos", "nossa", "nosso", "num", "numa", "o",
    "obrigada", "obrigado", "oi", "ok", "ola", "onde", "os", "ou", "para", "pela", "pelo", "por",
    "pra", "pro", "quando", "que", "quem", "se", "sei", "sem", "ser", "seu", "sim", "so", "sua",
    "tambem", "tao", "te", "tem", "tenho", "ter", "tipo", "to", "tu", "tudo", "um", "uma", "uns",
    "vai", "vamos", "voce", "voces", "vou", "ne", "eh", "ta", "tava", "fica", "ficou", "agora",
    "hoje", "ainda", "acho", "pode", "vc", "vcs", "q", "tb", "tbm", "blz", "beleza", "valeu",
    "vlw", "kkk", "kkkk", "kkkkk", "rs", "rsrs", "haha", "hahaha", "hehe", "aff", "pois", "fazer",
    "faz", "fez", "dia", "vez", "ai", "sobre", // English.
    "about", "after", "all", "also", "am", "an", "and", "any", "are", "as", "at", "be", "because",
    "been", "but", "by", "can", "could", "did", "do", "does", "for", "from", "get", "got", "had",
    "has", "have", "he", "her", "here", "him", "his", "how", "i", "if", "in", "is", "it", "its",
    "just", "know", "like", "lol", "me", "my", "no", "not", "now", "of", "oh", "okay", "on", "one",
    "or", "our", "out", "she", "so", "that", "the", "their", "them", "then", "there", "they",
    "think", "this", "to", "too", "up", "us", "was", "we", "well", "were", "what", "when", "where",
    "which", "who", "will", "with", "would", "yeah", "yes", "you", "your", "thanks", "thank", "hi",
    "hey", "hello", "really", "going", "want", "today", "some", "more", "see",
];

/// The words `text` is about, each once: in small letters without accents,
/// three letters or more, never a number, a link or a mention.
pub(super) fn words(text: &str) -> HashSet<String> {
    let folded = folded(text);
    folded
        .split_whitespace()
        .filter(|token| !is_link(token) && !token.starts_with('@'))
        .flat_map(|token| token.split(|c: char| !c.is_alphanumeric()))
        .filter(|word| word.chars().count() >= 3)
        .filter(|word| !word.chars().all(|c| c.is_ascii_digit()))
        .filter(|word| !is_laughter(word))
        .filter(|word| !STOPWORDS.contains(word))
        .map(str::to_owned)
        .collect()
}

/// `word`, as [`words`] keeps it, the way one of `texts` wrote it, in
/// small letters: "reunião" for "reuniao".
pub(super) fn as_written<'a>(word: &str, mut texts: impl Iterator<Item = &'a str>) -> String {
    texts
        .find_map(|text| {
            text.split(|c: char| !c.is_alphanumeric())
                .map(str::to_lowercase)
                .find(|written| folded(written) == word)
        })
        .unwrap_or_else(|| word.to_owned())
}

/// Whether `token` is a web address rather than words.
fn is_link(token: &str) -> bool {
    token.contains("://") || token.starts_with("www.") || token.contains(".com")
}

/// Laughter written out as Brazilians and others do: `kkkkkk`,
/// `hahahaha`, `rsrsrs`.
fn is_laughter(word: &str) -> bool {
    let only = |letters: &[char]| word.chars().all(|c| letters.contains(&c));
    only(&['k']) || only(&['h', 'a']) || only(&['h', 'e']) || only(&['r', 's'])
}

#[cfg(test)]
mod tests {
    use super::{as_written, words};

    fn sorted(text: &str) -> Vec<String> {
        let mut found: Vec<String> = words(text).into_iter().collect();
        found.sort();
        found
    }

    #[test]
    fn keeps_what_a_message_is_about() {
        assert_eq!(
            sorted("A reunião de amanhã vai ser às 15h na sala do João"),
            ["15h", "amanha", "joao", "reuniao", "sala"]
        );
        assert_eq!(
            sorted("The meeting moved to Friday, see https://example.com/x"),
            ["friday", "meeting", "moved"]
        );
    }

    #[test]
    fn names_a_word_as_it_was_written() {
        let texts = ["Sobre a REUNIÃO de amanhã", "a reuniao"];
        assert_eq!(as_written("reuniao", texts.into_iter()), "reunião");
        assert_eq!(as_written("nada", texts.into_iter()), "nada");
    }

    #[test]
    fn drops_laughter_mentions_and_numbers() {
        assert!(words("kkkkkkk hahaha rsrsrs @5511999990000 2024").is_empty());
    }
}
