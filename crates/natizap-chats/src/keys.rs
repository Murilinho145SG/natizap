//! The chats' keyboard shortcuts.

use natizap_ui::{Hotkey, Shortcut};

use crate::switcher::{NewChat, SwitchChat};
use crate::view::{ChatAt, NextChat, NextUnreadChat, PreviousChat};

/// Opens the quick switcher.
pub const GO_TO_CHAT: Shortcut = Shortcut::new("secondary-k");

/// Opens the quick switcher to start a chat.
pub const NEW_CHAT: Shortcut = Shortcut::new("secondary-n");

/// The chat list's shortcuts, for the app to bind and list.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    // Alt and the arrows, as in Slack and Telegram; Ctrl and a digit, as
    // in WhatsApp's own desktop app.
    let mut hotkeys = vec![
        Hotkey::new(GO_TO_CHAT, "Go to a chat", SwitchChat),
        Hotkey::new(NEW_CHAT, "New chat", NewChat),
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
