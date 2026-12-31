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
        /// Ends natizap, tray and all.
        Quit,
        /// Closes the window; natizap goes on in the tray.
        CloseWindow,
        /// Closes natizap and opens it again.
        Restart,
        /// Opens the settings.
        OpenSettings,
        /// Makes the window fill the screen, or gives the screen back.
        ToggleFullScreen,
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
        ShowCalendar,
        /// Splits a new pane off the focused one, to its right.
        SplitRight,
        /// Splits a new pane off the focused one, under it.
        SplitDown,
        /// Closes the focused pane's tab, and the pane with its last.
        CloseTab,
        /// Picks a chat to open in a new tab of the focused pane.
        NewTab,
        /// Opens a new space, with panes of its own.
        NewSpace,
        /// Shows the next space.
        NextSpace,
        /// Shows the space before.
        PreviousSpace,
        /// Shows the next tab of the focused pane.
        NextTab,
        /// Shows the tab before in the focused pane.
        PreviousTab,
        /// Maximizes the focused pane, or gives the others their room back.
        MaximizePane,
        /// Gives the keyboard to the pane left of the focused one.
        FocusPaneLeft,
        /// Gives the keyboard to the pane right of the focused one.
        FocusPaneRight,
        /// Gives the keyboard to the pane over the focused one.
        FocusPaneUp,
        /// Gives the keyboard to the pane under the focused one.
        FocusPaneDown
    ]
);

/// Opens the command palette.
pub(crate) const PALETTE: Shortcut = Shortcut::new("secondary-shift-p");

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
        Hotkey::new(PALETTE, "Command palette", ShowPalette),
        Hotkey::new(Shortcut::new("alt-left"), "Go back", GoBack),
        Hotkey::new(Shortcut::new("alt-right"), "Go forward", GoForward),
        Hotkey::new(Shortcut::new("f11"), "Full screen", ToggleFullScreen),
        Hotkey::new(
            Shortcut::new("secondary-shift-w"),
            "Close window",
            CloseWindow,
        ),
        Hotkey::new(Shortcut::new("secondary-q"), "Quit natizap", Quit),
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
    app.extend(natizap_update::hotkeys());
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
    // As editors split theirs; Ctrl+Alt and an arrow moves between them,
    // listed once for the four.
    let panes = vec![
        Hotkey::new(Shortcut::new("secondary-\\"), "Split right", SplitRight),
        Hotkey::new(Shortcut::new("secondary-|"), "Split down", SplitDown),
        Hotkey::new(Shortcut::new("secondary-t"), "New tab", NewTab),
        Hotkey::new(Shortcut::new("secondary-w"), "Close tab", CloseTab),
        Hotkey::new(Shortcut::new("ctrl-tab"), "Next tab", NextTab),
        Hotkey::new(Shortcut::new("ctrl-shift-tab"), "Previous tab", PreviousTab),
        Hotkey::new(Shortcut::new("secondary-shift-t"), "New space", NewSpace),
        Hotkey::new(Shortcut::new("ctrl-pagedown"), "Next space", NextSpace),
        Hotkey::new(
            Shortcut::new("ctrl-pageup"),
            "Previous space",
            PreviousSpace,
        ),
        Hotkey::new(
            Shortcut::new("secondary-shift-enter"),
            "Maximize pane",
            MaximizePane,
        ),
        Hotkey::new(
            Shortcut::new("secondary-alt-left"),
            "Move between panes",
            FocusPaneLeft,
        ),
        Hotkey::new(
            Shortcut::new("secondary-alt-right"),
            "Pane right",
            FocusPaneRight,
        )
        .unlisted(),
        Hotkey::new(Shortcut::new("secondary-alt-up"), "Pane above", FocusPaneUp).unlisted(),
        Hotkey::new(
            Shortcut::new("secondary-alt-down"),
            "Pane below",
            FocusPaneDown,
        )
        .unlisted(),
    ];
    let mut chats = natizap_chats::hotkeys();
    chats.extend(natizap_groups::hotkeys());
    Rc::from([
        HotkeyGroup::new("General", app),
        HotkeyGroup::new("Go to", places),
        HotkeyGroup::new("Panes", panes),
        HotkeyGroup::new("Chats", chats),
        HotkeyGroup::new("Conversation", natizap_messages::hotkeys()),
        HotkeyGroup::new("Calls", natizap_calls::hotkeys()),
    ])
}
