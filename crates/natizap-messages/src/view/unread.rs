//! Where the unread messages start, as the phone marks it: a band before
//! the first of them, which the chat opens at.

use gpui::prelude::*;
use gpui::{App, Div, SharedString, div, px, rgb};
use natizap_ui::theme::Theme;
use natizap_ui::{Tr as _, fill};

use crate::items::Item;

/// The unread messages of the chat on screen.
#[derive(Debug, Clone, Default)]
pub(super) struct UnreadBand {
    /// How many there were when the chat opened, until its messages are
    /// read and the band placed.
    pending: Option<u32>,
    /// The first unread message, and how many there are.
    placed: Option<(SharedString, u32)>,
}

impl UnreadBand {
    /// A chat opened with `count` unread messages.
    pub(super) fn opened(&mut self, count: u32) {
        self.placed = None;
        self.pending = (count > 0).then_some(count);
    }

    /// Places the band once the chat's messages are read, returning the
    /// first unread message, to open the chat at.
    pub(super) fn place(&mut self, items: &[Item]) -> Option<SharedString> {
        if items.is_empty() {
            return None;
        }
        let count = self.pending.take()?;
        let first = first_unread(items, count)?;
        self.placed = Some((first.clone(), count));
        Some(first)
    }

    /// Takes the band away: the user answered, so is caught up.
    pub(super) fn caught_up(&mut self) {
        self.pending = None;
        self.placed = None;
    }

    /// How many messages are unread, when the band goes before message
    /// `id`.
    pub(super) fn before(&self, id: &str) -> Option<u32> {
        self.placed
            .as_ref()
            .filter(|(first, _)| first == id)
            .map(|(_, count)| *count)
    }
}

/// The first of the last `count` messages others sent, among `items`.
fn first_unread(items: &[Item], count: u32) -> Option<SharedString> {
    let count = usize::try_from(count).ok()?;
    items
        .iter()
        .rev()
        .filter_map(|item| match item {
            Item::Bubble(bubble) if !bubble.from_me => Some(&bubble.id),
            _ => None,
        })
        .nth(count.checked_sub(1)?)
        .or_else(|| {
            // Fewer loaded than unread: the band goes before the oldest.
            items.iter().find_map(|item| match item {
                Item::Bubble(bubble) if !bubble.from_me => Some(&bubble.id),
                _ => None,
            })
        })
        .cloned()
}

/// The band itself, across the conversation.
pub(super) fn unread_band(count: u32, theme: Theme, cx: &App) -> Div {
    div()
        .w_full()
        .my_2()
        .py_1p5()
        .flex()
        .justify_center()
        .bg(theme.selection)
        .text_size(px(12.5))
        .text_color(rgb(theme.text))
        .child(match count {
            1 => cx.tr("1 unread message").to_owned(),
            count => fill(
                cx.tr("{count} unread messages"),
                &[("count", &count.to_string())],
            ),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{chat_items, text_message};

    fn chat() -> Vec<Item> {
        chat_items(&[
            text_message("1", 1_000, false, "a"),
            text_message("2", 1_060, true, "b"),
            text_message("3", 1_120, false, "c"),
            text_message("4", 1_180, false, "d"),
        ])
    }

    #[test]
    fn the_band_goes_before_the_first_unread_message_from_others() {
        let items = chat();
        assert_eq!(first_unread(&items, 1).as_deref(), Some("4"));
        assert_eq!(first_unread(&items, 2).as_deref(), Some("3"));
        // One's own messages are never unread.
        assert_eq!(first_unread(&items, 3).as_deref(), Some("1"));
        assert_eq!(first_unread(&items, 9).as_deref(), Some("1"));
        assert_eq!(first_unread(&items, 0), None);
    }

    #[test]
    fn is_placed_once_the_messages_arrive() {
        let mut band = UnreadBand::default();
        band.opened(2);
        assert_eq!(band.place(&[]), None);
        assert_eq!(band.place(&chat()).as_deref(), Some("3"));
        assert_eq!(band.before("3"), Some(2));
        // Placed once: later reads keep it where it is.
        assert_eq!(band.place(&chat()), None);
        band.caught_up();
        assert_eq!(band.before("3"), None);
    }
}
