//! Where the unread messages start, as the phone marks it: a band before
//! the first of them, which the chat opens at.

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, FontWeight, Pixels, SharedString, div, px, rgb, svg};
use natizap_ui::theme::Theme;
use natizap_ui::{Icon, Tr as _, fill};

use crate::items::Item;

/// How tall the band is, above the message it goes before.
const BAND_HEIGHT: Pixels = px(48.0);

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

    /// How many messages were unread when the chat opened, until the user
    /// caught up; 0 then.
    pub(super) fn count(&self) -> u32 {
        self.placed
            .as_ref()
            .map(|(_, count)| *count)
            .or(self.pending)
            .unwrap_or(0)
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

    /// Whether the band is still in sight when the view starts
    /// `offset_in_item` into `item`, the top one: then it says where the
    /// view is, and no day needs pinning over it.
    pub(super) fn in_sight_at_top(&self, item: &Item, offset_in_item: Pixels) -> bool {
        matches!(item, Item::Bubble(bubble) if self.before(&bubble.id).is_some())
            && offset_in_item < BAND_HEIGHT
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

/// The band itself, across the conversation: a pill in the accent, the
/// colour kept for what is unread, on a faint rule of the same.
pub(super) fn unread_band(count: u32, sum_up: Option<AnyElement>, theme: Theme, cx: &App) -> Div {
    let rule = || div().flex_1().h(px(1.0)).bg(theme.selection);
    div()
        .w_full()
        .h(BAND_HEIGHT)
        .px_4()
        .pt_2()
        .flex()
        .items_center()
        .gap_3()
        .child(rule())
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .px_3()
                .py_1()
                .rounded(theme.capsule())
                .bg(rgb(theme.panel))
                .border_1()
                .border_color(theme.selection)
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme.accent))
                .child(
                    svg()
                        .path(Icon::ArrowDown.path())
                        .size(px(12.0))
                        .flex_none()
                        .text_color(rgb(theme.accent)),
                )
                .child(match count {
                    1 => cx.tr("1 unread message").to_owned(),
                    count => fill(
                        cx.tr("{count} unread messages"),
                        &[("count", &count.to_string())],
                    ),
                }),
        )
        .children(sum_up)
        .child(rule())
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
