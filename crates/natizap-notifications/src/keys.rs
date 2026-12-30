//! The notifications' keyboard shortcuts.

use gpui::actions;
use natizap_ui::{Hotkey, Shortcut};

actions!(
    natizap_notifications,
    [
        /// Turns Do Not Disturb on until turned off, or off.
        ToggleDoNotDisturb,
        /// Lists the messages that held an alert word, or closes the list.
        ShowAlertMatches
    ]
);

/// The notifications' shortcuts, for the app to bind and list.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    vec![
        Hotkey::new(
            Shortcut::new("secondary-alt-d"),
            "Do not disturb",
            ToggleDoNotDisturb,
        ),
        Hotkey::new(
            Shortcut::new("secondary-alt-w"),
            "Alert word matches",
            ShowAlertMatches,
        ),
    ]
}
