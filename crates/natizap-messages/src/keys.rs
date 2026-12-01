//! The conversation's keyboard shortcuts.

use gpui::actions;
use natizap_ui::{Hotkey, Shortcut};

actions!(
    messages,
    [
        /// Opens the search bar of the open conversation.
        FindInChat
    ]
);

/// The conversation's shortcuts, for the app to bind and list.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    vec![Hotkey::new(
        Shortcut::new("secondary-f"),
        "Find in the chat",
        FindInChat,
    )]
}
