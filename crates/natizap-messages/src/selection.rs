//! Selecting the text of messages with the mouse.

use std::ops::Range;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{CursorStyle, Div, MouseButton, SharedString, TextLayout, WeakEntity};

use crate::view::ConversationView;

/// Text selected in one stretch of a message, by dragging over it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selection {
    /// Which stretch: unique among the texts on screen.
    pub(crate) key: SharedString,
    /// The message the stretch is in.
    message: SharedString,
    /// Where the drag started.
    anchor: usize,
    /// What is selected, as a byte range of `text`.
    pub(crate) range: Range<usize>,
    /// The stretch's text.
    pub(crate) text: SharedString,
}

impl Selection {
    /// The selected text, when any is.
    pub(crate) fn selected(&self) -> Option<&str> {
        Some(&self.text[self.range.clone()]).filter(|selected| !selected.is_empty())
    }

    /// The selected text, when any is and it lies in the message `id`.
    pub(crate) fn selected_in(&self, id: &str) -> Option<&str> {
        self.selected().filter(|_| self.message == id)
    }
}

/// A stretch of text on screen that mouse drags select in.
#[derive(Clone)]
pub(crate) struct TextHit {
    key: SharedString,
    message: SharedString,
    layout: TextLayout,
    text: SharedString,
}

impl TextHit {
    /// The stretch `key` of the message `message`, laid out as `layout`.
    pub(crate) fn new(
        key: SharedString,
        message: SharedString,
        layout: TextLayout,
        text: SharedString,
    ) -> Self {
        Self {
            key,
            message,
            layout,
            text,
        }
    }
}

/// Makes the texts in `hits`, drawn inside `container`, selectable by
/// dragging; the conversation keeps the selection.
pub(crate) fn selectable(
    container: Div,
    hits: Vec<TextHit>,
    view: &WeakEntity<ConversationView>,
) -> Div {
    if hits.is_empty() {
        return container;
    }
    let hits = Rc::new(hits);
    let (down_hits, down_view) = (hits.clone(), view.clone());
    let view = view.clone();
    container
        .cursor(CursorStyle::IBeam)
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            // Only a press on a character starts a selection.
            let Some((hit, index)) = down_hits
                .iter()
                .find_map(|hit| Some((hit, hit.layout.index_for_position(event.position).ok()?)))
            else {
                return;
            };
            // A double click takes the word, a triple click the line, as
            // in every text editor.
            let range = match event.click_count {
                0 | 1 => index..index,
                2 => word_at(&hit.text, index),
                _ => line_at(&hit.text, index),
            };
            let selection = Selection {
                key: hit.key.clone(),
                message: hit.message.clone(),
                anchor: range.start,
                range,
                text: hit.text.clone(),
            };
            let _ = down_view.update(cx, |view, cx| view.select_text(Some(selection), cx));
        })
        .on_mouse_move(move |event, _, cx| {
            if event.pressed_button != Some(MouseButton::Left) {
                return;
            }
            let _ = view.update(cx, |view, cx| {
                let Some(mut selection) = view.text_selection().cloned() else {
                    return;
                };
                let Some(hit) = hits.iter().find(|hit| hit.key == selection.key) else {
                    return;
                };
                let index = hit
                    .layout
                    .index_for_position(event.position)
                    .unwrap_or_else(|nearest| nearest)
                    .min(selection.text.len());
                selection.range = selection.anchor.min(index)..selection.anchor.max(index);
                view.select_text(Some(selection), cx);
            });
        })
}

/// What a character is, for picking the word around a double click.
#[derive(PartialEq, Eq)]
enum CharClass {
    Word,
    Space,
    /// Punctuation and symbols: a double click takes one at a time.
    Other,
}

impl CharClass {
    fn of(character: char) -> Self {
        if character.is_alphanumeric() || character == '_' {
            Self::Word
        } else if character.is_whitespace() {
            Self::Space
        } else {
            Self::Other
        }
    }
}

/// The word around the byte `index` of `text`: the run of letters and
/// digits, or of spaces, it falls in, or the one symbol it is on.
fn word_at(text: &str, index: usize) -> Range<usize> {
    let index = index.min(text.len());
    // Past the last character, the one before it is meant.
    let Some((start, character)) = text[index..]
        .chars()
        .next()
        .map(|character| (index, character))
        .or_else(|| text[..index].char_indices().next_back())
    else {
        return index..index;
    };
    let class = CharClass::of(character);
    let end = start + character.len_utf8();
    if class == CharClass::Other {
        return start..end;
    }
    let start = text[..start]
        .char_indices()
        .rev()
        .take_while(|(_, character)| CharClass::of(*character) == class)
        .last()
        .map_or(start, |(at, _)| at);
    let end = text[end..]
        .char_indices()
        .find(|(_, character)| CharClass::of(*character) != class)
        .map_or(text.len(), |(at, _)| end + at);
    start..end
}

/// The line around the byte `index` of `text`, without its line break.
fn line_at(text: &str, index: usize) -> Range<usize> {
    let index = index.min(text.len());
    let start = text[..index].rfind('\n').map_or(0, |at| at + 1);
    let end = text[index..].find('\n').map_or(text.len(), |at| index + at);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, index: usize) -> &str {
        &text[word_at(text, index)]
    }

    #[test]
    fn a_double_click_takes_the_whole_word() {
        let text = "see you amanhã, ok?";
        assert_eq!(word(text, 0), "see");
        assert_eq!(word(text, 2), "see");
        assert_eq!(word(text, 10), "amanhã");
        assert_eq!(word(text, text.len()), "?");
    }

    #[test]
    fn a_double_click_on_a_symbol_takes_only_it() {
        let text = "wait... what";
        assert_eq!(word(text, 5), ".");
    }

    #[test]
    fn a_double_click_between_words_takes_the_spaces() {
        let text = "one   two";
        assert_eq!(word(text, 4), "   ");
    }

    #[test]
    fn a_triple_click_takes_the_line_without_its_break() {
        let text = "first line\nsecond line\nthird";
        assert_eq!(&text[line_at(text, 14)], "second line");
        assert_eq!(&text[line_at(text, 0)], "first line");
        assert_eq!(&text[line_at(text, text.len())], "third");
    }

    #[test]
    fn nothing_to_pick_in_empty_text() {
        assert_eq!(word_at("", 0), 0..0);
        assert_eq!(line_at("", 0), 0..0);
    }
}
