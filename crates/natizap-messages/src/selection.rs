//! Selecting the text of messages with the mouse.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{CursorStyle, Div, MouseButton, Pixels, Point, SharedString, TextLayout, WeakEntity};

use crate::items::{Body, Bubble, Item};
use crate::view::ConversationView;

/// A place in a message's text: before the byte `offset` of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextPoint {
    message: SharedString,
    offset: usize,
}

/// Text selected by dragging over messages, from where the drag started
/// to where the pointer is; it may run over many messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Selection {
    anchor: TextPoint,
    head: TextPoint,
}

impl Selection {
    /// The selected byte range of each message's text, for the messages
    /// in `items` the selection covers.
    pub(crate) fn spans(&self, items: &[Item]) -> HashMap<SharedString, Range<usize>> {
        self.covered(items)
            .map(|(bubble, text, range)| {
                (
                    bubble.id.clone(),
                    range.start.min(text.len())..range.end.min(text.len()),
                )
            })
            .filter(|(_, range)| !range.is_empty())
            .collect()
    }

    /// Whether the selection covers some of message `id`'s text.
    pub(crate) fn touches(&self, id: &str, items: &[Item]) -> bool {
        self.spans(items).contains_key(id)
    }

    /// The selected text, ready to paste: as it is within one message,
    /// or, over several, each message on its own line with its time and
    /// who wrote it, as the phone copies them. `name` names a message's
    /// author.
    pub(crate) fn copied(
        &self,
        items: &[Item],
        name: impl Fn(&Bubble) -> SharedString,
    ) -> Option<String> {
        let parts: Vec<(&Bubble, &str)> = self
            .covered(items)
            .filter_map(|(bubble, text, range)| {
                let part = text.get(range)?;
                Some((bubble, part)).filter(|(_, part)| !part.is_empty())
            })
            .collect();
        match parts.as_slice() {
            [] => None,
            [(_, part)] => Some((*part).to_owned()),
            parts => Some(
                parts
                    .iter()
                    .map(|(bubble, part)| format!("[{}] {}: {part}", bubble.time, name(bubble)))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        }
    }

    /// The messages with text between the selection's ends, top to
    /// bottom, each with the byte range of its text selected.
    fn covered<'a>(
        &self,
        items: &'a [Item],
    ) -> impl Iterator<Item = (&'a Bubble, &'a str, Range<usize>)> {
        let position = |point: &TextPoint| {
            items
                .iter()
                .position(|item| matches!(item, Item::Bubble(bubble) if bubble.id == point.message))
        };
        let ends = position(&self.anchor)
            .zip(position(&self.head))
            .map(|(anchor, head)| {
                if (anchor, self.anchor.offset) <= (head, self.head.offset) {
                    ((anchor, &self.anchor), (head, &self.head))
                } else {
                    ((head, &self.head), (anchor, &self.anchor))
                }
            });
        ends.into_iter()
            .flat_map(move |((first, from), (last, to))| {
                items[first..=last].iter().filter_map(move |item| {
                    let Item::Bubble(bubble) = item else {
                        return None;
                    };
                    let text = text_of(bubble)?;
                    let start = if bubble.id == from.message {
                        from.offset
                    } else {
                        0
                    };
                    let end = if bubble.id == to.message {
                        to.offset
                    } else {
                        text.len()
                    };
                    Some((bubble.as_ref(), text, start..end))
                })
            })
    }
}

/// The text a bubble shows, the one selections run over.
fn text_of(bubble: &Bubble) -> Option<&str> {
    match &bubble.body {
        Body::Content {
            text: Some(text), ..
        } => Some(&text.text),
        _ => None,
    }
}

/// A stretch of text on screen that mouse drags select in: the text
/// between code blocks of one message.
#[derive(Clone)]
pub(crate) struct TextHit {
    message: SharedString,
    /// Where the stretch starts in the message's text.
    start: usize,
    layout: TextLayout,
    text: SharedString,
}

impl TextHit {
    /// The stretch of message `message`'s text starting at its byte
    /// `start`, laid out as `layout`.
    pub(crate) fn new(
        message: SharedString,
        start: usize,
        layout: TextLayout,
        text: SharedString,
    ) -> Self {
        Self {
            message,
            start,
            layout,
            text,
        }
    }

    fn point(&self, index: usize) -> TextPoint {
        TextPoint {
            message: self.message.clone(),
            offset: self.start + index.min(self.text.len()),
        }
    }

    /// Where the pointer at `position` falls in the stretch, when it is
    /// level with it.
    fn point_level_with(&self, position: Point<Pixels>) -> Option<TextPoint> {
        let bounds = self.layout.bounds();
        (bounds.top() <= position.y && position.y < bounds.bottom()).then(|| {
            let index = self
                .layout
                .index_for_position(position)
                .unwrap_or_else(|nearest| nearest);
            self.point(index)
        })
    }
}

/// Makes the texts in `hits`, drawn inside `container`, selectable by
/// dragging, within one message or on into others; the conversation keeps
/// the selection.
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
                anchor: hit.point(range.start),
                head: hit.point(range.end),
            };
            let _ = down_view.update(cx, |view, cx| view.select_text(Some(selection), cx));
        })
        // The message under the pointer moves the selection's end: to the
        // character level with the pointer, or, over the rest of the
        // bubble (its quote, its time), to the start or end of its text.
        .on_mouse_move(move |event, _, cx| {
            if event.pressed_button != Some(MouseButton::Left) {
                return;
            }
            let (Some(first), Some(last)) = (hits.first(), hits.last()) else {
                return;
            };
            let head = hits
                .iter()
                .find_map(|hit| hit.point_level_with(event.position))
                .unwrap_or_else(|| {
                    if event.position.y < first.layout.bounds().top() {
                        first.point(0)
                    } else {
                        last.point(last.text.len())
                    }
                });
            let _ = view.update(cx, |view, cx| {
                let Some(mut selection) = view.text_selection().cloned() else {
                    return;
                };
                selection.head = head;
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
    use chrono::{Local, TimeZone as _};
    use natizap_protocol::{ChatId, ContentKind};

    use super::*;
    use crate::authors::Members;
    use crate::items::items;
    use crate::message::{Delivery, Message};
    use crate::poll::Addons;

    fn message(minute: u32, from_me: bool, text: &str) -> Message {
        let sent_at = Local
            .with_ymd_and_hms(2026, 11, 20, 10, minute, 0)
            .single()
            .map_or(0, |time| time.timestamp());
        Message {
            chat: ChatId::new("1@s.whatsapp.net"),
            id: minute.to_string(),
            from_me,
            sender: None,
            author: None,
            sent_at,
            kind: ContentKind::Text,
            text: Some(text.into()),
            edited: false,
            deleted: false,
            delivery: Delivery::Sent,
            quote: None,
            media: None,
            media_file: None,
            media_poster: None,
            starred: false,
            sender_phone: None,
            extra: None,
            forwarding: None,
            link: None,
            secret: None,
        }
    }

    /// "good morning" from Ana at 10:01, "how are you?" from me at 10:02
    /// and "fine" from Ana at 10:03.
    fn chat() -> Vec<Item> {
        let messages = [
            message(1, false, "good morning"),
            message(2, true, "how are you?"),
            message(3, false, "fine"),
        ];
        let now = Local::now();
        items(
            &messages,
            &Addons {
                reactions: &HashMap::new(),
                votes: &HashMap::new(),
            },
            "Ana",
            &Members::default(),
            now,
        )
    }

    fn select(from: (&str, usize), to: (&str, usize)) -> Selection {
        let point = |(message, offset): (&str, usize)| TextPoint {
            message: message.to_owned().into(),
            offset,
        };
        Selection {
            anchor: point(from),
            head: point(to),
        }
    }

    fn name(bubble: &Bubble) -> SharedString {
        if bubble.from_me { "You" } else { "Ana" }.into()
    }

    #[test]
    fn within_one_message_copies_just_the_text() {
        let selection = select(("1", 5), ("1", 12));
        assert_eq!(selection.copied(&chat(), name).as_deref(), Some("morning"));
    }

    #[test]
    fn over_messages_copies_each_with_its_time_and_author() {
        let selection = select(("1", 5), ("3", 2));
        assert_eq!(
            selection.copied(&chat(), name).as_deref(),
            Some("[10:01] Ana: morning\n[10:02] You: how are you?\n[10:03] Ana: fi"),
        );
    }

    #[test]
    fn dragging_upwards_selects_the_same_text() {
        let items = chat();
        let down = select(("1", 5), ("2", 3));
        let up = select(("2", 3), ("1", 5));
        assert_eq!(down.copied(&items, name), up.copied(&items, name));
        assert_eq!(up.spans(&items).get("1"), Some(&(5..12)));
        assert_eq!(up.spans(&items).get("2"), Some(&(0..3)));
        assert!(!up.touches("3", &items));
    }

    #[test]
    fn a_bare_press_selects_nothing() {
        let selection = select(("2", 4), ("2", 4));
        assert_eq!(selection.copied(&chat(), name), None);
        assert!(selection.spans(&chat()).is_empty());
    }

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
