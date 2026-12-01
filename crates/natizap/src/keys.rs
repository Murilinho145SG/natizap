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
        GoForward
    ]
);

/// Every shortcut, grouped as the shortcuts sheet lists them. `secondary`
/// is Cmd on macOS and Ctrl elsewhere.
pub(crate) fn hotkeys() -> Rc<[HotkeyGroup]> {
    let app = vec![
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
    Rc::from([
        HotkeyGroup::new("General", app),
        HotkeyGroup::new("Chats", natizap_chats::hotkeys()),
        HotkeyGroup::new("Conversation", natizap_messages::hotkeys()),
        HotkeyGroup::new("Calls", natizap_calls::hotkeys()),
    ])
}
