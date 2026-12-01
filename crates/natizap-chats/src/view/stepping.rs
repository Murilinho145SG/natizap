//! Moving through the chat list from the keyboard: the next or previous
//! chat, the next one with unread messages, or the one at a place.

use gpui::{Action, App, Context, ScrollStrategy, actions};
use natizap_protocol::ChatId;
use natizap_ui::{Hotkey, Shortcut};

use super::ChatListView;
use crate::filters::narrowed;
use crate::list::ChatRow;

actions!(
    chats,
    [
        /// Opens the chat above the open one in the list.
        PreviousChat,
        /// Opens the chat below the open one in the list.
        NextChat,
        /// Opens the next chat with unread messages, going round.
        NextUnreadChat
    ]
);

/// Opens the chat at this place in the list, counting from 1.
#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = chats, no_json)]
pub struct ChatAt(pub usize);

/// The chat list's shortcuts, for the app to bind and list.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    // Alt and the arrows, as in Slack and Telegram; Ctrl and a digit, as
    // in WhatsApp's own desktop app.
    let mut hotkeys = vec![
        Hotkey::new(Shortcut::new("alt-up"), "Previous chat", PreviousChat),
        Hotkey::new(Shortcut::new("alt-down"), "Next chat", NextChat),
        Hotkey::new(
            Shortcut::new("alt-shift-down"),
            "Next unread chat",
            NextUnreadChat,
        ),
        Hotkey::new(
            Shortcut::new("secondary-1"),
            "Chat 1 to 9 in the list",
            ChatAt(1),
        ),
    ];
    hotkeys.extend(PLACES.iter().enumerate().skip(1).map(|(index, keys)| {
        Hotkey::new(Shortcut::new(keys), "Chat in the list", ChatAt(index + 1)).unlisted()
    }));
    hotkeys
}

/// `secondary-1` to `secondary-9`: binding keys must be `'static`.
const PLACES: [&str; 9] = [
    "secondary-1",
    "secondary-2",
    "secondary-3",
    "secondary-4",
    "secondary-5",
    "secondary-6",
    "secondary-7",
    "secondary-8",
    "secondary-9",
];

/// Where to move in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatStep {
    Previous,
    Next,
    NextUnread,
    /// The place, counting from 1.
    At(usize),
}

impl From<&PreviousChat> for ChatStep {
    fn from(_: &PreviousChat) -> Self {
        Self::Previous
    }
}

impl From<&NextChat> for ChatStep {
    fn from(_: &NextChat) -> Self {
        Self::Next
    }
}

impl From<&NextUnreadChat> for ChatStep {
    fn from(_: &NextUnreadChat) -> Self {
        Self::NextUnread
    }
}

impl From<&ChatAt> for ChatStep {
    fn from(place: &ChatAt) -> Self {
        Self::At(place.0)
    }
}

impl ChatListView {
    /// Opens the chat `step` leads to among those the list shows, as if
    /// it were clicked, and scrolls to it; nothing happens past either
    /// end.
    pub fn step(&mut self, step: ChatStep, cx: &mut Context<Self>) {
        let rows = self.shown_rows(cx);
        let Some(index) = target(&rows, self.selected.as_ref(), step) else {
            return;
        };
        self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
        if let Some(row) = rows.get(index).cloned() {
            self.select(row, cx);
        }
    }

    /// The chats the list shows, top to bottom: the archive's or the
    /// rest, narrowed by the chip and the search.
    pub(super) fn shown_rows(&self, cx: &App) -> Vec<ChatRow> {
        let list = self.list.read(cx);
        let source = if self.in_archive {
            list.archived()
        } else {
            list.rows()
        };
        narrowed(source, self.filter, self.search.read(cx).text())
    }
}

/// Where in `rows` `step` leads from the chat `open`: nowhere past either
/// end, nor to the chat already open.
fn target(rows: &[ChatRow], open: Option<&ChatId>, step: ChatStep) -> Option<usize> {
    let at = open.and_then(|open| rows.iter().position(|row| row.id == *open));
    let index = match (step, at) {
        (ChatStep::Next | ChatStep::Previous, None) => Some(0),
        (ChatStep::Next, Some(at)) => Some(at + 1),
        (ChatStep::Previous, Some(at)) => at.checked_sub(1),
        (ChatStep::At(place), _) => place.checked_sub(1),
        (ChatStep::NextUnread, at) => {
            let start = at.map_or(0, |at| at + 1);
            (0..rows.len())
                .map(|offset| (start + offset) % rows.len())
                .find(|index| {
                    let row = &rows[*index];
                    Some(*index) != at && (row.unread > 0 || row.marked_unread)
                })
        }
    }?;
    (index < rows.len() && Some(index) != at).then_some(index)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn row(id: &str, unread: u32) -> ChatRow {
        ChatRow {
            id: ChatId::new(id),
            addresses: Arc::from([ChatId::new(id)]),
            title: id.to_owned().into(),
            preview: None,
            preview_kind: None,
            looked_up: false,
            sent_at: None,
            unread,
            marked_unread: false,
            pinned: false,
            muted: false,
            verified: false,
            business: false,
            disappearing: None,
        }
    }

    fn rows() -> Vec<ChatRow> {
        vec![row("a", 0), row("b", 3), row("c", 0), row("d", 1)]
    }

    fn from(open: &str, step: ChatStep) -> Option<usize> {
        target(&rows(), Some(&ChatId::new(open)), step)
    }

    #[test]
    fn steps_to_the_neighbours_but_not_past_the_ends() {
        assert_eq!(from("b", ChatStep::Next), Some(2));
        assert_eq!(from("b", ChatStep::Previous), Some(0));
        assert_eq!(from("a", ChatStep::Previous), None);
        assert_eq!(from("d", ChatStep::Next), None);
    }

    #[test]
    fn with_no_chat_open_starts_at_the_top() {
        assert_eq!(target(&rows(), None, ChatStep::Next), Some(0));
        assert_eq!(target(&rows(), None, ChatStep::NextUnread), Some(1));
    }

    #[test]
    fn next_unread_goes_round_the_list() {
        assert_eq!(from("b", ChatStep::NextUnread), Some(3));
        assert_eq!(from("d", ChatStep::NextUnread), Some(1));
        let one_unread = [row("a", 0), row("b", 2)];
        assert_eq!(
            target(&one_unread, Some(&ChatId::new("b")), ChatStep::NextUnread),
            None
        );
    }

    #[test]
    fn a_place_counts_from_one() {
        assert_eq!(from("a", ChatStep::At(3)), Some(2));
        assert_eq!(from("a", ChatStep::At(9)), None);
        assert_eq!(from("a", ChatStep::At(0)), None);
    }
}
