//! natizap's keyboard shortcuts: the app's own and every feature's, in
//! the one table that binds them and lists them.

use std::rc::Rc;

use gpui::actions;
use natizap_ui::{Hotkey, HotkeyGroup, Shortcut};

actions!(
    natizap,
    [
        /// Opens the window showing every component in every state.
        OpenComponents,
        /// Closes natizap and opens it again.
        Restart,
        /// Opens the settings.
        OpenSettings,
        /// Lists every keyboard shortcut.
        ShowShortcuts,
        /// Opens the command palette, to run any action by name.
        ShowPalette,
        /// Backs out of what is open, or goes to the chat before.
        GoBack,
        /// Returns to the chat last gone back from.
        GoForward,
        /// Shows the chats in the side column.
        ShowChats,
        /// Shows the status updates in the side column.
        ShowStatus,
        /// Shows the call history in the side column.
        ShowCalls,
        /// Shows the communities in the side column.
        ShowCommunities,
        /// Shows the channels in the side column.
        ShowChannels,
        /// Shows the calendar in the side column.
        ShowCalendar
    ]
);

/// Every shortcut, grouped as the shortcuts sheet lists them. `secondary`
/// is Cmd on macOS and Ctrl elsewhere.
pub(crate) fn hotkeys() -> Rc<[HotkeyGroup]> {
    let mut app = vec![
        Hotkey::new(Shortcut::new("secondary-,"), "Settings", OpenSettings),
        Hotkey::new(
            Shortcut::new("secondary-/"),
            "Keyboard shortcuts",
            ShowShortcuts,
        ),
        Hotkey::new(
            Shortcut::new("secondary-shift-p"),
            "Command palette",
            ShowPalette,
        ),
        Hotkey::new(Shortcut::new("alt-left"), "Go back", GoBack),
        Hotkey::new(Shortcut::new("alt-right"), "Go forward", GoForward),
        // For working on natizap, not for using it.
        Hotkey::new(
            Shortcut::new("secondary-alt-g"),
            "Components",
            OpenComponents,
        )
        .unlisted(),
        Hotkey::new(Shortcut::new("secondary-r"), "Restart", Restart).unlisted(),
    ];
    app.extend(natizap_lock::hotkeys());
    app.extend(natizap_notifications::hotkeys());
    // Alt and the place's number on the rail, top to bottom; Ctrl and a
    // number already picks a chat in the list.
    let places = vec![
        Hotkey::new(Shortcut::new("alt-1"), "Chats", ShowChats),
        Hotkey::new(Shortcut::new("alt-2"), "Status", ShowStatus),
        Hotkey::new(Shortcut::new("alt-3"), "Calls", ShowCalls),
        Hotkey::new(Shortcut::new("alt-4"), "Communities", ShowCommunities),
        Hotkey::new(Shortcut::new("alt-5"), "Channels", ShowChannels),
        Hotkey::new(Shortcut::new("alt-6"), "Calendar", ShowCalendar),
    ];
    let mut chats = natizap_chats::hotkeys();
    chats.extend(natizap_groups::hotkeys());
    Rc::from([
        HotkeyGroup::new("General", app),
        HotkeyGroup::new("Go to", places),
        HotkeyGroup::new("Chats", chats),
        HotkeyGroup::new("Conversation", natizap_messages::hotkeys()),
        HotkeyGroup::new("Calls", natizap_calls::hotkeys()),
    ])
}
