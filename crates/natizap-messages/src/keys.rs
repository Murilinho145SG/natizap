//! The conversation's keyboard shortcuts.

use gpui::actions;
use natizap_ui::{Hotkey, Shortcut};

actions!(
    messages,
    [
        /// Opens the search bar of the open conversation.
        FindInChat,
        /// Replies to the message before the one replied to, or to the
        /// latest.
        ReplyEarlier,
        /// Replies to the message after the one replied to.
        ReplyLater
    ]
);

/// The conversation's shortcuts, for the app to bind and list.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    vec![
        Hotkey::new(Shortcut::new("secondary-f"), "Find in the chat", FindInChat),
        Hotkey::new(
            Shortcut::new("secondary-up"),
            "Reply to an earlier message",
            ReplyEarlier,
        ),
        Hotkey::new(
            Shortcut::new("secondary-down"),
            "Reply to a later message",
            ReplyLater,
        ),
    ]
}
