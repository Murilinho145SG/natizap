//! `SentencePiece`'s unigram model, as the translation models cut text:
//! the pieces and their scores read from its `.spm` file, the most likely
//! cut found by Viterbi, and pieces joined back into text.

use std::collections::HashMap;

/// The mark `SentencePiece` puts where a space was.
const SPACE: char = '\u{2581}';
/// How far below the least likely piece a character no piece holds
/// scores, as `SentencePiece` does it.
const UNKNOWN_PENALTY: f32 = 10.0;

/// The pieces text is cut into.
#[derive(Debug)]
pub(crate) struct Pieces {
    scores: HashMap<String, f32>,
    longest: usize,
    unknown_score: f32,
}

/// One piece of a cut: a piece of the model, or a character none holds.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Piece<'a> {
    Known(&'a str),
    Unknown,
}

impl Pieces {
    /// The pieces of the `.spm` file `model`, a serialized `ModelProto`.
    pub(crate) fn parse(model: &[u8]) -> Option<Self> {
        let mut scores = HashMap::new();
        for (field, value) in Fields::new(model) {
            let (1, Value::Bytes(piece)) = (field, value) else {
                continue;
            };
            let (mut text, mut score, mut kind) = (None, 0.0, 1);
            for (field, value) in Fields::new(piece) {
                match (field, value) {
                    (1, Value::Bytes(bytes)) => text = std::str::from_utf8(bytes).ok(),
                    (2, Value::Fixed32(bits)) => score = f32::from_bits(bits),
                    (3, Value::Varint(value)) => kind = value,
                    _ => {}
                }
            }
            // Normal and user-defined pieces cut text; unknown, control,
            // unused and byte pieces do not.
            if let Some(text) = text.filter(|_| kind == 1 || kind == 4) {
                scores.insert(text.to_owned(), score);
            }
        }
        let longest = scores.keys().map(String::len).max()?;
        let least = scores.values().copied().fold(f32::INFINITY, f32::min);
        Some(Self {
            scores,
            longest,
            unknown_score: least - UNKNOWN_PENALTY,
        })
    }

    /// `text` cut into its most likely pieces, spaces marked, as
    /// `SentencePiece` encodes it.
    pub(crate) fn cut(&self, text: &str) -> Vec<Piece<'_>> {
        let marked: String = std::iter::once(SPACE)
            .chain(
                text.split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .map(|c| if c == ' ' { SPACE } else { c }),
            )
            .collect();
        // For each byte where a character starts: the best score of a cut
        // ending there, and where its last piece starts.
        let mut best: Vec<Option<(f32, usize, bool)>> = vec![None; marked.len() + 1];
        best[0] = Some((0.0, 0, true));
        let starts: Vec<usize> = marked.char_indices().map(|(at, _)| at).collect();
        for &start in &starts {
            let Some((score, _, _)) = best[start] else {
                continue;
            };
            let mut found_one = false;
            for (end, _) in marked[start..]
                .char_indices()
                .skip(1)
                .map(|(at, c)| (start + at, c))
                .chain(std::iter::once((marked.len(), ' ')))
                .take_while(|(end, _)| end - start <= self.longest)
            {
                if let Some(piece_score) = self.scores.get(&marked[start..end]) {
                    found_one |= end - start == next_char_len(&marked, start);
                    offer(&mut best, end, score + piece_score, start, true);
                }
            }
            if !found_one {
                let end = start + next_char_len(&marked, start);
                offer(&mut best, end, score + self.unknown_score, start, false);
            }
        }
        let mut cut = Vec::new();
        let mut end = marked.len();
        while end > 0 {
            let Some((_, start, known)) = best[end] else {
                break;
            };
            cut.push(if known {
                self.scores
                    .get_key_value(&marked[start..end])
                    .map_or(Piece::Unknown, |(piece, _)| Piece::Known(piece))
            } else {
                Piece::Unknown
            });
            end = start;
        }
        cut.reverse();
        cut
    }
}

fn next_char_len(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(1, char::len_utf8)
}

fn offer(
    best: &mut [Option<(f32, usize, bool)>],
    end: usize,
    score: f32,
    start: usize,
    known: bool,
) {
    if best[end].is_none_or(|(held, _, _)| score > held) {
        best[end] = Some((score, start, known));
    }
}

/// `pieces` joined back into text.
pub(crate) fn join<'a>(pieces: impl IntoIterator<Item = &'a str>) -> String {
    let joined: String = pieces.into_iter().collect();
    joined.replace(SPACE, " ").trim().to_owned()
}

/// A protobuf field's value, as far as the model file needs.
enum Value<'a> {
    Varint(u64),
    Fixed32(u32),
    Bytes(&'a [u8]),
    Other,
}

/// The fields of a serialized protobuf message, in order; reading stops
/// where it stops making sense.
struct Fields<'a> {
    rest: &'a [u8],
}

impl<'a> Fields<'a> {
    fn new(message: &'a [u8]) -> Self {
        Self { rest: message }
    }

    fn varint(&mut self) -> Option<u64> {
        let mut value = 0_u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.rest.split_first()?;
            self.rest = rest;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.rest.split_at_checked(len)?;
        self.rest = rest;
        Some(taken)
    }
}

impl<'a> Iterator for Fields<'a> {
    type Item = (u64, Value<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        if self.rest.is_empty() {
            return None;
        }
        let tag = self.varint()?;
        let value = match tag & 7 {
            0 => Value::Varint(self.varint()?),
            1 => {
                self.take(8)?;
                Value::Other
            }
            2 => {
                let len = usize::try_from(self.varint()?).ok()?;
                Value::Bytes(self.take(len)?)
            }
            5 => Value::Fixed32(u32::from_le_bytes(self.take(4)?.try_into().ok()?)),
            _ => return None,
        };
        Some((tag >> 3, value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model file holding `pieces`, each with its score and kind.
    fn model(pieces: &[(&str, f32, u64)]) -> Vec<u8> {
        let mut file = Vec::new();
        for &(text, score, kind) in pieces {
            let mut piece = vec![0x0a, u8::try_from(text.len()).unwrap_or(0)];
            piece.extend_from_slice(text.as_bytes());
            piece.push(0x15);
            piece.extend_from_slice(&score.to_bits().to_le_bytes());
            piece.extend_from_slice(&[0x18, u8::try_from(kind).unwrap_or(0)]);
            file.extend_from_slice(&[0x0a, u8::try_from(piece.len()).unwrap_or(0)]);
            file.extend_from_slice(&piece);
        }
        file
    }

    #[test]
    fn cuts_text_into_its_likeliest_pieces_and_joins_them_back() {
        let pieces = Pieces::parse(&model(&[
            ("<unk>", 0.0, 2),
            ("\u{2581}bom", -2.0, 1),
            ("\u{2581}b", -3.0, 1),
            ("om", -3.0, 1),
            ("\u{2581}dia", -2.5, 1),
            ("\u{2581}", -4.0, 1),
            ("d", -5.0, 1),
            ("i", -5.0, 1),
            ("a", -5.0, 1),
        ]))
        .unwrap_or_else(|| panic!("the test model parses"));
        let cut = pieces.cut("  bom   dia ");
        assert_eq!(
            cut,
            [Piece::Known("\u{2581}bom"), Piece::Known("\u{2581}dia")]
        );
        assert_eq!(
            pieces.cut("bom x"),
            [
                Piece::Known("\u{2581}bom"),
                Piece::Known("\u{2581}"),
                Piece::Unknown
            ]
        );
        assert_eq!(join(["\u{2581}bom", "\u{2581}dia"]), "bom dia");
    }
}
